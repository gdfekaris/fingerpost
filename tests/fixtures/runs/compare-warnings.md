# Fingerpost compare: before → after

Before: 2026-12-31 · fake fake-model · prompts v1 · 3 pages · 5 questions
After: 2026-12-31 · fake another-model · prompts v2 · 3 pages · 4 questions

Routing: 2/5 → 4/4
Answers: 1/3 → 3/3

5 of 5 questions changed status. Those rows come first.

| ID | Question | Routing before | Routing after | Answer before | Answer after |
|---|---|---|---|---|---|
| q01 | how do I get rid of the white flakes in my water | miss | hit | pass | pass |
| q02 | the mesh in the spout is torn, how do I swap it | hit | hit | fail | pass |
| q03 | how long will it keep the water hot | hit | hit | not_found | pass |
| q04 | can I make coffee with it | miss | hit | skipped | skipped |
| q05 | my water tastes chalky | miss | — | unchecked | — |

## Cards that changed

| Page | Field | Before | After |
|---|---|---|---|
| descale-the-kettle.md | title | Kettle maintenance | Descale the kettle |
| descale-the-kettle.md | summary | Notes on looking after the kettle. | Remove limescale from the kettle with citric acid so that it boils quickly again. |

## Misses after

None.

## Warnings

- The two runs used different question sets (the questions hashes differ), so their scores do not compare like for like. Rerun both with the same questions file.
- The two runs used different models: fake-model and another-model.
- The two runs used different prompts: v1 and v2.
- The page set-the-keep-warm-timer.md is in the before run and not in the after run.
- The page boil-water.md is in the after run and not in the before run.

5 questions and 4 questions are a small sample. Each question ran once in each run; model output
can vary between runs.
