# World explorer

In **Overview**, open the map layer selector above the regional atlas. Drag
the map and use the zoom buttons (up to 64×). Select a point to outline its
saved atlas cell. The inspector below the map shows the raw sample and
sector coordinates, including latitude and wildlife counts where available.
**Zoom to cell** centers that sample and **Follow drainage** moves one step
along the stored downstream path. The drainage button disappears at an outlet.

* **Temperature**, **Moisture**, **Runoff** and **Discharge** show the original
  atlas grid, including lake cells. Each color scale spans the current world's
  recorded values. Discharge uses a logarithmic scale. Gray indicates a missing
  measurement. The inspector preserves numeric zero. Temperature shows mean
  climate in °C. Water variables use the simulation's own units.
* **Resources** shows purple diamonds and remaining stock at recorded resource
  sites. Select a diamond to inspect the sector's stocks and renewal details.
  Playback uses the stock recorded on the selected day. A world can have
  settlements without separate regional resource sites.
* **Fields** and **Structures** add counts to settlement labels, including
  during playback where retained. Structures count the site's structure
  records. The buildings total in run comparisons counts completed public works.
  A dash indicates an unavailable historical measurement.
* The illustrated terrain map uses interpolation. Its decorative relief and
  trees do not add detail to the simulation. The static atlas and climate
  fields stay fixed while the timeline moves.

* **Groups** shows located groups, with caravans in orange. Inspect their
  sector for recorded population, destination and status. Historical records
  without coordinates or a known location stay off the map.
* **Trade** draws direct links between the endpoints of recorded trips at
  the latest checkpoint. Thicker lines indicate more deliveries. Dashed
  links do not imply a particular journey path.
* **Control** labels settlements by their recorded controller. **Food
  capacity** labels them with the engine's estimated number of residents
  that local food production, labor, and recent trade can support.

Select a settlement marker or a table row. The settlement panel below the
map lists housing, timber, condition and other recorded attributes. Expand its
sections to inspect public works and their builders, field ownership and
harvests, herd management, catchment attributes, household equipment and
resident skills. Where recorded, the panel includes plot fertility,
merchant coins and declared origin and household profiles. Select a named resident, builder, keeper or plot owner to
open their family and migration records under **Population**.

Households are grouped by ID within each site. The directory counts living
people actually there. Household assets can remain at a site without residents.
A treasury appears only at the location recorded in its wallet. Settlement
details use the latest indexed checkpoint. During playback use **Latest** to
restore these details. The atlas locates settlements by sector. The viewer
does not invent building footprints or infer political borders from ownership.

For older indexes, reimport a valid full save to enable the extra layers.
Layers absent from the original save remain unavailable.

## Local plan

Select a settlement on the latest checkpoint and expand **Local plan**.
Select a building, ruin or outdoor plot in the map or menu. Zoom to inspect
doors and lanes. **Download for Teros** saves the same playable JSON that
supplied the map. Use **Play settlement** in the updated Godot client.

**Saved settlement** identifies a persistent plan. Check the village center
for the number of ruined and reclaimed lots. Select a ruin to see its collapse date and its remaining condition. The heirloom
summary lists each dated event that increased the artifact’s value.
**Derived terrain** indicates an older save without a stored plan.

The Rust simulator needs the `physical_settlement_v1` capability. Rebuild
and restart the service after updating. Observatory records a reference
to the latest validated save during indexing. Reimport a retained save
under its original run name if an older index lacks the reference.

The server checks that the file still matches the index, then revalidates
it through the Rust exporter on demand. It prepares one plan at a time,
keeps up to 32 recent exports in memory and removes temporary output.
A rotated save can require a refresh. The plan is unavailable for historical
samples. Downloaded exports include the settlement census and recent events.

For a focused browser check, run this from the simulator checkout with a
completed checkpoint and a settlement containing buildings.

```sh
python3 tools/observatory/check_plan.py build/day365.json settlement/15/12
```

### Timber and craftsmanship

In **Local plan**, select the village center to see local timber, building
style, leading artisan, practice and trade counts. Choose a building or
ruin to inspect its timber. Open **Material properties** for the multipliers
and supplier deliveries, usage and payments. Eligible ruins show their
recoverable timber count. An heirloom lists its material, origin and first
founder when known. Older persistent plans gain this information after the
next completed day on the updated engine.

Choose **Infestations** on the current world map to locate packs and inspect
their sector for population, food use, births, hunting and starvation.
The layer reads the latest checkpoint. Older worlds need the infestation
model enabled before they have pack records. **Resident races** in run and
batch configuration defaults to human. Mixed uses 8:1:1 weights for humans,
elves and dwarves. Equal starts each with the same weight. A matching homeland doubles the local founder weight.

The Infestations legend shows total records against capacity, including
extinct packs. Select a sector to see threat at hunting time, the last prey,
remaining meals, wildlife and monster kills, losses to predators, player
kills and resident hunts. For long living_v3 runs choose **Pack records**
in the run or batch form. A larger limit gives splinter groups room to form
and does not increase the number of starting packs.
