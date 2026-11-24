# Data copied from Pixbots-G

Copied 2026-11-24 so Pixbots-3D runs and tests without the G folder or G's save data on the machine.
G is the source of truth for these files only historically: edit the copies here, not G.

| Here | From |
| --- | --- |
| `config/enemies/*.json` | `Pixbots-G/config/demo_builds/` (the enemy roster) |
| `config/g/cutscenes/*.json` | `Pixbots-G/config/cutscenes/` (G's shop and tutorial scenes, for porting) |
| `config/g/{campaign,default_squads,dialogue,tutorial}.json` | `Pixbots-G/config/` (campaign beats, squad templates, dialogue pool, tutorial script, for porting) |
| `config/g/loadouts/full_auto.json`, `full_myth80.json` | your G save data (`~/.local/share/godot/app_userdata/Pixbots-G/loadouts/`), used as test fixtures |

G commit at copy time: fb871bb.
