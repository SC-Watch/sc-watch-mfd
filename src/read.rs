//! Reads fields out of a frame through CIG's field catalog, so values show the same text,
//! units and limits as the Telemetry Viewer and StarDeck.

use sc_field_catalog::{Access, FieldDef, Kind, NO_DATA, Surface, Value, field, format};
use sc_telemetry_proto::v1::TelemetryStreamResponse;

/// How worrying a reading is, from the catalog's warning, danger and critical limits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Normal,
    Warning,
    Danger,
    Critical,
}

/// One field as the display needs it. A field with no data has no `Reading` at all.
#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    /// The catalog's text, with its unit.
    pub text: String,
    /// The number in the units shown (after the catalog's scale), for bars and tapes.
    /// `None` for words, and for sentinel values such as "in space".
    pub number: Option<f64>,
    /// How full a gauge or a 0–1 ratio is, for bars.
    pub fraction: Option<f64>,
    pub level: Level,
}

/// The catalog entry for `id`. The ids are fixed in the code, so a wrong one is a bug.
pub fn def(id: &str) -> &'static FieldDef {
    field(id).unwrap_or_else(|| panic!("the field catalog has no field `{id}`"))
}

/// The short label (8 characters at most) of a field.
pub fn label(id: &str) -> &'static str {
    def(id).label
}

pub fn reading(frame: &TelemetryStreamResponse, id: &str) -> Option<Reading> {
    let def = def(id);
    let value = def.read(frame)?;
    let text = format(def, value, Surface::Title);
    let number = number(def, value);
    let level = number.map_or(Level::Normal, |n| level(def, n));
    let fraction = match value {
        Value::Gauge { current, max } if max > 0.0 => Some(f64::from(current / max)),
        Value::F32(v) if def.kind == Kind::Ratio01 && v.is_finite() => Some(f64::from(v)),
        _ => None,
    };
    Some(Reading {
        text,
        number,
        fraction,
        level,
    })
}

/// A setting that is on or off, or that this ship lacks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Switch {
    On,
    Off,
    /// The ship has no such system ("N/I" in the catalog).
    NotFitted,
}

/// The state of an on/off field itself, or `None` when the frame has no data for it.
pub fn state(frame: &TelemetryStreamResponse, id: &str) -> Option<Switch> {
    match def(id).read(frame)? {
        Value::Bool(true)
        | Value::Availability {
            enabled: true,
            active: true,
        } => Some(Switch::On),
        Value::Bool(false)
        | Value::Availability {
            enabled: true,
            active: false,
        } => Some(Switch::Off),
        Value::Availability { enabled: false, .. } => Some(Switch::NotFitted),
        _ => None,
    }
}

/// The state of an on/off field, as its label reads, or `None` when the frame has no data for it.
/// Some labels name the opposite of the field: DECOUPLE is lit when the ship is *not* coupled.
pub fn switch(frame: &TelemetryStreamResponse, id: &str) -> Option<Switch> {
    let invert = matches!(def(id).access, Access::Toggle { invert: true, .. });
    Some(match state(frame, id)? {
        Switch::On if invert => Switch::Off,
        Switch::Off if invert => Switch::On,
        state => state,
    })
}

/// The catalog's text for a field, or `—` when the frame has no data for it.
pub fn text(frame: &TelemetryStreamResponse, id: &str) -> String {
    reading(frame, id).map_or_else(|| NO_DATA.to_owned(), |r| r.text)
}

fn raw(value: Value<'_>) -> Option<f64> {
    match value {
        Value::F32(v) => Some(f64::from(v)),
        Value::I32(v) => Some(f64::from(v)),
        #[allow(clippy::cast_precision_loss)]
        Value::I64(v) => Some(v as f64),
        Value::U32(v) => Some(f64::from(v)),
        Value::Gauge { current, .. } => Some(f64::from(current)),
        Value::Bool(_) | Value::Str(_) | Value::Enum { .. } | Value::Availability { .. } => None,
    }
}

