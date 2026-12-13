"""Project settlement food accounts and retained commercial activity from a save."""


def _deficit(actions, start, day):
    # Demand is measured at mealtime. Residents can arrive or depart later that day.
    meals = [a for a in actions if isinstance(a, dict)
             and a.get("action") == "settlement_food_day"
             and start <= a["day"] <= day]
    if meals:
        return sum(max(0, a["population"] - a["food_consumed"]) for a in meals)
    return None


def _routes(groups):
    routes = {}
    for group in groups.values():
        trip = group.get("commerce")
        if not trip:
            continue
        origin, destination = trip["home"], trip["target"]
        key = origin, destination
        if key not in routes:
            routes[key] = dict(origin=origin, destination=destination, trips=0, active=0,
                               loaded=0, delivered=0, lost=0, earned=0)
        row = routes[key]
        row["trips"] += 1
        row["active"] += trip["phase"] in ("outbound", "returning")
        row["lost"] += trip.get("spoilage", {}).get("lost", 0)
        for field in ("loaded", "delivered", "earned"):
            row[field] += trip[field]
    return sorted(routes.values(), key=lambda r: (-r["delivered"], r["origin"], r["destination"]))


def project(world):
    graph, state = world["regional_graph"], world["society"]
    day = graph["simulation_day"]
    period = (day - 1) // 30
    start = max(0, period * 30 + 1)
    # On closing day the engine moves daily receipts to a balance event and
    # clears the window. The settlement ledger still holds the same totals.
    closed = {}
    if day and day % 30 == 0:
        for event in world["setting_history"]["events"]:
            if (event["domain"] == "settlement" and event["kind"] == "food_balance"
                    and event["data"].get("period") == period):
                closed[event["subject"]] = event["data"].get("action_receipts", [])
    sites = []
    herds = state.get("husbandry", {}).get("sites", {})
    for site in graph["sites"]:
        if site["kind"] != "settlement":
            continue
        key = site["id"]
        stocks, pop = site.get("food_reserve", 0), site["population"]
        plots = state["sites"].get(key, {}).get("farming", {}).get("plots", [])
        herd = herds.get(key, {})
        actions = site.get("food_action_window") or closed.get(key, [])
        current = day > 0 and site.get("ledger_period") == period
        row = dict(id=key, name=site["name"], population=pop, stocks=stocks,
                   cover=stocks // pop if pop else None,
                   missed=_deficit(actions, start, day),
                   crops=sum(p["harvested_food"] for p in plots),
                   produced=herd.get("produced", 0), collected=herd.get("collected", 0))
        for field in ("opening_reserve", "harvested", "consumed", "spoiled", "received", "transferred"):
            row[field] = site.get("ledger_" + field, 0) if current else None
        sites.append(row)
    sites.sort(key=lambda s: (not s["population"], s["cover"] or 0, s["name"], s["id"]))
    orders = [{k: order[k] for k in ("site", "issued_day", "quantity", "remaining",
                                      "delivered", "bid", "escrow", "status")}
              for order in state.get("commerce", {}).get("orders", {}).values()]
    orders.sort(key=lambda o: (o["status"] != "open", -o["issued_day"], o["site"]))
    return dict(day=day, start=start, sites=sites, orders=orders,
                routes=_routes(state.get("groups", {})))
