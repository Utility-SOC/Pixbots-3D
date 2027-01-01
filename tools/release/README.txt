PIXBOTS
A toy-table war in the back of a game shop.

Build your own boxy little war machine hex by hex in Frank's garage, then
fight it out on a tabletop against waves of bots that learn how you play.

  - Start:     double-click "pixbots" (Linux) or "pixbots.exe" (Windows).
  - Everything is on: vehicles, power-ups, bosses and more. For the
    plainer game without them, run "play-classic.sh" (Linux) or
    "play-classic.bat" (Windows), or start with --classic. One at a time:
    --no-vehicles, --no-bosses, --no-powerups and so on. --heat adds the
    experimental heat system (guns vent when they overheat).

SOUND AND ACCESS
  Stereo: sounds come from where they happen, so headphones help you find a cloaked bot or a tank.
  Settings has colour-vision profiles and a language choice. Translations go in config/lang.

ALSO IN THIS FOLDER
  pixbots_modtools   Double-click it to make mods: change the multiplayer modes or make your own, translate
                     the game, turn a recording into its music, edit characters, tables and scenes.
                     MODTOOLS.md explains each page.
  pixbots_host       Run several servers from one machine, each its own row in the multiplayer browser.
                     Double-click for the window, or "pixbots_host --headless hosting.json" in a terminal.
  pixbots_tools      The command-line checker: "pixbots_tools check ." and "pixbots_tools check --mods ."

CONTROLS (all keys can be changed in Settings)
  W A S D        drive          Mouse         aim
  Left click     fire           Right click   zoom
  F              second fire group  [ ]      switch fire group
  V              lock the enemy at the crosshair; T the closest, R the previous one
  Shift          jumpjets       Q / E         turn the legs
  Tab            the garage     Enter         start the next wave
  G / 5          use / pick a power-up
  F9             photo mode (the game pauses; Enter saves a picture to Pictures/Pixbots)
  Esc            pause menu (settings, save, load, quit)

YOUR SAVE
  Linux:   ~/.local/share/pixbots3d
  Windows: %APPDATA%\Pixbots
  The War Room's notes on how you fight live there too (learned.json). Delete
  that file and the enemies forget you.

NEEDS
  Linux: x86-64, glibc 2.35 or newer (Ubuntu 22.04, Mint 21, Fedora 36 or
  later), OpenGL 3.3, ALSA for sound.
  Made and tested on an Intel HD 4000 laptop: if it runs there, it runs.

The libraries and fonts the game is built with, and their licences, are in
THIRD_PARTY_LICENCES.txt.

This is an early alpha. Nothing is for sale in the game and nothing ever
will be: every paint and kit is earned.