fn number(def: &FieldDef, value: Value<'_>) -> Option<f64> {
    let raw = raw(value)?;
    if let Some(sentinel) = def.sentinel {
        let tripped = sentinel.abs_ge.is_some_and(|limit| raw.abs() >= limit);
        if tripped || !raw.is_finite() {
            return None;
        }
    }
    if !raw.is_finite() {
        return None;
    }
    Some(def.transform.map_or(raw, |t| raw * t.multiply))
}

fn level(def: &FieldDef, n: f64) -> Level {
    let low = |limit: Option<f64>| limit.is_some_and(|l| n <= l);
    let high = |limit: Option<f64>| limit.is_some_and(|l| n >= l);
    if low(def.low.critical) || high(def.high.critical) {
        Level::Critical
    } else if low(def.low.danger) || high(def.high.danger) {
        Level::Danger
    } else if low(def.low.warning) || high(def.high.warning) {
        Level::Warning
    } else {
        Level::Normal
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sc_telemetry_proto::v1::{VehicleFlight, VehicleFlightInstruments, VehicleFrame, VehicleState};

    fn with_instruments(instruments: VehicleFlightInstruments) -> TelemetryStreamResponse {
        TelemetryStreamResponse {
            vehicle: Some(VehicleFrame {
                state: Some(VehicleState {
                    flight: Some(VehicleFlight {
                        instruments: Some(instruments),
                        ..VehicleFlight::default()
                    }),
                    ..VehicleState::default()
                }),
            }),
            ..TelemetryStreamResponse::default()
        }
    }

    #[test]
    fn a_field_the_frame_lacks_has_no_reading() {
        let frame = TelemetryStreamResponse::default();
        assert_eq!(reading(&frame, "speed"), None);
        assert_eq!(text(&frame, "speed"), NO_DATA);
    }

    #[test]
    fn altitude_in_space_shows_no_number() {
        let frame = with_instruments(VehicleFlightInstruments {
            altitude: Some(f32::MAX),
            ..VehicleFlightInstruments::default()
        });
        let alt = reading(&frame, "alt").expect("altitude is present");
        assert_eq!(alt.number, None);
    }

    #[test]
    fn decouple_is_lit_when_the_ship_is_not_coupled() {
        use sc_telemetry_proto::v1::{Availability, VehicleFlightSettings};
        let frame = |active| TelemetryStreamResponse {
            vehicle: Some(VehicleFrame {
                state: Some(VehicleState {
                    flight: Some(VehicleFlight {
                        settings: Some(VehicleFlightSettings {
                            ifcs_coupled: Some(Availability {
                                enabled: true,
                                active,
                            }),
                            ..VehicleFlightSettings::default()
                        }),
                        ..VehicleFlight::default()
                    }),
                    ..VehicleState::default()
                }),
            }),
            ..TelemetryStreamResponse::default()
        };
        assert_eq!(switch(&frame(true), "ifcs_coupled"), Some(Switch::Off));
        assert_eq!(switch(&frame(false), "ifcs_coupled"), Some(Switch::On));
    }

    #[test]
    fn low_fuel_reads_as_trouble() {
        let full = with_instruments(VehicleFlightInstruments {
            hydrogen_fuel: 0.9,
            ..VehicleFlightInstruments::default()
        });
        let empty = with_instruments(VehicleFlightInstruments {
            hydrogen_fuel: 0.02,
            ..VehicleFlightInstruments::default()
        });
        let full = reading(&full, "h2_fuel").expect("fuel is present");
        let empty = reading(&empty, "h2_fuel").expect("fuel is present");
        assert_eq!(full.level, Level::Normal);
        assert!(
            empty.level > Level::Normal,
            "2% fuel should warn, got {:?}",
            empty.level
        );
        assert!(full.number.expect("a number") > empty.number.expect("a number"));
    }
}
