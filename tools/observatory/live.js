"use strict";
const liveCampaign = (() => {
  let busy = false, tag, report, sample, sampleTag, failures = 0, timer;
  const human = (name) => String(name ?? "").replaceAll("_", " ");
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

  function daily(history) {
    $("live-trend").hidden = history.length < 2;
    if (history.length > 1) {
      table("live-history", [["sequence", "Save"], ["day", "Day"], ["time", "Time"],
        ["population", "Living people"], ["food", "Food"], ["settlements", "Settlements"]],
        history.map((r) => ({ ...r, time: clock(r.clock) })));
    }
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
    const state = $("live-state");
    state.classList.toggle("stale", data.age >= 120 || !!data.sample_error);
    $("live-content").hidden = !data.tag;
    if (!data.tag) {
      tag = report = sample = sampleTag = undefined;
      $("live-state").textContent = data.enabled
        ? "Waiting for the first campaign save."
        : "Start Observatory with --campaign and the branch directory to follow an expedition.";
      return;
    }
    if ("sample" in data) sample = data.sample;
    const age = data.age >= 120 ? " · No update for " + Math.floor(data.age / 60) + " min" : "";
    state.textContent = sample
      ? "Last " + sample.kind + " · " + new Date(sample.observed_at * 1000).toLocaleString() + age
      : data.sample_error ? "Activity unreadable · showing committed data" : "Waiting for a new activity sample.";
    if (tag === data.tag && data.sample_tag === sampleTag) return;
    if (tag !== data.tag) {
      report = data.report;
      daily(data.history || []);
    }
    tag = data.tag;
    sampleTag = data.sample_tag;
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
    const travelers = sample?.travelers || [];
    const wildlife = sample?.wildlife || [];
    $("live-encounters").hidden = !travelers.length && !wildlife.length;
    $("live-counts").textContent = travelers.length + " of " + (sample?.travelers_count || 0)
      + " parties · " + wildlife.length + " wildlife groups";
    const groups = [
      ...travelers.map((p) => ({ ...p, kind: human(p.kind), sector: p.sector.join(", "),
        destination: p.destination || p.target.join(", ") })),
      ...wildlife.map((w) => ({ kind: (w.pack ? "Pack · " : "Herd · ") + human(w.species),
        sector: w.sector.join(", "), size: w.population })),
    ];
    table("live-groups", [["kind", "Group"], ["size", "Members"], ["sector", "Sector"],
      ["destination", "Destination"], ["provisions", "Provisions"]], groups);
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
    clearTimeout(timer);
    let seconds = 5;
    busy = true;
    const controller = new AbortController();
    const deadline = setTimeout(() => controller.abort(), 10000);
    try {
      const headers = {};
      if (tag) headers["X-Report-Tag"] = tag;
      if (sampleTag) headers["X-Sample-Tag"] = sampleTag;
      const response = await fetch("/api/live", { headers, signal: controller.signal });
      if (!response.ok) throw Error(response.status);
      render(await response.json());
      failures = 0;
      status(true);
    } catch {
      seconds = Math.min(60, 5 * 2 ** Math.min(failures++, 4));
      $("live-state").classList.add("stale");
      $("live-state").textContent = "Campaign unavailable · retrying in " + seconds + " s"
        + (tag ? " · Showing last known data" : "");
      status(false);
    } finally {
      clearTimeout(deadline);
      busy = false;
      timer = setTimeout(poll, seconds * 1000);
    }
  }
  document.addEventListener("visibilitychange", poll);
  return { poll };
})();
