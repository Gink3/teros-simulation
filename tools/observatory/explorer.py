"""Static atlas and current settlement records for the Observatory explorer."""

FIELDS = ("temperature_c", "moisture", "runoff", "discharge", "latitude", "drain_to")


def subset(source, *keys):
    return {k: source[k] for k in keys if k in source and source[k] is not None}


def extract(world):
    plan = world["regional_plan"]
    # Column arrays share the row-major order of terrain.cells. Older atlases
    # lack temperatures and latitudes. Leave those controls unavailable.
    fields = {}
    for key in FIELDS:
        values = [cell.get(key) for cell in plan["cells"]]
        if any(v is not None for v in values):
            fields[key] = values

    state = world["society"]
    resources = [subset(site, "id", "name", "resource", "chunk", "remaining", "capacity",
                        "renewable", "renewal_rate", "controller")
                 for site in world["regional_graph"]["sites"] if site["kind"] == "resource"]
    sites = {}
    groups = state.get("groups", {})
    wallets = state.get("commerce", {}).get("wallets", {})
    garments = {}
    for receipt in state.get("commerce", {}).get("textile_receipts", {}).values():
        item = receipt["state"]
        garments.setdefault(receipt["site"], []).append({
            **subset(receipt, "person", "day", "reward", "item", "fiber"),
            **subset(item["appearance"], "primary", "trim"),
            **subset(item, "quality"),
        })
    for source in world["regional_graph"]["sites"]:
        if source["kind"] != "settlement":
            continue
        key = source["id"]
        local = state["sites"].get(key, {})
        works = state.get("works", {}).get("sites", {}).get(key, {}).get("buildings", {})
        herd = state.get("husbandry", {}).get("sites", {}).get(key, {})
        assets = local.get("household_assets", {})
        households = {}
        for owner, goods in assets.items():
            households[owner] = subset(goods, "timber", "axe", "tool_uses")
        sites[key] = dict(
            garments=garments.get(key, []),
            industry=world.get("industry", {}).get(key),
            **subset(source, "settlement_type", "condition", "housing_capacity",
                     "founding_day", "controller", "owner_household", "forage_capacity"),
            **subset(local, "standing_timber", "timber"),
            ecology=subset(source.get("food_ecology", {}), "area_km2", "water", "coast",
                           "fisheries", "renewal_rate"),
            structures=[subset(s, "kind", "capacity", "built_day", "condition", "labor",
                               "timber", "builder_household") for s in source.get("structures", [])],
            works={kind: subset(item, "status", "builder", "labor", "material", "started",
                                "repairs", "condition") for kind, item in works.items()},
            plots=[subset(p, "owner", "phase", "fertility", "initial_fertility", "biomass", "harvest_count", "harvested_food",
                          "harvested_seeds", "labor") for p in local.get("farming", {}).get("plots", [])],
            herd={**subset(herd, "species", "population", "keeper", "capture_day", "births",
                           "deaths", "generation", "hunger", "grazed"),
                  **subset(herd.get("management", {}), "health", "fodder", "illnesses")},
            households=households,
        )
    for pid, person in state["people"].items():
        site = sites.get(person.get("location"))
        if not site or not person["alive"]:
            continue
        races = site.setdefault("resident_races", {})
        race = person.get("race_id", "human")
        races[race] = races.get(race, 0) + 1
        household = site["households"].setdefault(person.get("household_id") or "", {})
        traits = dict(person.get("skills", {}))
        if practice := person.get("practice"):
            traits.update(subset(practice, "lessons", "reserve", "throughput", "casts"))
            if practice["known_spells"]:
                traits["spells"] = ", ".join(practice["known_spells"])
                site["trained"] = site.get("trained", 0) + 1
        if "merchant_purse" in person:
            traits["merchant_coins"] = person["merchant_purse"].get("coins")
        background = person.get("politics", {}).get("cultural_background", {})
        traits.update(subset(background, "origin_profile", "household_profile"))
        household.setdefault("members", []).append([pid, traits])
    for key, site in sites.items():
        for owner, info in site["households"].items():
            info["name"] = groups.get(owner, {}).get("name") or owner or "Unaffiliated"
            wallet = wallets.get(owner, {})
            if wallet.get("location") == key:
                info.update(subset(wallet, "coins"))
    result = dict(fields=fields, sites=sites, resources=resources)
    if "infestations" in world:
        result["infestations"] = subset(world["infestations"], "packs", "extinct", "drops", "pack_limit")
    return result
