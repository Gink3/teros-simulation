"use strict";
const liveCampaign = (() => {
  let busy = false, tag, report, lastSample;
  const human = (name) => name?.replaceAll("_", " ");
  const clock = (seconds) => [Math.floor(seconds / 3600) % 24, Math.floor(seconds / 60) % 60]
    .map((x) => String(x).padStart(2, "0")).join(":");

  function decisions() {
    const term = $("live-search").value.trim().toLowerCase();
    const rows = report.decisions.filter((r) =>
      [r.actor, r.actor_id, r.group, human(r.action), human(r.chosen)]
        .join(" ").toLowerCase().includes(term)
    ).map((r) => ({
      ...r,
      action: human(r.action),
      chosen: human(r.chosen),
      reason: human(r.reason),
      weights: Object.entries(r.options || {}).map(([k, v]) => human(k) + " " + v).join(" · "),
    }));
    table("live-choices", [["day", "Day"], ["actor", "Actor"], ["group", "Group"],
      ["action", "Proposal"], ["chosen", "Choice"], ["weights", "Weights"], ["reason", "Reason"]], rows);
  }

  function daily() {
    $("live-daily").hidden = !report;
    $("live-note").textContent = report
      ? "Last committed day · Up to 256 named decisions, 48 events and 64 settlements"
      : "Daily decisions and resources appear after a live campaign update.";
    if (!report) return;
    $("live-search").oninput = decisions;
    decisions();
    table("live-events", [["day", "Day"], ["kind", "Event"], ["actor", "Actor"], ["subject", "Subject"]],
      report.events.map((e) => ({ ...e, kind: human(e.kind) })));
    table("live-sites", [["name", "Town"], ["status", "Status"], ["population", "Residents"],
      ["housing", "Housing"], ["food", "Food"], ["timber", "Timber"]], report.sites);
  }

  function render(data) {
    const sample = data.sample;
    $("live-content").hidden = !data.tag;
    if (!data.tag) {
      tag = report = lastSample = undefined;
      $("live-state").textContent = data.enabled
        ? "Waiting for the first campaign save."
        : "Start Observatory with --campaign and the branch directory to follow an expedition.";
      return;
    }
    $("live-state").textContent = sample
      ? "Last " + sample.kind + " · " + new Date(sample.observed_at * 1000).toLocaleString()
      : "Waiting for a new activity sample.";
    if (tag === data.tag && sample?.observed_at === lastSample) return;
    if (tag !== data.tag) {
      report = data.report;
      daily();
    }
    tag = data.tag;
    lastSample = sample?.observed_at;
    const metrics = [
      ["World day", data.day + " · " + clock(sample?.clock ?? data.clock)],
      ["Living people", report?.population],
      ["Settlements", report?.settlements],
      ["Food reserves", report?.food],
    ];
    $("live-metrics").replaceChildren(...metrics.map(([name, value]) => {
      const card = document.createElement("div");
      card.className = "stat";
      const label = document.createElement("label");
      label.textContent = name;
      const reading = document.createElement("strong");
      reading.textContent = fmt(value ?? "—");
      card.append(label, reading);
      return card;
    }));
    const readings = ["Save " + data.sequence, (data.bytes / 1048576).toFixed(1) + " MiB on disk",
      data.seconds + " s to publish"];
    if (sample) {
      readings.push(sample.latency_ms + " ms request");
      if (sample.worker_rss_kib != null) readings.push((sample.worker_rss_kib / 1024).toFixed(1) + " MiB worker RSS");
      if (sample.worker_cpu_seconds != null) readings.push(sample.worker_cpu_seconds.toFixed(2) + " CPU s since worker start");
    }
    $("live-worker").textContent = readings.join("  ·  ");
    $("live-location").textContent = sample
      ? "Sector " + sample.center.join(", ") + " · " + sample.active_count + " here · " + sample.nearby_count + " nearby"
      : "";
    const people = ["active", "nearby"].flatMap((zone) =>
      (sample?.[zone] || []).map((p) => ({ ...p, zone, activity: human(p.activity) })));
    table("live-people", [["name", "Resident"], ["zone", "Zone"], ["place", "Town"], ["activity", "Activity"]],
      people, (person) => {
        if (!report) return;
        $("live-search").value = person.name;
        decisions();
        $("live-search").focus();
      });
  }

  async function poll() {
    if (busy || document.hidden || $("live").hidden) return;
    busy = true;
    try {
      const response = await fetch("/api/live", { headers: tag ? { "X-Report-Tag": tag } : {} });
      if (!response.ok) throw Error(response.status);
      render(await response.json());
      status(true);
    } catch {
      $("live-state").textContent = "Campaign unavailable · retrying";
      $("live-content").hidden = true;
      status(false);
    } finally {
      busy = false;
    }
  }
  setInterval(poll, 5000);
  document.addEventListener("visibilitychange", poll);
  return { poll };
})();
