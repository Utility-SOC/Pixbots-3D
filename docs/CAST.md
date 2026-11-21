# The cast: signature looks (decided 2026-11-21)

Everyone in the story is a bell like Frank, but each kid has **one look you can read in silhouette first and colour second**. Code: `crates/pixbots_app/src/cast.rs` (`build_person`, 31 figures, tests); a scene file asks for one with `"figure": "kid:<id>"` (`config/story/scenes.json` cast). Pictures: `review/cast/`. `pixbots --lineup cast` shows everyone, `--lineup kid:declan` one at a time.

Kids stand **in front of the counter** (actors entered at a depth past Frank's line), so a signature look on the body shows; Frank and the radio stay behind it. Scenes with two or more kids use the wide shot.

## The seven you asked for
| Kid | Look |
|---|---|
| Leo (G: the stealth twins, sniper) | creepy twin: black body with white stripes, huge unblinking eyes, a stitched seam where a mouth would be, a white bow |
| Luna (G: the stealth twins, assassin) | the other twin: white body with black stripes (the exact inverse), the same stare and seam, a black bow |
| Declan (G: the Trapper) | alt/goth: a black bell with a spiky 80s thrash-band logo across the chest (white and red spikes in a starburst with jagged lettering above and below), studded collar, violet mohawk, smudged eyeliner |
| Vance (G: the Wall) | a grown man in a business suit: pinstripe navy, lapels with notches, a white shirt and collar, a red tie with a clip, a pocket square, thin glasses, a comb-over, a briefcase |
| Zane (G: the Speedster) | sci-fi superfan: a bright yellow uniform with a black collar and a gold delta badge, glowing antenna bobbers, a glowing tube sword, a ray-gun pin, star stickers, a cyan visor lens |
| Chloe (G: the Swarm Weaver) | lolita goth: black and burgundy, a flared ruffled skirt and lace hem, a lace headdress with a big bow, a lacing bodice and cross pendant, a parasol |
| Sammy (G: the Scavenger) | the slob: a rumpled brown-grey bell with mustard and ketchup stains, crumbs, an untucked crooked hem, an untied shoe, a crooked hat, flies, chips, a can on a string |
| Beatrice (G: the Meticulous) | awake for forty days: a washed-out grey-green bell, giant purple eye bags and bloodshot half-lidded eyes, frizz, a pencil behind the ear, sticky notes all over, a notebook, a huge steaming mug |

(The mapping to G's names is my pick; change which regular is the goth, the suit or the sci-fi fan in `scenes.json` and `cast.rs` freely. Vance suits the grown man because he is the Wall: a fortress, an insurance adjuster.)

## Everyone else
| Who | Origin | Look |
|---|---|---|
| Arthur | G: the rich kid | a navy blazer with gold trim and buttons, a gold chain, shades pushed up on the forehead, slicked blond hair, a gold watch |
| Grog | G: the bruiser | a broad red-brown bell, a red bandana, spiked pauldrons, scars across the window, an oak cask strapped across his back (iron hoops, a brass tap, leather straps over the chest) |
| Rudy | G: the overclocker | soot patches, singed hair tufts, cracked goggles on the forehead, a fire extinguisher on the belt, a wisp of smoke |
| Professor P. | G: the alchemist | a white lab coat, a rack of glowing test tubes on the chest, green goggles, a grey hair puff, a bow tie |
| Maya | G: the sniper | a hood up, one red scope lens, a long case on her back, camouflage scraps |
| Jin | G: the gambler | a green eyeshade, a black waistcoat, a bow tie, cards in the band, dice earrings |
| Rex | G: the mimic | split down the middle: half the player's blue, half his own orange, a COPY tag, two lamps |
| Hrothgar | **Heartwood's** mad battle-wizard (G: Elite Four) | a moss-green robe with bark trim and a leaf hem, a crooked bent hat with a flopping tip, wild white hair, an uneven beard, one eye too wide, a gnarled staff and an open book that both float beside him (nothing holds them) |
| Cosplayer | new | a cardboard-and-duct-tape mecha costume: shoulder boxes, a painted chest panel, a tall paper crest, a foam sword, a convention badge |
| Coach | new | a taller adult bell in a red tracksuit with white stripes, a cap, a whistle, a stopwatch, a big moustache, a clipboard |
| Preppy hall monitor | new | a navy blazer with a crest, a striped tie, a plaid hem, an orange HALL MONITOR sash, neat hair, round glasses, a clipboard |
| Marching-band kid | new | a little bit ska: a checkered lower half, a red band jacket with gold braid and fringe, a plumed shako with a checker band, a trumpet hovering beside his head |
| Influencer | new | a pastel pink bell, a phone held up over the face (a glowing screen, REC dot, hearts), a ring light on a selfie stick |
| Tiny kid with a huge bot | new | a small orange bell with a controller, a giant chunky robot towering behind |
| Dan | G: the barbarian (Elite Four) | **barbarian**: a plain starter-grey bell (no custom parts, true to G) in furs: a shaggy fur mantle, a horned iron cap, red war paint across the window, braided beard, a studded belt, a big double-headed axe (and a joke tape measure: he still works at the hardware store) |
| Evan | G: the rogue (Elite Four) | **stealth rogue**: a dark grey-green bell under a deep cowl, a mask with only an eye slit, a knife bandolier, twin daggers at the hips, a tattered cloak, a small notebook (your file) in his belt |
| Silas | G: the shady kid | a hood lump under a cap pulled low, a trench front with pockets of wrappers, a row of watches and a calculator, one raised brow |
| Parents (A and B) | new | long coats with a scarf and worried brows; B has a felt hat, a handbag and a brooch |
| Inspectors (A and B) | new | very tall dark bells with a red visor slit instead of a window, a silver tie plate, a serial number |
| The Trainer | G: the Corp AI | a floating cyan screen with glowing eyes and a status bar |
| The league radio | new | a speaker grille, a dial, an antenna |

## Not done
No animation beyond the cutscene hop; Joe (the Elite Four's odd one) has no figure; the figures are boxes like everything else (no cloth, no hair motion). The new six (cosplayer, coach, hall monitor, band kid, influencer, tiny kid) have one cameo line each (waves 45, 85, 35, 140, 20, 60); they could carry scenes of their own. Archetypes still open: a ghost-story kid, a toddler on someone's shoulders, a kid who only speaks through a puppet, a drone-racing kid, a chess-club captain.
