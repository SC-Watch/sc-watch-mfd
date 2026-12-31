# SC Watch MFD

A multi-function display (MFD) for Star Citizen. It reads the game's local telemetry and shows
your ship, navigation, pilot, game and performance data on a second screen or a small monitor in a
cockpit build. Under the instruments are buttons for the ship's controls, and they change with
what you are doing. Its look follows the blue screens in the game's own cockpits.

**This project is unofficial and independent. It is neither endorsed nor supported by Roberts Space
Industries or Cloud Imperium Games.**

> **Status: early prototype.** It has connected to the live game and listed its actions; the
> pages have mostly been tested against the mock game server in CIG's SDK, and most of the buttons
> only against it.

## What it does

- Connects to the telemetry service that Star Citizen 5.0 and later runs on your computer
  (`127.0.0.1:2942`) and shows each frame as it arrives (20 times a second by default).
- Seven pages, picked by the soft keys along the top, keys **1**–**7**, or the **<** and **>** keys
  along the foot (or the arrow keys):

  | Key | Page | Shows | Buttons |
  |---|---|---|---|
  | SHIP | Ship | The whole ship on one screen: speed, height, fuel, shields, hull, power, weapons, travel: see [the ship page](#the-ship-page) | For what you are doing, and a wheel with all the ship's controls |
  | PLT | On foot | Your body with its injuries, the gear you carry, health, heart rate, oxygen, body temperature, hydration, nutrition, the air around you, zone, crime stat, balance, tracked contract: see [the on-foot page](#the-on-foot-page) | On foot, and the emote wheel |
  | MINING | Mining | What a rock is from its scan number and what is in it, whether your laser breaks it and which gadget would help, the ores you are after, your hold and the refinery: see [the mining page](#the-mining-page) | Mining |
  | BLUEPRINTS | Blueprints | Every blueprint, the missions that give it, what it is made of, which you have, and a hunt list that says what to do next: see [the blueprints page](#the-blueprints-page) | |
  | MISSIONS | Missions | The blueprints a mission can give and which of them you have, for the contract you track or any other, with the rank it takes and what it wants: see [the missions page](#the-missions-page) | |
  | SHOPS | Shops | Which shops sell an item and for how much, from the [Universal Item Finder](https://finder.cstone.space) of Cornerstone: see [the shops page](#the-shops-page) | |
  | SYS | System | Two tabs. STATUS: game state, shard, connection, and on KDE Plasma [a switch that keeps the game in focus](#keep-the-game-in-focus-kde-plasma). PERFORMANCE, with Game Telemetry Debug Info on: frame rate and two minutes of it, client and server; main thread, render thread and GPU times and which is slowest; video memory used and budget; ping and its history, packet loss, data in and out; server frame times and hitches; shard and universe time | |

- In a vehicle, the ship's ten warning lights are along the foot of every page, with what is wrong
  in words. When the game warns of a missile, the whole screen turns red: see
  [the missile warning](#the-missile-warning).
- **AUTO** (key **A**) picks the page and its buttons from what you are doing: see
  [the next part](#buttons-that-follow-what-you-are-doing). Pick a page yourself and it stays, but
  the buttons on SHIP still follow.
- Labels, units, number formats and warning limits come from CIG's field catalog, the same one
  CIG's StarDeck plugin uses. A few on the ship and on-foot pages are the MFD's own, such as
  pressure in atmospheres.
- Values turn amber or red when the catalog's limits say so (low fuel, low health, radiation).
  **NO NEW DATA** appears when the game stops sending frames.
- Everything grows with the window, keys included, so it can be read and touched full screen: on a
  1920×1200 touch screen it is almost twice as large as in the window it opens with. **Ctrl +** and
  **Ctrl −** adjust the size and **Ctrl 0** goes back; the adjustment lasts until the MFD closes.
- The look follows the blue screens in the game's cockpits: a navy screen, cyan keys, near-white
  values, slide switches, rows of pips and a bar along the foot with **<** and **>**. The colours were
  sampled from screenshots; every shape is drawn by the program, and no game artwork, icons or
  fonts are used. See [docs/reference/ingame-screens.md](docs/reference/ingame-screens.md).

## Buttons that follow what you are doing

The game's telemetry says whether you are on foot, in a seat, landed, in guns mode, in quantum
travel and so on. In AUTO the MFD shows the page and the six or so buttons that go with it:

| When | Page | Buttons |
|---|---|---|
| Landed, or driving | SHIP | Flight ready, doors, door locks, call ATC, landing gear, lights |
| Taking off or landing: gear down and not fast, or low and slow | SHIP | Speed limiter, proximity assist, call ATC, VTOL, landing gear, lights |
| Flying, in SCM or NAV | SHIP | SCM, NAV, coupled, cruise, landing gear, lights |
| Guns or missile mode, off the ground with the gear up | SHIP | SCM, NAV, coupled, G-safe, gimbal lock, guns |
| In a turret | SHIP | Gimbal lock, stagger, precision lines, light amplification, ping, lights |
| Quantum mode or quantum travel | SHIP | SCM, NAV, quantum mode, jump, starmap, lights |
| Mining mode | MINING | Mining mode, ping, laser type, modules 1 to 3, jettison |
| Salvage mode | SHIP | All heads, left, right, fracture, disintegrate, modifiers |
| Scanning mode | SHIP | Scan, focus down and up, ping, flight mode, lights |
| Another seat | SHIP | Doors, door locks, ping, exit seat, landing gear, lights |
| On foot | PLT | Flashlight, helmet, wipe visor, inventory, mobiGlas, starmap |
| In the menus | SYS | None |

**ALL CONTROLS**, the last key of the row on SHIP, opens a wheel with all the rest. Touch a group in
the inner ring, then a control in the outer one: flight, assists, power, weapons, landing, cabin,
modes and scan, plus mining or salvage while you do that. It opens at the group that goes with what
you are doing, and stays open until you press CLOSE or ALL CONTROLS again.

The settings of the game's own CONFIGURATION screen are on the wheel too, all that the game lets apps
change:

- **FLIGHT**: coupled, cruise, speed limiter.
- **ASSISTS**: gravity compensation, G-safe, ESP, proximity assist.
- **WEAPONS**: gimbal lock, staggered fire, lag or lead pips, single pips, pip fade, precision lines, big UI
  (magnified symbology), and the advanced HUD, which the ship keeps apart for SCM and for NAV: the button is for
  the mode you are in.
- **CABIN**: lights, light amplification.

The game offers apps no action for auto slowdown, boost disables G-safe, spacebrake enables boost,
MFD casts and advanced HUD labels.

- **A button shows the ship's state**, not what you pressed: UP, DOWN or MOVING for the gear, OPEN
  or CLOSED for the doors, ON or OFF for the rest. It changes when the telemetry says the ship has.
  Buttons with no state under the name are ones the game sends nothing about.
- **They don't change under your finger.** A new situation must last a second first, nothing changes
  while you touch the screen, and buttons that just appeared ignore a press for a moment. LIGHTS and
  LANDING GEAR keep their places. The wheel ignores a press in the same way when a mining or salvage
  group comes or goes.
- **HOLD** on a button means hold it for a second; it fills as you do. That is for what would hurt by
  mistake: jettison always; in flight, opening the doors, leaving the seat, and turning off power,
  engines, weapons, shields or the flight core; in quantum travel, jump (which stops it) and SCM.
- There is no eject or self-destruct button.

AUTO only changes what is on the screen. It never presses anything.

Each press sends the game one action, once: the same action as the key binding for it. If the game
refuses it, the MFD says why and does not try again. A button you can't use now is greyed out and
says why.

The buttons need **Game Telemetry Actions** set to **Yes** in the game's options, off by default.
Without it the MFD still shows everything, and the buttons only show the ship's state.

## The ship page

SHIP shows the ship you are in on one screen, and has something for every seat:

- **The ship**, with its shields around it: one arc for each face the game sends, amber when it is low
  and red when it is nearly gone. Under it are its name and maker, hull, shields, decoys and noise,
  and your own health, nutrition and hydration.
- **Speed**, in km/h as the game's own HUD reads (km/s in quantum travel), with boost. The dial fills
  toward the highest speed the MFD has seen from this ship in this master mode since it started: the
  game doesn't say what a ship's top speed is.
- **Tiles** for altitude and height over the ground, heading, hydrogen, vertical speed, G with the
  peak, and quantum fuel.
- **Power**: a switch each for all power, engines, weapons and shields. Press anywhere on a card. In
  flight, switching off takes a hold. Below are dots for the smaller systems, which apps can't switch.
- **Weapons** and whether each is ready, and **travel**: the quantum drive, where you are or where you
  are going, whose space it is and whether it is an armistice zone, and the air outside.

There are no keys for the power levels or for launching decoys and noise: the game doesn't offer apps
those.

### Ship shapes

The ships are the MFD's own drawings: six simple shapes, one of them stretched to your ship's
published length, beam and height. They tell a fighter from a freighter, and are not meant to look
like the ship itself.

If you have 3D models of your own, the MFD can show those instead:

1. Put them in the MFD's own folder, where its program is: loose, in a folder named `ships` or `Ships`,
   or in the folders that unpacking an archive makes (archives themselves aren't read). With
   SC All-In-One that is `modules/mfd` beside SC All-In-One. Updates leave them there, but *Remove* on
   its Modules page deletes them with the MFD. A place that no removal touches is
   `~/.local/share/sc-watch-mfd/ships` on Linux, or `%APPDATA%\sc-watch-mfd\ships` on Windows. The MFD
   looks in both when it starts. For another place, start it with `--ship-models <folder>`.
2. Save each ship as one glTF binary file (`.glb`), nose toward **−Z** and top toward **+Y**. In
   Blender the nose points to **+Y** and the top to **+Z**, and its glTF exporter does the rest. Leave
   Draco compression off; meshopt compression works. The scale doesn't matter.
3. Name the file after the ship's class name in the game, such as `rsi_aurora_mr.glb`. A shorter name,
   or that of a sister ship, works too: `rsi_aurora.glb` serves every Aurora, except the Mk II if you
   have a file for that. Capitals don't matter. If the MFD finds no file for the ship you are in, the
   MODELS line on the SYS page gives its class name.

The MFD draws only the shape, in its own colours, and leaves out parts whose names say that they are
damage (`dmg`, `intDmg`, `_damaged`), landing gear (`landing_gear`, or starting with `lg_`), or
helpers (`proxy`, `collision`, `shadow`). It draws a model once, away from the display's own work, so a
large one takes a second or two to appear and then costs no more than a picture. The most it reads is
256 MB a file. The MODELS line also says which file it uses, or what is wrong with it.

**The MFD comes with no such models, and this project won't host or link to any.** The game's own
models are Cloud Imperium Games' artwork, which their developer terms don't license. What you put in
the folder is up to you, and so is your right to use it. Please don't post models or pictures of them
in this repository.

### The missile warning

When the ship's missile light (MISL) comes on in red, the screen turns red on every page and says
INCOMING MISSILE. The instruments and the buttons keep their places and their colours. The light comes
from the game, and the MFD knows no more than that: not where the missile is, or how far. It launches
nothing. The warning goes when the light does, or when the game stops sending data. The red swells and
fades once a second.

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
inner ring, then an emote in the outer one. It stays open until you press CLOSE or EMOTES again, and
works like the ship's wheel.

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

## The mining page

The game tells apps nothing about rocks, scans, cargo or refineries. So this page works from the number
on your scanner, from what you type, and from tables of the game's data that players have taken from
its files (see [where the data comes from](#where-the-game-data-comes-from)). It is for every miner
from the ATLS GEO to the MOLE, and for mining by hand.

- **What is it**: touch SCAN NUMBER and type the number over the rock, or leave **AUTO-READ** on and
  start [SC Mining Overlay](https://github.com/SC-Watch/SC-Watch-Mining-Overlay) 0.3.1 or
  [SC Watch](https://github.com/SC-Watch/sc-watch-tool) 0.5.1 (or later) with its mining overlay on:
  they read the number off your screen and pass it on. The page then shows the rock, how many there
  are, what is in it with its share and quality, and where such rocks are. Rocks mined by hand all
  show 3,000, and those for a ROC or an ATLS GEO 4,000: there you pick from a list.
- **Can I break it**: type the mass, resistance and instability the game shows for the rock, or leave
  that to **AUTO-READ** too: SC Mining Overlay 0.4.0 or later reads them off the mining HUD's RESULTS
  panel while the MFD runs and you sit in a mining ship (so far tried with the HUDs of the Golem and
  the MOLE). The page says how much of your laser it takes, what each gadget would change, and what
  else would do it: a module on a key, more heads on a MOLE, or a second ship.
- **What you mine with** is under CHANGE, for each vehicle; the page picks the vehicle you sit in.
  **AUTO** takes the laser and modules that your mining HUD names, once you look at a rock, and shows
  them in green. Where the HUD has named none, what you set there counts. **MANUAL** takes only what
  you set, whatever the HUD says, and keeps it: touching AUTO and MANUAL loses neither. If you touch
  another laser or module than the one that was read, it goes to MANUAL by itself.
- **On a MOLE** each turret's laser is read while you sit in that turret, and stays until another is
  read. At the pilot's seat the HUD names no laser. Which turret you are in, the page takes from the
  name the game gives your seat (SYS shows it as SEAT); a name without left or right counts as the
  front one. MANNED and EMPTY say who fires: the page can't see that.
- **What I am after**: your target ores with the numbers to look for, for one rock and for groups. The
  ores for the blueprints you hunt are there by themselves until you have enough.
- **Hold and refinery**: the page can't see them, so you fill them in: ADD TO HOLD on a rock, then send
  the hold to the refinery with the time it takes. The page counts down and says when a job is ready.

**Rocks on Nyx I are a kind of their own.** They are much smaller for the ore in them, take about seven
times the laser power for their mass, and show about half the usual scan number: gold is 1,782 there and
3,585 anywhere else. The page knows them by the scan number and by where you are, and says NYX I ROCK
over the mass. The numbers to look for are those of where you are too.

**The break sum is an estimate.** A rock drains the charge you put into it faster the heavier it is, by
an amount that is in the game's files: 0.2 for each kilogram, or 1.45 on Nyx I. The page takes the laser
power that gets past the rock's resistance, and says whether it is more than that. If it isn't, the
charge doesn't move at all, however long you hold the laser on it, and the page says how heavy a rock
you can take instead. Where players' calculators differ on how a gadget and a laser add up, it shows the
worse answer. So far it is checked on a few real rocks only: if it is wrong for yours, please say so in
[Issues](https://github.com/SC-Watch/sc-watch-mfd/issues) with the numbers. When the game itself calls
a rock IMPOSSIBLE, the page says so even where the sum finds enough power. In a MOLE's turret the game
means that turret's laser, so when it takes two, both can be right.

**Within your laser's range the game's numbers have the laser in them.** The mining HUD then shows a
change beside the resistance and the instability (+24%) and has it in the number after it already. What
AUTO-READ takes over is the rock's own number, without the laser, as the page adds yours by itself. If
you type them, take the numbers from out of range, where no change is shown.

## The blueprints page

- **ALL BLUEPRINTS**: 1,698 of them, by kind or by name. Each shows the missions that give it, for whom
  and where, with how many others the same mission can give; the materials it takes with the scan number
  of each ore; how long crafting takes; and what better ore does for it. Touch a mission to see
  [all it can give](#the-missions-page). SHOPS on a blueprint shows [who sells the finished
  thing](#the-shops-page).
- **SHIP PARTS** has a second row of keys, as those come in grades: the type (shield, cooler, power
  plant, quantum drive, radar), the grades you want (A to D, as many as you like), the size, and the
  order: best grade first, by size, or by name. The grade is beside each name, and the class (military,
  stealth and so on) under it. The parts of the largest ships are of no grade: the game calls them
  bespoke, or says nothing.
- **HUNT IT** puts one on **MY HUNT**, which says what to do next in amber: run the mission, get the
  materials, craft it. All it needs is added up beside it, and its ores go to the targets on MINING. Touch
  a material to type how much you have.
- **WHAT I HAVE**: the MFD finds "Received Blueprint" in the game's log, also in the older logs the game
  keeps, back to 1 March 2026. It only knows the notices of the English game. For one it can't find,
  such as from a log that is gone, touch I HAVE IT.

This was built from other tools' descriptions of the log, and not tried on a log of the live game
yet. The SYS page's GAME LOG line says how many blueprints it has found.

## The missions page

Many missions give a blueprint out of one or more pools. This page shows what is in them: green for the
blueprints you have, amber for those you hunt, plain for the rest, with how many are still missing. Touch a
blueprint to go to its page, or its star to hunt it.

- **MY MISSION** is the contract you track in the mobiGlas: what to do now, the time left, what it wants, and
  its blueprints. TRACKED CONTRACT on PLT leads here. If it wants ore, one touch puts that in your targets on
  MINING.
- **FOR MY HUNT** lists the missions that give what you hunt, those that give the most of it first.
- **ALL MISSIONS** has who gives missions on the left, with how many of their blueprints you have. Touch one
  for their missions by rank, those with the most you miss first. Touch the rank you have, and the higher
  ones go grey. The game doesn't tell apps your rank, so the page only knows what you touched.
- **THOSE WITHOUT BLUEPRINTS** adds the other 1,204 missions to the 353 that give blueprints.
- **SEARCH** finds a mission by its name, who gives it, what it wants, or what it gives.
- Come from a blueprint, and the first key leads back to it.

**What the page can't know:** the pay of the missions that give blueprints, as the game works that out when it
offers them; the chance of getting one you don't have; and whether a mission is offered right now: the
list is what is in the game's files. The same mission can give other blueprints in another system or for another
order; then there is a key for each. The game sends apps only the contract you track, not the others you took.

## The shops page

SHOPS tells you where to buy something. The shops and prices are not the MFD's own: they come from the
**[Universal Item Finder](https://finder.cstone.space) of Cornerstone** (cstone), a site by and for
players. If you like the page, thank them, and see their site for what else it has.

- **Type a part of the name** and touch the right item in the list beside the letters. It is cstone's own
  list, so what you touch is the exact item, not one with a similar name. Signs and capitals don't matter,
  and a slip in the letters often doesn't. What no shop sells is in **grey**.
- **The shops** come by star system, in each by name, with the place, the base price in aUEC and the
  month someone last saw it there. A price from long ago may be another by now. The cheapest are in green.
  With shops in several systems, a key for each shows only those.
- **BLUEPRINT** leads to the item's blueprint, if it has one.
- The page needs the internet. Without it, what you looked up in the last days is still there.

The MFD keeps its asking down: the list once a day at the most, and only while you are on this page; one
page of the site for each item you touch, kept for a day; and after a problem it waits for you to touch
TRY AGAIN, or an hour. See [how it uses your data](#how-it-uses-your-data).

### Where the game data comes from

The tables of rocks, lasers, gadgets, blueprints and missions are in `game-data.json`, next to the
program. They are made with [`scripts/game-data.py`](scripts/game-data.py) from
[StarCitizenWiki/scunpacked-data](https://github.com/StarCitizenWiki/scunpacked-data), data that
players extract from the game's files, version 5.0.0 (build 13486822). The game changes them with its
releases, so after a patch some are out of date until the MFD has new ones. MINING, BLUEPRINTS and MISSIONS say so
when the file is missing; everything else works without it. The shops and prices on SHOPS aren't in it.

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
- It shows only what the game's telemetry gives, your gear, injuries and blueprints from its log, and
  what you type, and what cstone knows of shops: no radar contacts, other players or targets, and it can't see your cargo or a rock's
  mass. The mining and salvage buttons have no state for that reason.
- It does not run on its own: Star Citizen must be running on the same computer with telemetry
  turned on.

## How it uses your data

- It reads frames from the game on your own computer, and sends the game the actions you
  press. When you press KEEP THE GAME IN FOCUS, it also asks KDE, on your computer, to read its window
  rules again.
- It goes on the internet for one thing: **the SHOPS page asks finder.cstone.space**, while you use it, for
  the list of items (once a day at the most) and for the page of an item you touch. That site sees what any
  site you open sees, such as your internet address, with the MFD's name and version, and which item it
  was. It isn't told what you type, and nothing about you, your game or your ship is sent. If you never
  open the page, the MFD makes no connection to the internet at all. There are no updates, analytics or
  crash reports.
- It reads one value from your game profile, the telemetry passphrase, from
  `<game folder>\<channel>\USER\Client\<n>\Profiles\default\attributes.xml`. It looks for that
  folder where you say (`--game`) and in the usual install places.
- It reads the newest `<game folder>\<channel>\Game.log`, for the PLT and BLUEPRINTS pages. From it, it
  takes only the items the game puts on your own character, the notices of your injuries, their
  treatment and your death, and those of blueprints you received; it passes over every other line, and
  lines about other players. For blueprints it also reads the older logs in `logbackups`, each once.
  It never changes, copies or sends a log. Start it with `--no-game-log` and it opens none.
- It keeps what you set on the MINING, BLUEPRINTS and MISSIONS pages in one file, `player.json` in
  `~/.local/share/sc-watch-mfd` (Windows: `%APPDATA%\sc-watch-mfd`): your lasers, targets, hold,
  refinery jobs, hunts and ranks, the names of the blueprints you have, and which logs it has read. Delete it to
  start afresh.
- What cstone said is kept beside it in `shops-list.json` (the items) and `shops.json` (the last 40 items
  you looked at, with their shops, and the last 8 names), so that it isn't asked again the same day.
  Delete them whenever you like.
- With AUTO-READ, it reads the scan number, the rock and your laser from `sc-watch/scan.json`, a small file that SC Mining
  Overlay or SC Watch writes in your session's own folder (`$XDG_RUNTIME_DIR`; Windows: the temporary
  folder). It doesn't look at the screen itself. While you sit in a mining ship it writes `ask.json`
  beside it every few seconds, which holds its name and the time and asks for the rock's numbers too;
  the file goes when you leave the ship or close the MFD.
- For [ship models](#ship-shapes) of yours, it looks at the names of the files in its own folder and in
  `sc-watch-mfd/ships`, or in the folder you gave, and in the folders in them. It reads the model of
  the ship you are in. It never changes or sends any.
- Apart from those, its own `game-data.json` and KDE's window rules (below) it reads no other files, and it
  never opens or looks at the game's running program.
- It keeps the passphrase in memory only. It never writes it to disk, logs it or shows it.
- Apart from `player.json`, those two and `ask.json` it writes only two things, when you ask for them: the action list with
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
                         PLT page and the blueprints you have come from.
  --ship-models <folder> Your own 3D models of ships (.glb files) for the SHIP page, instead of
                         the MFD's own shapes. The MFD comes with none.
  --page <name>          Stay on one page: ship, nav, plt, mining, blueprints, shops,
                         sys, cfg, or perf for the second tab of sys.
  --list-actions         Save the list of actions the game lets apps trigger, then quit.
  --out <file>           Where --list-actions saves it (Markdown, or CSV for a .csv name).
```

`--demo` needs no game: it runs CIG's mock telemetry server inside the program with a three-minute
flight (take-off, a fight, a quantum jump, landing) so you can try the display. The ships, places
and contract in it are made up, and so are the injuries and who carries what: the demo never reads
your log or your saved list, asks cstone nothing (the shops and prices are invented too), and saves
nothing.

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

SC Watch MFD's own code is under the [MIT licence](LICENSE). The facts in
[`game-data.json`](data/game-data.json) are
[the game's](#where-the-game-data-comes-from), not ours, and not covered by it.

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
