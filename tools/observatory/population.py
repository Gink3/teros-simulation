"""Read-only population projection of a validated Teros save."""

import base64
import collections
import gzip
import hashlib
import io
import json

YEAR = 365
MAX_BLOCK = 16 * 1024 * 1024  # Rust codec limit
BANDS = ((0, "0–5"), (6, "6–15"), (16, "16–24"), (25, "25–39"),
         (40, "40–59"), (60, "60+"))


def _events(history):
    """Prefer durable rows over ring duplicates, releasing each block in turn."""
    archive = history.get("chronicle") or {}
    for block in archive.get("blocks", []):
        # Rust validation runs before ingestion. Keep a local expansion bound too.
        payload = base64.b64decode(block["payload"], validate=True)
        with gzip.GzipFile(fileobj=io.BytesIO(payload)) as stream:
            raw = stream.read(MAX_BLOCK + 1)
        if (len(raw) > MAX_BLOCK or len(raw) != block["bytes"]
                or hashlib.sha256(raw).hexdigest() != block["sha256"]):
            raise ValueError("Invalid population history block")
        yield from json.loads(raw)
    yield from archive.get("tail", [])
    index = archive.get("index", {})
    for event in history.get("events", []):
        if str(event["id"]) not in index:
            yield event


def _history(history, names):
    causes = {}
    moves, displaced, arrivals = [], {}, []
    for event in _events(history):
        day = event["at"] // 86400
        domain, kind, key = event["domain"], event["kind"], event["subject"]
        data = event["data"]
        effects = data.get("effects") or {}
        process = data.get("process")
        if domain == "population" and kind == "people_changed":
            if process in ("famine_death", "group_starvation"):
                for person in data["people"]:
                    causes[person, day] = process
            elif process == "displacement_departure":
                displaced[data["action_id"]] = data["people"]
        elif domain == "population" and kind in ("frontier_starvation", "border_casualty"):
            causes[data.get("person_id"), day] = kind
        elif (domain, kind) == ("conflict", "clash_resolved"):
            for person in data.get("casualties", {}):
                causes[person, day] = "clash"
        elif (domain, kind) == ("household", "departed"):
            intent = (data.get("decision") or {}).get("consolidation") or {}
            target = intent.get("site")
            chunk = effects.get("target")
            destination = names.get(target) or (intent.get("information") or {}).get("site_name")
            if not destination and isinstance(chunk, list):
                destination = "Cell " + ", ".join(map(str, chunk))
            members = effects.get("people", [])
            moves.append(dict(id=event["id"], day=day, party=key, type="Household",
                              source=effects.get("source_name") or names.get(effects.get("source")),
                              target=destination, reason=intent.get("reason"),
                              members=members, count=len(members), provisions=effects.get("food")))
        elif (domain, kind) == ("settlement", "migration_cohort"):
            moves.append(dict(id=event["id"], day=day, party=data["group"], type="Displacement",
                              source=names.get(key, key), target=names.get(data.get("destination")),
                              reason="Sustained food stress", count=data["quantity"],
                              action=data.get("action_id")))
        elif domain == "frontier" and kind in ("household_admitted", "settlement_founded", "ruin_refounded"):
            arrivals.append((event["id"], day, key, effects.get("site_id"), kind))
        elif (domain, kind) == ("group", "community_reformed"):
            arrivals.append((event["id"], day, key, data.get("site"), kind))

    # Causal rows can appear out of sequence across blocks. Join each departure
    # only to the first confirmed settlement before that party leaves again.
    next_stop = {}
    for move in moves:
        if "action" in move:
            move["members"] = displaced.get(move.pop("action"), [])
        move["name"] = names.get(move["party"], move["party"])
    moves.sort(key=lambda m: m["id"], reverse=True)
    arrivals.sort()
    for move in moves:
        while arrivals and arrivals[-1][0] > move["id"]:
            _, day, party, site, kind = arrivals.pop()
            next_stop[party] = dict(day=day, name=names.get(site, site), kind=kind)
        move["settled"] = next_stop.pop(move["party"], None)
    return causes, moves


def project(world):
    """Return a JSON-safe projection without raw event, genetic or decision data."""
    graph, state = world["regional_graph"], world["society"]
    day, start = graph["simulation_day"], state.get("started_day", 0)
    names = {row["id"]: row.get("name") or row["id"]
             for key in ("sites", "groups") for row in graph.get(key, [])}
    for records in (state.get("groups", {}), state.get("frontier", {}).get("parties", {})):
        for key, item in records.items():
            if item.get("name"):
                names[key] = item["name"]
    causes, moves = _history(world["setting_history"], names)
    people = state["people"]
    residents = []
    mortality, sexes = collections.Counter(), collections.Counter()
    bands = [dict(label=label, male=0, female=0, unknown=0) for _, label in BANDS]
    living = children = births = 0
    for key, person in people.items():
        alive, born = person["alive"], person["born_day"]
        died = None if alive else person.get("died_day")
        at = day if alive else died
        age = max(0, (at - born) // YEAR) if at is not None else None
        sex = person.get("sex")
        if sex not in ("female", "male"):
            sex = "unknown"
        cause = None
        if alive:
            living += 1
            children += age < 16
            sexes[sex] += 1
            band = max(i for i, (lo, _) in enumerate(BANDS) if age >= lo)
            bands[band][sex] += 1
        else:
            cause = causes.get((key, died), "unrecorded")
            mortality[cause] += 1
        births += born > start
        place, household = person.get("location"), person.get("household_id")
        residents.append(dict(id=key, name=person.get("name") or key, born=born, age=age,
                              alive=alive, died=died, cause=cause, sex=sex,
                              household=names.get(household, household),
                              location=names.get(place, place),
                              parents=[pid for pid in person.get("parent_ids", []) if pid in people],
                              caregivers=[pid for pid in person.get("caregiver_ids", []) if pid in people]))
    residents.sort(key=lambda p: (p["name"].casefold(), p["id"]))
    return dict(world=graph.get("world"), day=day, start=start, living=living, children=children, births=births,
                deaths=len(people) - living, sexes=dict(sexes), ages=bands,
                mortality=dict(mortality), people=residents, moves=moves)
