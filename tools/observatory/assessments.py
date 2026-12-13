"""Measurements at a validated checkpoint. Absent evidence stays unknown."""
from collections import Counter


def percent(n, d):
    return round(n * 100 / d, 2) if d else None


def measure(world, info, sites):
    graph = world["regional_graph"]
    active = {s["id"]: s for s in sites if s["population"]}
    rows = [s for s in graph["sites"] if s["id"] in active]
    count = len(active)
    fields = [s for s in rows if active[s["id"]]["fields"]]
    connected = {r[k] for r in graph["roads"] for k in ("from", "to")
                 if r.get("condition", 0) > 0 and r["from"] in active and r["to"] in active}
    species = Counter()
    for cohort in world.get("regional_wildlife", {}).get("cohorts", []):
        species[cohort["species"]] += cohort["population"]
    settings = world["generation_settings"]
    initial = settings.get("initial_residents")
    living = info["population"]
    grid = graph["chunk_grid"]
    width = settings.get("width_km")
    area = width ** 2 * grid[1] / grid[0] if width and settings.get("scope") == "region" else None

    def coverage(group):
        values = [s.get("food_ecology", {}).get("water") for s in group]
        return percent(sum(values), len(values)) if all(type(x) is bool for x in values) else None

    profiles = {p.get("politics", {}).get("cultural_background", {}).get("origin_profile")
                for p in world.get("society", {}).get("people", {}).values() if p["alive"]}
    over_capacity = [s["population"] > s["support"] for s in active.values()
                     if s.get("support") is not None]
    return dict(
        extinct=int(living == 0),
        growth=percent(living - initial, initial) if initial else None,
        density=round(living / area, 5) if area else None,
        concentration=percent(max((s["population"] for s in rows), default=0),
                              sum(s["population"] for s in rows)),
        survival=percent(count, len(sites)),
        stress=percent(sum(s["status"] == "stressed" for s in rows), count),
        empty=percent(sum(active[s["id"]]["food"] == 0 for s in rows), count),
        water=coverage(rows), farm_water=coverage(fields),
        cultivation=percent(len(fields), count),
        connected=percent(len(connected), count) if count > 1 else None,
        diversity=percent(sum(n > 0 for n in species.values()), len(species)),
        capacity=percent(sum(over_capacity), count) if len(over_capacity) == count else None,
        backgrounds=len(profiles - {None, ""}) or None,
        types=len({s["settlement_type"] for s in rows if s.get("settlement_type")}) or None,
    )
