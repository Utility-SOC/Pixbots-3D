# The paint shop

Built 2026-11-22 (`crates/pixbots_build/src/paint.rs`, glue in `pixbots_app/src/main.rs` and `garage.rs`). Look only: paint changes no hit box, mass, energy or sim state (perf hash untouched).

- **Zones:** MAIN (torso, arms, head), LIMBS (legs, backpack), TRIM (crests, shoulders, shield rims). The starter bot is grey primer (the old steel palette).
- **Pots:** 28 in the rack (`paint::POTS`), from free primer up: basics 40 money, earth tones 70, brights 90, metals 160-180, rare 300. Bought once, owned for good. Money buys looks; Scrap makes things better (kept separate, as decided).
- **Money:** earned per wave cleared, `20 + 5 x wave` (even before the shop opens), saved in `<data>/paint.txt` with the owned pots and the scheme worn.
- **Opens at wave 20** with the story's paint tutorial (beat 20 now plays its scene because `paint_shop` is on once the shop is open).
- **Garage keys:** `P` main, `O` limbs, `I` trim step to the next pot (an owned one is free; a new one is bought on the way if you can afford it, otherwise skipped); `Y` Quick Paint wears the next livery, buying the pots it is missing (all or nothing, skipping liveries too dear). Message line shows the price and what is left.
- **Liveries (12):** one per maker in the house colours, plus Ember, Tidal, Gala Night, Candy Shop.
- **Switches (test/screenshots):** `--paint main,limbs,trim` (pot ids, `-` for primer) wears a scheme free; `--money N` sets the wallet; `--paint-shop` opens the shop before wave 20. Garage script steps: `paint main|limbs|trim`, `quickpaint`.
- **Not built yet (see `HOBBY.md`):** wash and drybrush layers, decals and freehand, kill-tally marks, per-slot colours, a paint contest, enemies' paint, a proper on-screen paint rack (today it is keys and a message line).
- **Tests:** `paint.rs` (7: rack and liveries sane, every maker has a livery, shut until wave 20 while money still comes in, buying never overspends, Quick Paint, palette, save round trip) and `validate.sh` step 12 (shut before wave 20, Quick Paint buys, saves and recolours).
