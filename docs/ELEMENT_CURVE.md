# The element introduction curve: my recommendations

Written 2026-11-26 after a four-part research pass (`docs/ELEMENT_RESEARCH.md` is the full sourced report; the notes behind it are in `research_notes/Element tutorial curve design/`). **What is sourced and what is mine is marked.** The evidence supports the *principles* well and gives **no numeric rule** for how many elements per act, so every number below is my judgement, built on those principles.

## The principles the evidence supports (sourced)
1. **Isolate, then escalate.** First use of a mechanic is in a place where failure is impossible or cheap (Mario 1-1, Portal's chambers, Nintendo's four-step: introduce, develop, twist, conclude).
2. **Combination levels do the long-term teaching.** Portal's level 18 adds nothing new and is hard because it combines; Baba Is You reuses a word its area introduced.
3. **About four chunks of working memory** (Cowan 2001). So at most one unfamiliar element at a time while two or three are automatic.
4. **Space the recall** (Cepeda 2006 and later meta-analyses): the element returns later, not only right after it is taught.
5. **Text is the weakest teacher** (Factorio's own post-mortems: about 22 pausing dialogs, testers followed steps without understanding). Put the message where the failure happens.
6. **Tutorials help most in the most complex games** (Andersen et al. CHI 2012: up to +29% play time in the complex one, nothing in the simple ones). Pixbots is the complex kind.
7. **Par after understanding, not before** (Zachtronics histograms; no evidence either way on whether par hurts beginners).

## What I recommend (judgement; the numbers are mine)

### How many, in what order
Ten elements over the campaign, **never two in the same block of waves, one new element about every 12 to 25 waves, one or two per act**, and the first act, which already teaches enemy roles one at a time (`docs/ACT1.md`), gets the fewest.

| Act | Waves | New element | Why this one now |
|---|---|---|---|
| 1 | 1 to 25 | **Kinetic** (the baseline you start with) and **fire** (the first infuser) | Fire is the simplest to read: a visible burn. The infuser concept is taught once, with fire. |
| 2 | 26 to 50 | **Ice**, then **lightning** | The first control effects (slow, chain). Different from burning, so the player learns "elements do different jobs". |
| 3 | 51 to 75 | **Pierce**, **poison** | Role counters: pierce against shielded and tough roles, poison against healers (the support role heals). |
| 4 | 76 to 100 | **Vortex**, **explosion** | Positional and area elements; the first three-way combination waves. |
| 5 | 101 to 125 | **Vampiric** | Sustain; a recombination act. |
| 6 | 126 to 150 | **Nuclear** | The capstone, taught last (Genshin held Dendro back until it had something to react with). |
| 7 and 8 | 151 to 200 | none | Combination and mastery, Portal's no-new-concept level. |

**My bias, stated:** I put poison in Act 3 because the support role (heals, from wave 16) is its natural target, so the lesson answers a problem the player already has. If you would rather teach every damage-over-time element together, move poison to Act 1 beside fire; the report's order puts it in Act 3 too.

### The four-beat cycle for each element (my adaptation of the four-step)
1. **A routing puzzle** with a forced first path and no fail state (the infuser set to the new element, one amplifier, one mount; the packet visibly changes colour).
2. **A lone easy wave** where the new element is the obviously right answer (an enemy role it is strong against, alone, no other new role that wave).
3. **A twist** a few waves later: the element meets one thing the player already knows (a known role, or one known element).
4. **A later recall**: a combination wave at the act's end with no new element, and again one or two acts on as a condition of a boss or the tournament.

### How to teach interactions without text
- **Define all ten elements with a tiny shared grammar** (Breath of the Wild runs on three rules). Mine: *each element is strong against one or two roles and weak against one* (a table in `config/tables/`, so mods can change it), and *one reaction rule for pairs* (a second element landing on a target already marked by the first does a bonus effect). The tenth element is then a new instance of the grammar, not a new grammar.
- **Teach a pair in a routing puzzle** where both elements share a hex path and the result is visible, then confirm it in a wave.
- **Colour, icon and sound for every element**, never colour alone: the HUD and the codex show a shape per element (accessibility; this guideline is standard practice, not from the research).

### How to avoid overload
- **Gate the garage's element picker by act.** Today every infuser can be set to any of the 11 elements from the first minute; that is the largest overload risk in the game. Unlock an element when you meet it (a Frank line and a toast the first time one drops or appears), and show only the unlocked ones in the picker. The Heartwood testbed and `--retail` off keep everything open.
- **Complexity on demand:** veterans can open the codex early; new players are never forced to.
- **A novelty budget per wave:** at most one new thing (element *or* role) in a wave; the second is held to the next block. Act 1 already spends the budget on roles, so it gets two elements, not four.
- **Skip and replay** on every puzzle; hints only after the player is stuck (about two minutes), never at the start.

### Puzzles
- **About three teaching puzzles per element** (two for the easy ones: kinetic, fire; four for the hard ones: vortex, nuclear) and **one no-new-rule combination puzzle after every three or four**: roughly **30 in total**, plus the **10 to 12 core-routing puzzles** (source, route, splitter, amplifier, sink, loss) that come first. The five lessons already in `config/puzzles/` plus the two added tonight are the start of the core set.
- **Scoring:** complete or not while learning; par and medals shown **after** the solve; a histogram built from the solver's and your own solutions as the baseline. (My solver finds *a good answer*, not always the best; par is labelled that way.)

## Where the evidence is thin (so where I am guessing)
No source gives a per-act or per-minute element count; no source says how many exposures count as "learned" or how long to wait before the recall; nothing on whether par discourages beginners; nothing on a ceiling for statuses on screen at once; the accessibility advice is practice, not research. The Genshin tutorial order and the Pokemon gym order were only partly confirmed. **Treat the table above as a hypothesis to test in the five outside playtests (`docs/PLAYTEST_SCRIPT.md`), not a result.**

## What I would build next, in order
1. The element gate on the garage picker, with the unlock toast and a codex entry (small, high value, and it makes every later step matter).
2. The element-versus-role table in `config/tables/` and the shared reaction rule.
3. The two new puzzle families (element and pair puzzles) using the solver.
4. The recall waves in the director's plan for each act.
