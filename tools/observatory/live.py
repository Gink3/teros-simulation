"""Read-only view of one explicitly selected expedition. No save or world reads."""
import hashlib
import json
import re
import threading
import time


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


def trend(root, manifest, summary):
    """Follow only retained ancestors. Rollback can leave newer saves in history."""
    record = manifest["current"]
    retained = [manifest.get("previous"), *manifest.get("history", [])[:6]]
    rows = []
    for _ in range(8):
        if not summary:
            break
        rows.append({**fields(record, "sequence clock"), **fields(summary, "day population food settlements")})
        source = record.get("source")
        if not isinstance(source, str) or not re.fullmatch("[a-f0-9]{32}", source):
            break
        prior = next((r for r in retained if isinstance(r, dict) and r.get("generation") == source), None)
        if prior is None or prior.get("sequence") != record["sequence"] - 1:
            break
        record = prior
        try:
            summary = report(root, record)
        except (OSError, ValueError, AttributeError, TypeError, KeyError, RecursionError):
            break  # An expired or unavailable ancestor cannot invalidate today's report.
    return rows


def sector(pair):
    if not isinstance(pair, list) or len(pair) != 2 or not all(type(n) is int for n in pair):
        raise ValueError("Invalid sector")
    return pair


def observation(path, generation):
    if not path.exists():
        return None
    sample = document(path, 8 << 20)
    if sample.get("generation") != generation:
        return None
    result = fields(sample, "clock observed_at latency_ms kind worker_rss_kib worker_cpu_seconds")
    zones = sample["zones"]
    result["center"] = sector(zones["center"])
    for key in ("clock", "observed_at", "latency_ms", "worker_rss_kib", "worker_cpu_seconds"):
        if key in result or key in ("clock", "observed_at", "latency_ms"):
            if type(result[key]) not in (int, float) or not 0 <= result[key] < 2**53:
                raise ValueError("Invalid sample metric")
    travelers = zones.get("travelers", [])
    result["travelers_count"] = len(travelers)
    result["travelers"] = [
        dict(fields(party, "kind destination provisions"), sector=sector(party["chunk"]),
             target=sector(party["target"]), size=len(party["people"])) for party in travelers[:64]
    ]
    result["wildlife"] = [
        dict(fields(group, "species pack population"), sector=sector(group["chunk"]))
        for group in zones.get("wildlife", [])[:72]
    ]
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

        self.sample_key = self.sample = self.sample_tag = None
        self.sample_error = False

    def activity(self, result, known_sample):
        path = self.root / "activity.json"
        try:
            stat = path.lstat()
        except FileNotFoundError:
            result["sample"] = None
            return
        key = self.generation, stat.st_ino, stat.st_mtime_ns, stat.st_ctime_ns, stat.st_size
        if key != self.sample_key:
            self.sample_key = key
            self.sample_tag = hashlib.sha256(repr(key).encode()).hexdigest()[:24]
            try:
                self.sample = observation(path, self.generation)
                self.sample_error = False
            except (OSError, ValueError, KeyError, AttributeError, TypeError, RecursionError):
                self.sample = None
                self.sample_error = True
        if self.sample_error:
            result["sample_error"] = True
        if self.sample:
            result["sample_tag"] = self.sample_tag
            result["age"] = max(0, int(time.time() - self.sample["observed_at"]))
            if self.sample_tag == known_sample:
                return
        result["sample"] = self.sample

    def read(self, known, known_sample=None):
        with self.lock:
            pointer = self.root / "current.json"
            if not pointer.exists():
                return {"enabled": True}
            manifest = document(pointer, 256 << 10)
            record = manifest["current"]
            generation = record["generation"]
            if not re.fullmatch("[a-f0-9]{32}", generation):
                raise ValueError("Invalid generation")
            if generation != self.generation:
                self.summary = report(self.root, record)
                self.history = trend(self.root, manifest, self.summary)
                self.generation = generation
            result = fields(record, "sequence day clock seconds bytes")
            # Use an opaque cache tag so clients never need a private directory name.
            tag = hashlib.sha256(generation.encode()).hexdigest()[:24]
            result.update(enabled=True, tag=tag)
            self.activity(result, known_sample)
            if known != tag:
                result["report"] = self.summary
                result["history"] = self.history
            return result
