"""Read-only view of one explicitly selected expedition. No save or world reads."""
import hashlib
import json
import re
import threading


def document(path, limit, checksum=None):
    if path.is_symlink() or not path.is_file():
        raise ValueError("Expected regular file")
    with path.open("rb") as source:
        raw = source.read(limit + 1)
    if len(raw) > limit or checksum and hashlib.sha256(raw).hexdigest() != checksum:
        raise ValueError("Invalid campaign observation")
    value = json.loads(raw)
    if not isinstance(value, dict):
        raise ValueError("Invalid campaign observation")
    return value


def fields(row, names):
    return {key: row[key] for key in names.split() if isinstance(row.get(key), (str, float, int))}


def report(root, record):
    folder = root / record["generation"]
    digest = record.get("files", {}).get("report.json")
    if not digest:
        return None  # Legacy or imported campaign
    if folder.is_symlink():
        raise ValueError("Unexpected symlink")
    data = document(folder / "report.json", 4 << 20, digest)
    if data["day"] != record["day"]:
        raise ValueError("Report day mismatch")
    result = fields(data, "day population food settlements")
    result["sites"] = [fields(row, "name status population food housing timber") for row in data["sites"][:64]]
    result["events"] = [fields(row, "day kind subject actor") for row in data["events"][:48]]
    result["decisions"] = []
    for row in data["decisions"][:256]:
        item = fields(row, "day actor actor_id group action chosen accepted reason")
        weights = row.get("options")
        if isinstance(weights, dict):
            item["options"] = {k: v for k, v in weights.items() if isinstance(v, (int, float))}
        result["decisions"].append(item)
    return result


def observation(path, generation):
    if not path.exists():
        return None
    sample = document(path, 8 << 20)
    if sample.get("generation") != generation:
        return None
    result = fields(sample, "clock observed_at latency_ms kind worker_rss_kib worker_cpu_seconds")
    zones = sample["zones"]
    result["center"] = [int(x) for x in zones["center"][:2]]
    for zone in ("active", "nearby"):
        people = zones.get(zone, [])
        result[zone] = [fields(person, "name id place activity") for person in people[:128]]
        result[zone + "_count"] = len(people)
    return result


class Campaign:
    """Reuse immutable projections. A subday pulse only transfers a new observation."""

    def __init__(self, root):
        self.root = root
        self.lock = threading.Lock()
        self.generation = self.summary = None

    def read(self, known):
        with self.lock:
            pointer = self.root / "current.json"
            if not pointer.exists():
                return {"enabled": True}
            record = document(pointer, 256 << 10)["current"]
            generation = record["generation"]
            if not re.fullmatch("[a-f0-9]{32}", generation):
                raise ValueError("Invalid generation")
            if generation != self.generation:
                self.summary = report(self.root, record)
                self.generation = generation
            result = fields(record, "sequence day clock seconds bytes")
            # Use an opaque cache tag so clients never need a private directory name.
            tag = hashlib.sha256(generation.encode()).hexdigest()[:24]
            result.update(enabled=True, tag=tag, sample=observation(self.root / "activity.json", generation))
            if known != tag:
                result["report"] = self.summary
            return result
