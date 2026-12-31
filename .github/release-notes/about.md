---

### About SC Watch MFD

A multi-function display (MFD) for Star Citizen, from the game's own telemetry: your ship,
navigation, pilot and game data on a second screen or a small monitor in a cockpit build, with
buttons for the ship's controls that change with what you are doing.

**This project is unofficial and independent. It is neither endorsed nor supported by Roberts Space
Industries or Cloud Imperium Games.**

**How it uses your data.** It reads the game's telemetry on your own computer. It goes on the internet for
one thing: while you use its SHOPS page, it asks finder.cstone.space, a site by other players, for the
list of items (once a day at the most) and for the page of an item you touch. That site sees your internet
address, as any site you open does, the MFD's name and version, and which item it was, and nothing else
about you or your game. Without that page the MFD makes no connection to the internet; there are no
updates, analytics or crash reports. It reads one value from your game profile, the
telemetry passphrase, keeps it in memory only, and never writes it down, logs it or shows it. For
the on-foot and blueprint pages it reads the game's `Game.log`, and takes from it only your own
character's items, injuries, treatment and death, and the blueprints you received, those also from the
older logs in `logbackups`. It never changes, copies or sends a log, and `--no-game-log` turns it off.
For ship models of your own it looks at the names of the files in its own folder and its `ships`
folder, and reads the model of the ship you are in. For AUTO-READ it reads the scan number, and what
the mining HUD says of the rock, that SC Mining Overlay or SC Watch leaves in a small file; it doesn't look
at the screen itself. While you sit in a mining ship it asks for the rock with a small file of its own
beside it, `ask.json`, which holds its name and the time and goes when you leave the ship. It keeps your
mining set-up, targets, hold, refinery jobs, hunts and the names of your blueprints in one file on your
computer, `player.json`, and what the SHOPS page was told in `shops-list.json` and `shops.json` beside it.
Apart from that it writes only two things, when you ask for them: the action
list with `--list-actions`, and, on KDE Plasma, one rule in KDE's window rules with *KEEP THE GAME IN
FOCUS* (it reads those rules to show whether that is on). The two-minute performance graphs live in
memory only.

**Game data.** `game-data.json` in the download has the names and numbers of the game's rocks, mining
gear, blueprints and missions. They are from the game's files, copyright Cloud Imperium Games, as
extracted by players in
[StarCitizenWiki/scunpacked-data](https://github.com/StarCitizenWiki/scunpacked-data). The shops and
prices on the SHOPS page are those of Cornerstone's
[Universal Item Finder](https://finder.cstone.space), with thanks.

**What it does in the game.** Only what you press: each press of a button or switch sends the game
one action, once. The buttons on the screen change by themselves with what you are doing, but
nothing it reads makes it send an action. It has no macros. The missile warning only shows what the
game says.

**Artwork.** It has none of the game's. Every shape in it, the ships too, is drawn by the program.

**Install.** Download the zip (Windows) or the tar.gz (Linux), unpack it anywhere and run
`sc-watch-mfd`; nothing is installed. Or turn on the **SC Watch MFD** module under *Settings →
Modules* in SC All-In-One 0.4.0 or later, which installs, updates, starts and stops it for you. In
the game, turn on *Options → Comms, FOIP, VR & Head Tracking → Game Telemetry*, and *Game Telemetry
Actions* there if you want the buttons and switches to work. `sha256sums.txt` has the checksum of
each download. Windows may warn about an unrecognised publisher because the build isn't
code-signed: choose *More info*, then *Run anyway*.

**Licence.** This project's own code is under the MIT licence. CIG's Star Citizen SDK, built into
it, is under the Star Citizen Developer Terms and Licence. Both come with the download
(`LICENSE.txt` and the `licenses` folder).

**Support and privacy:** [Issues](https://github.com/SC-Watch/sc-watch-mfd/issues). Please don't
post your telemetry passphrase anywhere.
