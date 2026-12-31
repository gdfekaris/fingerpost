# Fingerpost run: before

2026-12-31 · fake fake-model · prompts v1 · 3 pages · 5 questions

Routing: 2/5
Answers: 1/3 checked · 1 unchecked · 1 not applicable

| ID | Question | Expected page | Routed to | Routing | Answer |
|---|---|---|---|---|---|
| q01 | how do I get rid of the white flakes in my water | descale-the-kettle.md | replace-the-filter.md | miss | pass |
| q02 | the mesh in the spout is torn, how do I swap it | replace-the-filter.md | replace-the-filter.md | hit | fail |
| q03 | how long will it keep the water hot | set-the-keep-warm-timer.md | set-the-keep-warm-timer.md | hit | not_found |
| q04 | can I make coffee with it | none | descale-the-kettle.md | miss | skipped |
| q05 | my water tastes chalky | descale-the-kettle.md or replace-the-filter.md | none | miss | unchecked |

## Misses

- q01 routing: expected descale-the-kettle.md, chose replace-the-filter.md.
- q02 answer: missing "KF-20".
- q03 answer: the model replied NOT_FOUND for set-the-keep-warm-timer.md.
- q04 routing: expected no page, chose descale-the-kettle.md.
- q05 routing: expected descale-the-kettle.md or replace-the-filter.md, chose no page.

## Answers to read

### q02 · fail

Question: the mesh in the spout is torn, how do I swap it

> Pull the filter up by its tab and slide a new one in.

### q05 · unchecked

Question: my water tastes chalky

> Descale the kettle with citric acid.
> Then rinse it three times.

5 questions is a small sample. Each question ran once; model output can vary
between runs.
