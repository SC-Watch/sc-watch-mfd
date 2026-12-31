# The game's cockpit screens, as a design reference

The MFD's look follows the blue screens in Star Citizen's own cockpits. This note records what two
screenshots of them showed, the colours sampled from them, and which of their readings the
telemetry carries. The screenshots themselves are not in this repository: they show the game's
artwork, which CIG's developer terms do not license (see [Why no images](#why-no-images)).

The screenshots were shared on 19 December 2026.

## What the screens show

Every screen has the same frame: a row of keys or warning lights along the top, a body, and a
title bar along the foot with the screen's name in spaced capitals between a **<** and a **>**
key. The title bar is teal, striped on its left part.

**Power management.** Warning lights PWR, WPN, THR, SHLD and COOL along the top: a lit light is a
cyan outlined key, an unlit one (COOL here) plain grey text. Under them three readouts with icons
(probably signatures). A box with OUTPUT 0/18 (the power plant) and BATTERY, offline. Four
columns of power pips (weapons, thrusters, shields, coolers), each with a small level bar.

**Diagnostics.** A red REPAIR ALL key. Rows per component group (Armor, Cooler), each component
on a row of its own with its health and a power key.

**Scanning.** Warning lights QTM, RADR, PROX, HIT, MISL along the top. READY TO SCAN in an
outlined box.

**Weapon config.** A heading, 0. GUNS (ALL). One row per gun: name, power key, a number (75) and
four power-level pips.

**Configuration.** Warning lights QTM, RADR, PROX, HIT, MISL. Tabs FLIGHT (chosen: filled teal),
GUNNERY and HUD. A list of settings, each a row with its name in capitals and a slide switch at
the right: ENABLE COUPLED MODE (on), ENABLE CRUISE MODE (off), ENABLE GRAVITY COMPENSATION (on),
ENABLE AUTO SLOWDOWN (on). A switch that is on is a green track with the knob at the right; one
that is off has a blue-grey knob at the left. This screen is greyer than the others.

Its full lists, read from a video of another ship's orange screen (2026-12-24). The wheel on
the MFD's SHIP page has them, less the ones marked *, for which the game offers apps no action:

- FLIGHT: ENABLE COUPLED MODE, ENABLE CRUISE MODE, ENABLE GRAVITY COMPENSATION, ENABLE AUTO
  SLOWDOWN*, ENABLE G-SAFE, BOOST DISABLES G-SAFE*, SPACEBRAKE ENABLES BOOST*, ENABLE ESP, ENABLE
  PROXIMITY ASSIST, SPEED LIMITER, ENABLE HEADLIGHTS, ENABLE LIGHT AMPLIFICATION.
- GUNNERY: GIMBALS LOCKED, SHOW PRECISION LINES, SHOW LAG PIPS, FADE PIPS, ENABLE INDIVIDUAL PIPS,
  MAGNIFY SYMBOLOGY, ENABLE STAGGERED FIRING.
- HUD: ENABLE MFD CASTS*, ADVANCED HUD - SCM, ADVANCED HUD - NAV, ADVANCED HUD - LABELS*.

## Colours

Sampled from the screenshots (brightest 2 % and median of each area), then rounded. The names are
the constants in [src/theme.rs](../../src/theme.rs).

| Where in the game | Sampled | In the MFD |
|---|---|---|
| Screen body | `#00111a` | `PANEL` |
| Rows, keys | `#001923`, `#011a24` | `ROW` |
| Label strip (OUTPUT) | `#013642` | `STRIP` (`#01303b`) |
| Title bar | `#016978`, `#007280` | `TEAL` (`#016978`) |
| Keys, lines, icons | `#6ecfe4`, `#6ecde2` | `CYAN` (`#6ecfe4`) |
| Bars | `#5bc9e2`, `#69bfd4` | `CYAN` |
| Values | `#d2f0f9`, `#d4f8fe`, `#dffdff` | `BRIGHT` (`#d4f6fd`) |
| Quiet text (BATTERY) | `#47676f` | `DIM` |
| Unlit light (COOL, QTM) | `#97a8b0`, `#9eafb6` | `GREY` (`#97a8b0`) |
| Switch on | `#24b13a` | `ON` (`#2bc244`) |
| Switch off | `#4d8492` | `OFF` |
| REPAIR ALL | `#500b1c`, text `#f7dee9` | not used; trouble is `AMBER` and `RED` |

Labels over values (`MUTED`, `#5f99a8`), rules (`LINE`) and the window behind the screen (`BG`)
are our own, between these.

## What the MFD took from them

- Keys along the top as cyan outlined keys; the chosen page filled teal.
- The title bar along the foot, with **<** and **>** stepping through the pages.
  In a vehicle it carries the ten warning lights instead of the page's name.
- Headings as a filled strip with a cut corner, like the OUTPUT label.
- Bars as rows of pips.
- On/off settings as slide switches, green when on.
- The ten warning lights as keys: green when all is well, grey text when off, amber or red when
  the game raises them, flashing when it flashes them.
- Weapons as rows, with their state at the right.

All of it is drawn by the program from rectangles, lines and circles. The game's icons, fonts
and artwork are not used; text is in egui's own fonts.

## What the telemetry carries

Checked against CIG's SDK, tag `sc-5.0.4`.

| On the game's screens | In the telemetry |
|---|---|
| The ten warning lights (QTM is QDRV) | Yes, each with six states |
| Power on or off, per system | Yes: power plants, engines, weapons, coolers, life support, gravity generators, sensors, shield generators, shield emitters |
| Power pips, power plant output, battery | No |
| Signature readouts | No |
| Component names, health, repair | No |
| Each weapon's power | On or off, and ready to fire; not its power level |
| Scan state (READY TO SCAN) | No; only that the player is in scanning mode |
| Coupled mode, cruise, gravity compensation and other flight settings | Yes |
| Auto slowdown | No |
| Shields, hull, fuel, boost | Yes |

## Why no images

CIG's *Star Citizen Developer Terms and Licence*, which covers the SDK this program uses, says:
"No game artwork or logos are licensed except as expressly stated here", and lets RSI end the
permissions at once for "unauthorised public distribution of artwork". RSI's Terms of Service
count "the design and appearance of the Game" as RSI Content, and allow images on fan sites only
for content RSI marks "for fansite use". A screenshot of the game's screens in this public
repository could count as distributing their artwork, so they are described here in words.
