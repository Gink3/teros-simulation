"""Map layers from saved regional samples and exact checkpoints."""
import json
import zlib


def frames(world, known=()):
    graph = world["regional_graph"]
    sites = {s["id"]: s for s in graph["sites"] if s["kind"] == "settlement"}
    roads = {r["id"]: r["path"] for r in graph["roads"] if r.get("path")}

    def frame(rows, network, wildlife=None):
        points = []
        for key, row in rows.items():
            site = sites.get(key)
            if site:
                points.append(dict(id=key, name=site["name"], chunk=site["chunk"],
                                   population=row["population"], status=row["status"],
                                   food=row.get("food_reserve"), forage=row.get("forage_stock"),
                                   fields=len(row["fields"]) if "fields" in row else None))
        paths = [roads[key] for key in network if key in roads]
        return zlib.compress(json.dumps(dict(sites=points, roads=paths, wildlife=wildlife),
                                        separators=(",", ":")).encode(), 3)

    day = graph["simulation_day"]
    for sample in world["setting_history"]["snapshots"]:
        if sample["day"] != day and sample["day"] not in known and "regional_sites" in sample:
            yield sample["day"], 0, frame(sample["regional_sites"], sample.get("regional_roads", {}))
    current = {}
    for key, site in sites.items():
        fields = world["society"]["sites"].get(key, {}).get("farming", {}).get("plots", [])
        current[key] = dict(site, fields=fields)
    yield day, 1, frame(current, roads, cohorts(world))


def cohorts(world):
    wildlife = None
    if "regional_wildlife" in world:
        wildlife = [[*c["chunk"], c["population"], c["species"]]
                    for c in world["regional_wildlife"]["cohorts"] if c["population"]]
    return wildlife
