"""Build a versioned response against the exact region submitted by the player.

A row [path, value] sets a leaf (including JSON null). A row [path] removes
a dictionary entry. Changed array lengths replace the entire array, so indices
never shift under a patch. Paths carry literal keys including '/' characters.
"""
import json

MAX_OPS = 8192
MAX_DEPTH = 20
MAX_EVENTS = 6
MAX_REPLY = 32 * 1024**2


def _same(a, b):
    # A JSON boolean must not collapse into numeric 0 or 1 in nested records.
    if isinstance(a, dict):
        return (isinstance(b, dict) and len(a) == len(b)
                and all(k in b and _same(v, b[k]) for k, v in a.items()))
    if isinstance(a, list):
        return (isinstance(b, list) and len(a) == len(b)
                and all(_same(x, y) for x, y in zip(a, b)))
    return a == b and isinstance(a, bool) == isinstance(b, bool)


def _changes(old, new, path=()):
    if isinstance(old, dict) and isinstance(new, dict) and len(path) < MAX_DEPTH:
        for key in sorted(old.keys() - new.keys()):
            yield [path + (key,)]
        for key, value in new.items():
            child = path + (key,)
            if key not in old:
                yield [child, value]
            elif not _same(old[key], value):
                yield from _changes(old[key], value, child)
    elif (isinstance(old, list) and isinstance(new, list)
          and len(old) == len(new) and len(path) < MAX_DEPTH):
        # Dense changes (such as a newly routed road) are cheaper as one array.
        indices = []
        for i, value in enumerate(new):
            if not _same(value, old[i]):
                indices.append(i)
                if len(indices) > max(4, len(new) // 3):
                    yield [path, new]
                    return
        for i in indices:
            yield from _changes(old[i], new[i], path + (i,))
    else:
        yield [path, new]


def _news(base, page):
    """Player-facing observations, with the loaded town first."""
    before, after = base.get("atlas", {}), page.get("atlas", {})
    old = before.get("towns", {})
    current = after.get("towns", {})
    names = {pair[0]: pair[1] for pair in after.get("sites", {}).values()}
    home = page.get("start")
    notices = base.get("campaign", {}).get("requests", {})
    for key, row in page.get("campaign", {}).get("requests", {}).items():
        state = row["state"]
        if notices.get(key, {}).get("state") == state:
            continue
        town = row["town"]
        if state == "offered" and row["site"] == home:
            yield f"{row['giver']} posted a request on the Frontier board. {row['title']}."
        elif state == "ready":
            yield f"Collect your bounty in {town} by day {row['due']}."
        elif state == "resolved":
            yield f"{town} no longer needs your help with this request. {row['title']}."
        elif state == "expired":
            yield f"The request from {town} has expired. {row['title']}."
    for key in sorted(current, key=lambda k: (k != home, k)):
        town, prior = current[key], old.get(key)
        title = names.get(key, key)
        if prior is None:
            yield f"A new settlement has been founded at {title}."
        elif prior.get("status") != town.get("status"):
            yield f"{title} is now {town['status']}."
        elif prior.get("overlord") != town.get("overlord"):
            if town.get("overlord"):
                yield f"{title} is occupied by {town['overlord']}."
            else:
                yield f"{title} has regained independence."
        elif prior.get("buildings") != town.get("buildings"):
            yield f"{title} now has {town['buildings']} buildings."
        elif prior.get("population") != town.get("population"):
            yield f"{title} now has {town['population']} residents."
    for key, camp in after.get("camps", {}).items():
        if key not in before.get("camps", {}):
            yield f"{camp['name']} made camp at {key}."
    for key, site in after.get("landmarks", {}).items():
        prior = before.get("landmarks", {}).get(key, {})
        if prior and bool(prior.get("host", {}).get("members")) != bool(site.get("host", {}).get("members")):
            state = "occupied" if site.get("host", {}).get("members") else "vacant"
            yield f"{site['name']} is now {state}."


def encode(base: dict, page: dict, sequence: int, *, full=False) -> dict:
    """Use a full frame on request or when a patch would cost more to apply."""
    source, target = base["campaign"], page["campaign"]
    if (type(sequence) is not int or not 0 <= sequence < 2**53
            or target["parent"] != source["revision"]
            or target["revision"] == source["revision"]
            or source["world"] != target["world"] or source["content"] != target["content"]
            or source.get("ow", {}).get("branch") != target.get("ow", {}).get("branch")):
        raise ValueError("Unrelated campaign delta")
    events = []
    for event in _news(base, page):
        events.append(event[:240])
        if len(events) == MAX_EVENTS:
            break
    result = dict(schema="teros_delta_v1", sequence=sequence, parent=source["revision"],
                  revision=target["revision"], world=source["world"], content=source["content"],
                  branch=source.get("ow", {}).get("branch"), ack=source["ack"],
                  batch=source.get("batch"), events=events)
    if not full:
        ops = []
        for op in _changes(base, page):
            ops.append(op)
            if len(ops) > MAX_OPS:
                break
        else:
            # Never serialize the unchanged tactical archive just to estimate
            # its size. In normal play even one suspended floor dwarfs a tick.
            reused_archive = source.get("ow") and _same(source["ow"], target.get("ow"))
            if reused_archive or len(json.dumps(ops)) < len(json.dumps(page)):
                result["ops"] = ops
                return result
        # Dense shifts can exceed the operation budget. Replace changed
        # sections while retaining the exact expedition archive on the client.
        if source.get("ow") and _same(source["ow"], target.get("ow")):
            bulk = []
            for prefix, old, new, skip in (((), base, page, "campaign"),
                                           (("campaign",), source, target, "ow")):
                for key in sorted(old.keys() - new.keys()):
                    bulk.append([prefix + (key,)])
                for key, value in new.items():
                    if key != skip and (key not in old or not _same(old[key], value)):
                        bulk.append([prefix + (key,), value])
            if len(bulk) <= MAX_OPS:
                result["ops"] = bulk
                return result
    result["page"] = page
    return result


def wire(frame, remainder):
    """Preflight the exact bytes before publishing an HTTP generation."""
    body = json.dumps(dict(frame, remainder=remainder), separators=(",", ":")).encode()
    if len(body) > MAX_REPLY:
        raise OverflowError("Live response exceeds the game client's limit")
    return body
