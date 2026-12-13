# Comparison lab

Open **Compare runs → Comparison lab**. Pick two indexed runs under **All runs**
or select an existing batch first. The lab loads both run histories on demand.
When possible, a batch opens with the same seed from two configurations.

## Reading the histories

A is the solid baseline and B is the dashed candidate. The plot uses simulation
days. The readout gives B minus A at the selected shared map day. Lines join
recorded observations. A dash means the value was unavailable on that day.
Latest checkpoints can be at different days.

* Births and deaths are cumulative since day zero. The rates count events
  over the previous 30 days per 1,000 people alive at the start of that
  window. Both observations must exist and opening population must be positive.
* Migrant departures count people in recorded departing groups cumulatively.
  Someone moving twice can count twice. Incomplete archives can undercount.
* Meals per person divides recorded settlement stores by the living population.
* Wildlife, harvest, livestock and buildings require indexed checkpoints.
  Reimport older saves to populate missing trend data.

Click the history plot to seek to the nearest shared day. **Play** and the slider use the intersection of retained map days. Choose a
settlement measure, zoom and drag either map, or tap for both chunk totals.
A and B show the saved biome grid and roads with settlement markers. The
difference map requires matching seeds, chunk grids and known physical widths.
Its markers compare chunk totals at identical indices. Locations may still
have different terrain across world models. No settlement means zero. Gray
marks missing data. Blue marks increases and orange marks decreases.

## Comparing configurations

Under **Matched seeds**, choose two configurations and a metric from **Results
by configuration**. Only pairs with the same seed, the same target day and
both runs completed at that day enter this analysis. This can give a different
mean than the all-completed summary above. Failed or unfinished runs can bias
the matched sample. Check the completion counts.

Each row reports the mean, median, linearly interpolated 25th and 75th
percentiles and sample standard deviation. The Δ row summarizes differences
within pairs. Its 95% Student t interval estimates the mean difference assuming
independent seeds and approximately normal differences. At least two pairs are
required. Treat small samples and repeated searches across metrics cautiously.

The adjustable decline flag compares the paired sample means as a percentage
of the baseline. A zero baseline has no relative change. The default 10%
threshold is a screening aid. Select a flagged metric to inspect it. Decide whether a decline matters for this world
and metric before treating it as a regression.

Run `python3 tools/observatory/check_lab.py` from the repository root with the
release simulator, Chromium and Playwright installed for the browser checks.

### Trade and treasury measures

Open orders, active caravans and escrow are recorded census values. Delivered
goods sum the delivery counts in retained group commerce records at full
checkpoints. Compare checkpoints with similar retention. This measure can
fall if groups leave the archive. The Gini index measures inequality among
recorded commerce wallet balances, including empty wallets. Zero means
equal balances. The index is unavailable for fewer than two wallets or a
zero total. It excludes personal purses, property and other assets.

### Environmental differences

Select **Biome and lakes**, **Elevation**, **Mean temperature**, **Moisture**,
**Runoff** or **Discharge** in the shared map selector. These are static
atlas samples, so playback changes the selected day on the chart while the
terrain stays fixed. The numeric maps share a gold-to-teal scale. Point at
a cell for values in both runs.

The difference panel requires matching seeds, extent, chunk grid and atlas
resolution. For numeric samples blue means higher in B, orange means lower,
and intensity scales with the largest absolute difference. For biome and
lake classes blue means the class changed. Gray indicates missing evidence.
The count includes only cells recorded in both worlds.
