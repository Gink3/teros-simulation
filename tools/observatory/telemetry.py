"""Small checkpoint-safe windows of daily observations for managed simulations."""
from collections import deque
import json
import subprocess
import time


def supported(exe):
    """Old engines keep their ordinary progress protocol."""
    try:
        output = subprocess.check_output([str(exe), "capabilities"], timeout=5,
                                         stdin=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        return json.loads(output).get("protocols", {}).get("telemetry") == 1
    except (OSError, subprocess.SubprocessError, ValueError, AttributeError):
        return False


class Monitor:
    def __init__(self, saved):
        self.series = deque(saved.get("series", []), maxlen=60)
        self.events = deque(saved.get("events", []), maxlen=8)
        self.alerts = deque(saved.get("alerts", []), maxlen=5)
        self.last_time = None

    def snapshot(self):
        # Rows are immutable after publication. A new container keeps unsaved
        # work out of the persisted checkpoint when an interval is interrupted.
        return dict(series=list(self.series), events=list(self.events), alerts=list(self.alerts))

    def record(self, sample, rss):
        day, pop = sample["day"], sample["population"]
        now = time.monotonic()
        elapsed = now - self.last_time if self.last_time is not None else 0
        self.last_time = now
        if self.series and day <= self.series[-1][0]:
            return  # Opening census repeats the preceding interval's last day.
        if self.series:
            previous = self.series[-1][1]
            if previous > 0 and pop == 0:
                self.alerts.appendleft([day, "Population reached zero"])
            elif previous and abs(pop - previous) * 4 >= previous:
                self.alerts.appendleft([day, f"Population changed from {previous} to {pop} in one day"])
            if len(self.series) >= 30:
                before = self.series[-30][1]
                if before and pop and abs(pop - before) * 4 >= before and day % 30 == 0:
                    self.alerts.appendleft([day, f"Population changed from {before} to {pop} in 30 days"])
        # Frontier losses have their own population receipt, separate from
        # settlement and group famine notices counted by the engine.
        losses = sample["famine"] + sum(e["kind"] == "frontier_starvation" for e in sample["events"])
        if losses:
            self.alerts.appendleft([day, f"Famine or starvation reports · {losses}"])
        for event in reversed(sample["events"]):
            self.events.appendleft([day, event["kind"], event["subject"]])
        speed = round(1 / elapsed, 3) if elapsed else None
        self.series.append([day, pop, sample["food"], sample["settlements"], speed, rss])
