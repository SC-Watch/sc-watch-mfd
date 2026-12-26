# SC Watch MFD

A multi-function display (MFD) for Star Citizen. It reads the game's local telemetry and shows
flight, ship, weapons, navigation, pilot, game and performance data on a second screen or a small
monitor in a cockpit build. Under the instruments are buttons for the ship's controls, and they
change with what you are doing. Its look follows the blue screens in the game's own cockpits.

**This project is unofficial and independent. It is neither endorsed nor supported by Roberts Space
Industries or Cloud Imperium Games.**

> **Status: early prototype.** It has connected to the live game and listed its actions; the
> pages have mostly been tested against the mock game server in CIG's SDK, and most of the buttons
> only against it.

## What it does

- Connects to the telemetry service that Star Citizen 5.0 and later runs on your computer
  (`127.0.0.1:2942`) and shows each frame as it arrives (20 times a second by default).
- Seven pages, picked by the soft keys along the top, keys **1**–**7**, or the **<** and **>** keys
  in the title bar along the foot (or the arrow keys):

  | Key | Page | Shows | Buttons |
  |---|---|---|---|
  | FLT | Flight | Speed, altitude, radar altitude, vertical speed, heading tape, G, fuel and boost, master mode | For what you are doing: on the ground, landing, flying, mining, salvage or scanning |
  | SHIP | Ship | Shield faces, hull, power to the smaller systems, the ten warning lights | Power, engines, weapons, shields, lights, doors, locks, gear, VTOL, transform |
  | WPN | Weapons | Master mode, weapons and their state, preset, decoys and noise, warnings | Combat, or turret in a turret |
  | NAV | Navigation | Where you are, quantum travel (state, destination, time and distance left, spool, fuel), tracked contract | Quantum travel |
  | PLT | On foot | Your body with its injuries, the gear you carry, health, heart rate, oxygen, body temperature, hydration, nutrition, the air around you, zone, crime stat, balance, tracked contract: see [the on-foot page](#the-on-foot-page) | On foot, and the emote wheel |
  | SYS | System | Two tabs. STATUS: game state, shard, connection, and on KDE Plasma [a switch that keeps the game in focus](#keep-the-game-in-focus-kde-plasma). PERFORMANCE, with Game Telemetry Debug Info on: frame rate and two minutes of it, client and server; main thread, render thread and GPU times and which is slowest; video memory used and budget; ping and its history, packet loss, data in and out; server frame times and hitches; shard and universe time | |
  | CFG | Configuration | The settings of the game's own CONFIGURATION screen that the game lets apps change | A switch for each: see below |

- **AUTO** (key **A**) picks the page and its buttons from what you are doing: see
  [the next part](#buttons-that-follow-what-you-are-doing). Pick a page yourself and it stays, but
  the buttons on FLT and WPN still follow.
- Labels, units, number formats and warning limits come from CIG's field catalog, the same one
  CIG's StarDeck plugin uses. A few on the on-foot page are the MFD's own, such as pressure in
  atmospheres.
- Values turn amber or red when the catalog's limits say so (low fuel, low health, radiation).
  **NO NEW DATA** appears when the game stops sending frames.
- Everything grows with the window, keys included, so it can be read and touched full screen: on a
  1920×1200 touch screen it is almost twice as large as in the window it opens with. **Ctrl +** and
  **Ctrl −** adjust the size and **Ctrl 0** goes back; the adjustment lasts until the MFD closes.
- The look follows the blue screens in the game's cockpits: a navy screen, cyan keys, near-white
  values, slide switches, rows of pips and a title bar with **<** and **>**. The colours were
  sampled from screenshots; every shape is drawn by the program, and no game artwork, icons or
  fonts are used. See [docs/reference/ingame-screens.md](docs/reference/ingame-screens.md).

## Buttons that follow what you are doing

The game's telemetry says whether you are on foot, in a seat, landed, in guns mode, in quantum
travel and so on. In AUTO the MFD shows the page and the ten or so buttons that go with it:

| When | Page | Buttons |
|---|---|---|
| Landed, or driving | FLT | Flight ready, engines, doors, door locks, lights, call ATC, VTOL, landing gear, loading area, exit seat |
| Taking off or landing: gear down and not fast, or low and slow | FLT | Speed limiter, proximity assist, coupled, docking, lights, call ATC, VTOL, landing gear, loading area, transform |
| Flying, in SCM or NAV | FLT | SCM, NAV, coupled, cruise, lights, call ATC, quantum mode, landing gear, speed limiter, ping |
| Guns or missile mode, off the ground with the gear up | WPN | SCM, NAV, coupled, G-safe, lights, guns, ESP, gimbal lock, stagger, ping |
| In a turret | WPN | Gimbal lock, stagger, precision lines, light amplification, lights, turrets 1 to 3, ping, exit seat |
| Quantum mode or quantum travel | NAV | SCM, NAV, quantum mode, jump, starmap |
| Mining mode | FLT | Laser type, modules 1 to 3, lights, modifier, scan mode, flight mode, ping, jettison |
| Salvage mode | FLT | All heads, left, right, fracture, disintegrate, beam spacing and its axis, modifiers, gimbal |
| Scanning mode | FLT | Scan, focus down and up, ping, lights, flight, guns, mining, salvage and quantum modes |
| Another seat | SHIP | Power, engines, weapons, shields, lights, doors, door locks, landing gear, VTOL, transform |
| On foot | PLT | Flashlight, helmet, wipe visor, inventory, mobiGlas, starmap, emotes |
| In the menus | SYS | None |

- **A button shows the ship's state**, not what you pressed: UP, DOWN or MOVING for the gear, OPEN
  or CLOSED for the doors, ON or OFF for the rest. It changes when the telemetry says the ship has.
  Buttons with no state under the name are ones the game sends nothing about.
- **They don't change under your finger.** A new situation must last a second first, nothing changes
  while you touch the screen, and buttons that just appeared ignore a press for a moment. LIGHTS and
  LANDING GEAR keep their places.
- **HOLD** on a button means hold it for a second; it fills as you do. That is for what would hurt by
  mistake: jettison always; in flight, opening the doors, leaving the seat, and turning off power,
  engines, weapons or shields; in quantum travel, jump (which stops it) and SCM.
- There is no eject or self-destruct button.

AUTO only changes what is on the screen. It never presses anything.

Each press sends the game one action, once: the same action as the key binding for it. If the game
refuses it, the MFD says why and does not try again. A button you can't use now is greyed out and
says why.

The buttons need **Game Telemetry Actions** set to **Yes** in the game's options, off by default.
Without it the MFD still shows everything, and the buttons only show the ship's state.

## The on-foot page

PLT shows how you are, on one screen:

- **Your body**, with an injured part in amber or red and its tier: 1 is the worst, 3 the mildest. The
  figure faces you, so its left arm is on your right; the label names the part.
- **Your gear**: what is in your hand, on your back, at your side and in two utility places. What is in
  your hand is lit, in its own place too.
- **Health** in a ring, where dark red is what an injury has taken off its maximum, and your **heart
  rate**. The trace beats at the rate the game sends; its shape is drawn.
- **Tiles** for oxygen, body temperature, hydration, nutrition, the temperature outside, pressure,
  gravity, radiation and whether you can breathe the air. Hydration and nutrition turn amber at 25% and
  red at 10%, which are the MFD's own limits: the game gives none.
- **Status and contract**: on foot, in EVA or your seat; armistice zone, jurisdiction, crime stat,
  intoxication, balance; and the tracked contract with its objective and the time left.

**EMOTES** opens a wheel over the body with the 34 emotes the game offers apps. Touch a group in the
inner ring, then an emote in the outer one. It stays open until you press CLOSE or EMOTES again.

### Gear and injuries come from the game's log

The telemetry says nothing about gear or where you are hurt, so the MFD reads them from the `Game.log`
the game writes in its folder. CIG doesn't document that file and changes it between releases, so:

- **Injuries may not show.** Other tools' authors found the notices that name the body part in logs of
  4.8, but not in those of 5.0 they looked at. When the game lowers your maximum health and the log
  names no part, the figure turns amber and says INJURED, PART UNKNOWN. An all-cyan figure is no proof
  that you are unhurt.
- **Gear can be out of date.** The log says when an item comes to a place, not when it leaves one. What
  you drop or store shows until something else takes its place, or you respawn.
- The SYS page has a GAME LOG line: which log it reads, and how many lines about gear and injuries it
  has found. If it finds none, please say so in [Issues](https://github.com/SC-Watch/sc-watch-mfd/issues),
  without posting your log: it holds your account's name and more.

This part was built from other tools' descriptions of the log, and has not been tried on the live game
yet. `--no-game-log` turns it off.

## The CFG page

It has the FLIGHT, GUNNERY and HUD tabs of the game's CONFIGURATION screen, with the same names in
the same order. Press anywhere on a row to change that setting; the rows are sized for a finger.

- **FLIGHT**: coupled mode, cruise mode, gravity compensation, G-safe, ESP, proximity assist, speed
  limiter, headlights, light amplification.
- **GUNNERY**: gimbals locked, precision lines, lag pips, fade pips, individual pips, magnify
  symbology, staggered firing.
- **HUD**: advanced HUD in SCM and in NAV, each only while the ship is in that master mode.

They work like the buttons: one press, one action, and the switch moves when the ship's setting has
really changed, also when you change it in the ship. AUTO never opens this page.

The game offers apps no action for auto slowdown, boost disables G-safe, spacebrake enables boost,
MFD casts and advanced HUD labels, so those are not on the page.

## Keep the game in focus (KDE Plasma)

A tap on any window gives that window the keyboard, so after a tap on the MFD the game stops hearing
your keys until you click it again. On KDE Plasma, the SYS page has a switch against that, under
TOUCH: **KEEP THE GAME IN FOCUS**. It is off until you press it, and is also on the screen the MFD
shows while there is no link.

- **On**, it adds one window rule, *SC Watch MFD: keep the game in focus*, to KDE's own list
  (`~/.config/kwinrulesrc`) and asks KDE to read the list again. Taps then press the MFD's buttons
  and the game keeps the keyboard. Your other rules stay as they are.
- **Off**, it takes the rule out again. Do that before you delete the MFD, or delete the rule in
  System Settings > Window Management > Window Rules.
- While it is on, the MFD's own keys (**1**–**7**, **A** and so on) do nothing, as the game gets them.
  The passphrase box still takes your typing.
- Use Plasma's **Wayland** session. In an X11 session, or with the MFD made to run through X11, a tap
  reaches the game as a mouse click whenever the game holds the mouse, and no window rule changes that.

It was tested on Plasma 5.27 and 6.6 with a stand-in for the game. There is no such switch for other
desktops or Windows yet: click the game after you tap the MFD.

## What it does not do

- It **does nothing in the game by itself**. It sends the game something only when you press a
  button or a switch, one action for each press. Nothing it reads makes it send an action, in AUTO
  either; it has no macros, timers or saved set-ups, and it never sends a key press or a mouse
  click.
- It shows only what the game's telemetry gives, and your gear and injuries from its log: no radar
  contacts, other players, targets, cargo or mining data. The mining and salvage buttons have no state for that reason.
- It does not run on its own: Star Citizen must be running on the same computer with telemetry
  turned on.

## How it uses your data

- It reads frames from the game on your own computer, and sends the game the actions you
  press. It makes no other connections: no updates, analytics or crash reports. When you press
  KEEP THE GAME IN FOCUS, it also asks KDE, on your computer, to read its window rules again.
- It reads one value from your game profile, the telemetry passphrase, from
  `<game folder>\<channel>\USER\Client\<n>\Profiles\default\attributes.xml`. It looks for that
  folder where you say (`--game`) and in the usual install places.
- It reads the newest `<game folder>\<channel>\Game.log`, for the PLT page. From it, it takes only the
  items the game puts on your own character, and the notices of your injuries, their treatment and your
  death; it passes over every other line, and lines about other players. What it takes stays in
  memory until the MFD closes. It never changes, copies or sends the log. Start it with
  `--no-game-log` and it doesn't open the file.
- Apart from those and KDE's window rules (below) it reads no other files, and it never opens or
  looks at the game's running program.
- It keeps the passphrase in memory only. It never writes it to disk, logs it or shows it.
- It saves no history and writes only two things, when you ask for them: the action list with
  `--list-actions`, and one rule in KDE's window rules with KEEP THE GAME IN FOCUS. On KDE it also
  reads those rules, to show whether the switch is on. The PERFORMANCE tab's graphs hold the last two minutes of figures in
  memory only; they are gone when the MFD closes.
- It prints a line when it starts, when the link changes (waiting, connected, refused, lost) and
  for each press, with where the passphrase came from but never the passphrase. In
  a terminal that stays on the screen; started from SC All-In-One, it goes to `sc-aio-output.log`
  in its folder, which the module's page shows.

## Get it

- Download the Windows `.zip` or the Linux `.tar.gz` from
  [Releases](https://github.com/SC-Watch/sc-watch-mfd/releases), unpack it anywhere and run
  `sc-watch-mfd`. Nothing is installed.
- Or, in SC All-In-One, turn on the **SC Watch MFD** module under Settings > Modules: it installs,
  updates, starts and stops it from there.

## Set up the game

1. In Star Citizen, open **Options > Comms, FOIP, VR & Head Tracking** and turn **Game Telemetry**
   on. For the PERFORMANCE tab, also set **Game Telemetry Debug Info** to **Yes** (in `user.cfg`:
   `server.game.telemetry.debug.displayinfo = 1`). The game then adds its performance figures to
   the telemetry once a second; without it the tab says what to turn on. For the buttons and
   switches, set **Game Telemetry Actions** to **Yes** (in `user.cfg`:
   `server.game.telemetry.trigger.actions.enabled = 1`). That lets any app that has your telemetry
   passphrase send the game the actions it offers, so leave it off if you don't use them.
2. Start SC Watch MFD. It finds the passphrase in your game profile, in the usual install places:
   `Program Files\Roberts Space Industries\StarCitizen`, `Roberts Space Industries\StarCitizen`,
   `Games\StarCitizen` or `StarCitizen` on any drive (or the usual Wine and Lutris prefixes on
   Linux). Started from SC All-In-One 0.4.1 or later, it is told where your game is.
3. If it can't, paste the passphrase from the same options page into the box it shows, or start
   it with `--game "D:\Games\StarCitizen"`. If you press **New Game Telemetry Passphrase** in the
   game, the MFD reads your profile again every few seconds; if it doesn't pick up the new one,
   paste it.

You can also set the passphrase in the `SC_TELEMETRY_PASSPHRASE` environment variable.

## Use

```
sc-watch-mfd [options]

  --demo                 Play a made-up demo flight instead of connecting to the game.
  --demo-at <seconds>    Start the demo this far into the flight (0-185).
  --address <host:port>  Where the game's telemetry listens (default 127.0.0.1:2942).
  --game <folder>        A Star Citizen folder to look in for the passphrase and the log.
                         Repeatable.
  --no-game-log          Don't read the game's Game.log, where the gear and injuries on the
                         PLT page come from.
  --page <name>          Stay on one page: flt, ship, wpn, nav, plt, sys, cfg, or perf
                         for the second tab of sys.
  --list-actions         Save the list of actions the game lets apps trigger, then quit.
  --out <file>           Where --list-actions saves it (Markdown, or CSV for a .csv name).
```

`--demo` needs no game: it runs CIG's mock telemetry server inside the program with a three-minute
flight (take-off, a fight, a quantum jump, landing) so you can try the display. The ships, places
and contract in it are made up, and so are the injuries and who carries what: the demo never reads
your log.

## List the game's actions

The game decides which actions apps may trigger, and the list can change with each release. To
save it, start Star Citizen with **Game Telemetry** and **Game Telemetry Actions** on, then run:

```
sc-watch-mfd --list-actions
```

It prints the actions by category and saves them to `triggerable-actions-<date>.md` in the
current folder (`--out actions.csv` for a spreadsheet). It only asks for the list; it triggers
nothing. The SYS page also shows how many actions the game offered when the MFD connected.

Lists saved from the live game are in [`docs/actions`](docs/actions). The first, from
19 December 2026, has 191 actions in 17 categories, 5 of them holdable. That is the same as CIG's
snapshot in the StarDeck plugin,
[`actions.toml`](https://github.com/cig-oss/sc-stardeck-plugin/blob/main/actions.toml), less
`foip_pushtotalk` and `foip_pushtotalk_proximity`. Why the game left those two out isn't known: it
may not offer them to apps, or may leave them out while voice chat isn't set up.

## Build

You need Rust 1.88 or later and `protoc`, the Protocol Buffers compiler, which CIG's SDK uses to
build the API types.

- Windows: download `protoc` from the
  [Protocol Buffers releases](https://github.com/protocolbuffers/protobuf/releases), then put it
  on your `PATH` or set `PROTOC` to its full path.
- Debian or Ubuntu: `sudo apt install protobuf-compiler`
- macOS: `brew install protobuf`

```
cargo build --release
cargo run --release -- --demo
```

`cargo build --no-default-features` leaves out the demo and the mock server.

Run the tests with `cargo test`; they include a round trip through CIG's mock server.

### Make a release

1. Set the new version in `Cargo.toml` and add `.github/release-notes/v<version>.md` saying what is
   new (see `v0.1.0.md`). Commit both to `main`.
2. In the Actions tab, open **release**, press **Run workflow** on `main` and tick **Make a draft
   release**. It tests and builds the Windows and Linux packages, lists the third-party licences
   with `cargo about`, and makes a draft release `v<version>` with the packages and
   `sha256sums.txt`.
3. Check the draft on the Releases page and press **Publish**. Publishing creates the tag; SC
   All-In-One offers only published releases.

The notes are the version's file followed by `.github/release-notes/about.md`, which goes under
every release: what the MFD is, the unofficial notice, how it uses your data, how to install it,
the licences and where to get support, as CIG's terms ask. Without a file for the version, GitHub's
list of changes takes its place. Running the workflow again before publishing updates the draft's
files and notes.

Publishing starts the workflow again for the new tag; that run leaves the published release as it
is. Running it without the box only builds, and the packages are under the run's artifacts.

## Support and privacy contact

Report problems and ask questions, including about privacy, in this repository's
[Issues](https://github.com/SC-Watch/sc-watch-mfd/issues). Please don't paste your telemetry passphrase anywhere.

## Licence

SC Watch MFD's own code is under the [MIT licence](LICENSE).

It is built with four crates from CIG's
[Star Citizen SDK](https://github.com/cig-oss/starcitizen-sdk) (`sc-telemetry-client`,
`sc-telemetry-proto`, `sc-field-catalog` and `sc-telemetry-mock`, tag `sc-5.0.4`), used unchanged.
They are under the
[Star Citizen Developer Terms and Licence](LICENSES/LicenseRef-StarCitizen-Developer-Terms.txt),
so every build of this program is too. In short: free and non-commercial use only, for Star
Citizen only. If you build or change this program, you accept those terms, which also require you
to be 18 or older. See [NOTICE](NOTICE).

Star Citizen, Squadron 42, Roberts Space Industries, Cloud Imperium and related names and logos
are trademarks of Cloud Imperium Games. This project uses no game art or logos.
