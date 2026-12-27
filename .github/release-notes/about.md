---

### About SC Watch MFD

A multi-function display (MFD) for Star Citizen, from the game's own telemetry: your ship,
navigation, pilot and game data on a second screen or a small monitor in a cockpit build, with
buttons for the ship's controls that change with what you are doing.

**This project is unofficial and independent. It is neither endorsed nor supported by Roberts Space
Industries or Cloud Imperium Games.**

**How it uses your data.** It reads the game's telemetry on your own computer and makes no other
connections: no updates, analytics or crash reports. It reads one value from your game profile, the
telemetry passphrase, keeps it in memory only, and never writes it down, logs it or shows it. For
the on-foot page it reads the game's `Game.log`, and takes from it only your own character's items,
injuries, treatment and death. Those stay in memory; it never changes, copies or sends the log, and
`--no-game-log` turns it off. For ship models of your own it looks at the names of the files in its
own folder and its `ships` folder, and reads the model of the ship you are in. It saves no history and writes only two things, when you ask for
them: the action list with `--list-actions`, and, on KDE Plasma, one rule in KDE's window rules
with *KEEP THE GAME IN FOCUS* (it reads those rules to show whether that is on). The two-minute
performance graphs live in memory only.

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
