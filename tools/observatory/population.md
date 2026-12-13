# Population in the World Observatory

Choose **Population** to review the latest indexed checkpoint. Use the family
directory to find a resident by name, household or last recorded location.
Select any relative to move through generations. The search and selected
person survive refreshes for the same world. Names in the mortality and
migration panels also open the corresponding family record.

## How to read the numbers

- The roster includes every named person retained in `society.people`.
  Living residents form the age distribution. Age is measured in complete
  365-day years at the saved day or at death. Children are under 16. Sex
  comes from the saved assignment. The chart discloses unrecorded assignments
  separately.
- Births count people born strictly after the society's starting day. The
  initial roster can already include children. Deceased newborns count in
  both births and deaths.
- The tree follows recorded parent IDs. People with a shared parent include
  half siblings. Additional caregivers appear separately. An absent parent
  record does not establish biological unrelatedness.
- Mortality counts individuals marked dead. A matching personal receipt on
  the death day identifies the cause. An aggregate famine or missing record
  alone cannot establish the cause. These are counts, not annual rates.
- Departures count completed household departures and displaced cohorts.
  Migrants count distinct named members across those departures. A person
  moving twice contributes to two journeys and one migrant. A destination
  reported at departure can differ from the first subsequent admission,
  founding, refounding or community reformation. Without confirmation the
  panel leaves settlement unresolved. Routine travel and rejected proposals
  do not count as departures.

## Projection and checks

`population.project(world)` expects a Rust-validated export. It reads one
compressed chronicle block at a time, checks its decompressed length and
SHA-256, and merges the tail and nonarchived diagnostic events. For earlier
saves without a durable archive the available event history can be incomplete.
The returned JSON contains fields for display and family links. It excludes
decision inputs, gene records and raw receipts. The browser builds the reverse
child and journey indexes locally and pages the resident and journey lists.

From the simulator checkout, run these checks after building the release CLI.

```sh
python3 -m unittest discover -s tools/observatory -p test_population.py
node --check tools/observatory/population.js
```

The regression test generates a seed 73 mixed region with 24 founding parties,
advances it through day 315 and checks an archived famine and a household
that returned to its former settlement after initially targeting another.
Smaller cases exercise birth boundaries, missing proof, invalid compressed
history and duplicate receipts for the same displaced cohort.
