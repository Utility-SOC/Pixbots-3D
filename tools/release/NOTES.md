# What is new

## Mod tools, in the download
- **`pixbots_modtools`** is now part of the Windows and Linux downloads, with its own launcher: double-click it. `MODTOOLS.md` beside it explains each page.
- It edits cutscenes, characters, animation, terrain, cameras, builds, tables and every other data file, makes and checks mods, and packs them to share.
- Everything it writes is checked by the same code the game reads it with.

## Make your own game modes
- **Game modes > Make your own**: choose a table, one side or two, capture rings and a clock, then add rules of the form "when this happens, do that" (waves, reinforcements, vehicles, messages, moving the ring, winning).
- Four starting patterns: survive the waves, king of the hill, race to a score, assault. "Try it with bots only" plays a match unseen and tells you how it ends.
- Two ready-made modes are included: **Last Stand** and **Two Hills**.
- The built-in modes' numbers (waves, lives, costs, score limits, respawn time, gold, cooldowns) can be changed too.
- Modes are data only: a file can hold nothing but the listed words and numbers in range, so a mod or a stranger's server cannot run anything on your machine.

## Hosting
- **`pixbots_host`**: run up to eight servers from one machine, each with its own mode and port, each a separate row in the multiplayer browser. It has a window, or runs in a terminal with `--headless`.

## Playing together across versions
- This release and 0.1.0-alpha.20261214 can join each other's LAN games. The exception is a host using changed rules or a custom mode: older games are told to update.

## Sound
- Stereo: the music's instruments are spread left and right, and effects come from where they happen.
- Cloaked bots and tanks can be located by ear; when none is near, you hear the nearest enemy engine.
- **Your own music**: the modtools turn an MP3 or WAV into music the game plays, with instruments made after the recording. This needs two free tools you install yourself, ffmpeg and basic-pitch; the Sound import page tells you how and stays locked until they are found.

## Languages and seeing
- Translations: the modtools' Language page, a Language setting in the game, and `--lang-collect` to gather untranslated lines. No translations are shipped yet.
- The game now draws Latin, Cyrillic, Greek, Hebrew, Arabic, Thai, Chinese, Japanese and Korean text, among others. Indic, Khmer, Myanmar and Tibetan scripts are not supported yet.
- Colour-vision profiles in Settings: off, deuteranopia, protanopia, tritanopia.

## Fixes
- **Garage input on Windows**: fixed mouse clicks being swallowed and the OS cursor locking when entering the flat garage after starting a new game (`needs_free_cursor` now keeps the cursor free in the flat garage, cutscenes, sculpting, paint shop, and menus).
- **Windows launchers**: added `play.bat`, `play-classic.bat`, `modtools.bat`, and `host.bat` using `pushd "%~dp0"` and `%*` argument forwarding.
- **Body kits**: tile markers and protruding weapon muzzles are now hidden under fitted body kits.
- **Modtools startup**: `pixbots_modtools` now opens immediately with a startup progress bar while loading configs.
- The data check now covers every file under `config/`, not only scenes and characters.
- A new mod's name can no longer put it outside the mods folder, and a mod's story can no longer point at files outside the game.

## Also in this release
- **Carrier piloting & RTS orders**: pilot the Carrier (`V`) while keeping the command bar and selection rings (`C` toggles Command Cursor, `F1`–`F5` launch units); mixed vehicle + bot selection (`Shift`-select, `Ctrl+A` select all); Right-Click enemy **Target** orders and `P` **Patrol** routes.
- **Customize submenu, Kit Sculpting & Hobby Workbench**: new `CUSTOMIZE ^` drawer with **Kit Sculpting** (5 shapes, end tapering, Pull/Push/Inflate/Flatten/Pinch/Grab/Round/Square/Move brushes, live X-symmetry, `Shift`=Smooth, `Ctrl`=Invert, Undo/Redo, 3-axis rotation & scale, surface snap, limb mirroring), **Paint Shop**, and **Build It Yourself** all set on a 3D hobby workbench with cutting mat, paint pots, tools, and pegboard.
- **Standalone Server Host (`pixbots_host`)**: in-depth 4-tab server configuration GUI (General & Mode, Players & CPU, Mode Rules knobs, Network & Mods), deterministic CPU bot backfill in plain modes, and mode/map/CPU bot visibility in the LAN server browser.

## Credits and licences
- Text in other scripts uses GNU Unifont, under the SIL Open Font License (see `UNIFONT-LICENSE.txt`).
- ffmpeg and basic-pitch are not included; each has its own licence.
