"""Map layers from saved regional samples and exact checkpoints."""
from bisect import bisect_right
import json
import zlib


def map_records(world, sample):
    """Saved stocks and group positions use the same sector coordinates as the atlas."""
    graph = world["regional_graph"]
    sites = {s["id"]: s for s in graph["sites"]}
    resources = []
    for key, stock in sample.get("regional_resources", {}).items():
        site = sites.get(key)
        if site:
            resources.append(dict(id=key, name=site.get("name"), chunk=site["chunk"],
                                  **{k: stock[k] for k in ("resource", "remaining", "capacity",
                                                           "renewable", "controller") if k in stock}))
    groups = []
    for key, row in sample.get("regional_groups", {}).items():
        if row["status"] == "dissolved":
            continue
        chunk = row.get("chunk") or sites.get(row.get("location"), {}).get("chunk")
        if chunk and (row.get("population") or row.get("kind") == "caravan"):
            groups.append(dict(id=key, chunk=chunk, kind=row["kind"], population=row["population"],
                               status=row["status"], destination=row.get("destination")))
    return dict(resources=resources if "regional_resources" in sample else None,
                groups=groups if "regional_groups" in sample else None)


def current_sample(world):
    day = world["regional_graph"]["simulation_day"]
    return next((s for s in reversed(world["setting_history"]["snapshots"]) if s["day"] == day), {})


def field_count(row):
    # Native food-support snapshots omit an empty plot vector.
    if "fields" in row or "food_support" in row:
        return len(row.get("fields", []))
    return None


def frames(world, known=()):
    graph = world["regional_graph"]
    sites = {s["id"]: s for s in graph["sites"] if s["kind"] == "settlement"}
    roads = {r["id"]: r["path"] for r in graph["roads"] if r.get("path")}

    def frame(rows, network, sample, wildlife=None):
        points = []
        for key, row in rows.items():
            site = sites.get(key)
            if site:
                points.append(dict(id=key, name=site["name"], chunk=site["chunk"],
                                   population=row["population"], status=row["status"],
                                   food=row.get("food_reserve"), forage=row.get("forage_stock"),
                                   structures=len(row["structures"]) if "structures" in row else None,
                                   condition=row.get("condition"),
                                   controller=row.get("controller"),
                                   housing_capacity=row.get("housing_capacity"),
                                   households=sample.get("regional_sites", {}).get(key, {}).get("households"),
                                   support=sample.get("regional_sites", {}).get(key, {}).get("food_support", {}).get("capacity"),
                                   fields=field_count(row)))
        paths = [roads[key] for key in network if key in roads]
        return zlib.compress(json.dumps(dict(sites=points, roads=paths, wildlife=wildlife,
                                                 **map_records(world, sample)),
                                        separators=(",", ":")).encode(), 3)

    day = graph["simulation_day"]
    for sample in world["setting_history"]["snapshots"]:
        if sample["day"] != day and sample["day"] not in known and "regional_sites" in sample:
            yield sample["day"], 0, frame(sample["regional_sites"], sample.get("regional_roads", {}), sample)
    current = {}
    for key, site in sites.items():
        fields = world["society"]["sites"].get(key, {}).get("farming", {}).get("plots", [])
        current[key] = dict(site, fields=fields)
    yield day, 1, frame(current, roads, current_sample(world), cohorts(world))


def cohorts(world):
    wildlife = None
    if "regional_wildlife" in world:
        wildlife = [[*c["chunk"], c["population"], c["species"]]
                    for c in world["regional_wildlife"]["cohorts"] if c["population"]]
    return wildlife


def treasury_gini(wallets):
    """Gini index (0–100) over treasury coin balances, including empty wallets."""
    balances = sorted(wallets.values())
    total = sum(balances)
    n = len(balances)
    if not total or n < 2:
        return None
    weighted = sum((2*i - n - 1) * x for i, x in enumerate(balances, 1))
    return round(100 * weighted / (n * total), 3)


def trends(world, info, known):
    """Derive cumulative vital events from person records, not the capped event log."""
    people = world["society"]["people"].values()
    born = sorted(p["born_day"] for p in people if p["born_day"] > 0)
    died = sorted(p["died_day"] for p in people if (p.get("died_day") or 0) > 0)

    current = {}

    def point(day, sites, roads, exact, trade):
        counts = [field_count(site) for site in sites]
        fields = sum(counts) if None not in counts else None
        values = dict(day=day, births=bisect_right(born, day), deaths=bisect_right(died, day),
                      fields=fields, roads=len(roads) if roads is not None else None,
                      ruins=sum(s["status"] == "ruined" for s in sites),
                      wildlife=None, harvest=None, livestock=None, buildings=None)
        if trade:
            values.update(caravans=trade.get("caravans"), orders=trade.get("open_orders"),
                          escrow=trade.get("escrow"), gini=treasury_gini(trade.get("treasuries", {})))
        if exact:
            if "commerce" in world["society"]:
                values["delivered"] = sum(g.get("commerce", {}).get("delivered", 0)
                                          for g in world["society"]["groups"].values())
            for key in ("harvest", "livestock", "buildings"):
                values[key] = info[key]
            if "regional_wildlife" in world:
                values["wildlife"] = sum(c["population"] for c in world["regional_wildlife"]["cohorts"])
        return day, int(exact), json.dumps(values, separators=(",", ":"))

    for sample in world["setting_history"]["snapshots"]:
        if sample["day"] == info["day"]:
            current = sample
        elif sample["day"] not in known and "regional_sites" in sample:
            yield point(sample["day"], sample["regional_sites"].values(), sample.get("regional_roads"),
                        False, sample.get("commerce"))
    graph = world["regional_graph"]
    sites = [dict(status=s["status"], fields=world["society"]["sites"].get(s["id"], {})
                  .get("farming", {}).get("plots", [])) for s in graph["sites"] if s["kind"] == "settlement"]
    yield point(info["day"], sites, graph["roads"], True, current.get("commerce"))


def development(db, run, site, end_day):
    """Read local observations on demand without duplicating the frame archive."""
    rows = db.execute("SELECT day,detail FROM frames WHERE run=? AND day<=? ORDER BY day DESC LIMIT 2000",
                      (run, end_day))
    history = []
    for day, blob in rows:
        points = json.loads(zlib.decompress(blob))["sites"]
        point = next((s for s in points if s["id"] == site), None)
        if point:
            history.append([day, point["population"], point["food"], point["fields"],
                            point["status"], point.get("structures"), point.get("condition")])
    return history[::-1]
