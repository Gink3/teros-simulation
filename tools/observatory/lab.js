"use strict";
const lab = (() => {
  function stats(values) {
    const sorted = [...values].sort((a, b) => a - b),
      n = sorted.length;
    if (!n) return null;
    const mean = sorted.reduce((a, b) => a + b, 0) / n;
    const sd =
      n > 1
        ? Math.sqrt(sorted.reduce((s, x) => s + (x - mean) ** 2, 0) / (n - 1))
        : null;
    function q(p) {
      const i = (n - 1) * p,
        j = Math.floor(i);
      return sorted[j] + (sorted[Math.ceil(i)] - sorted[j]) * (i - j);
    }
    // Two-sided Student t at 95%, df=n-1, up to 50 pairs in a 100-run batch.
    const t = [
      null,
      12.706,
      4.303,
      3.182,
      2.776,
      2.571,
      2.447,
      2.365,
      2.306,
      2.262,
      2.228,
      2.201,
      2.179,
      2.16,
      2.145,
      2.131,
      2.12,
      2.11,
      2.101,
      2.093,
      2.086,
      2.08,
      2.074,
      2.069,
      2.064,
      2.06,
      2.056,
      2.052,
      2.048,
      2.045,
      2.042,
      2.04,
      2.037,
      2.035,
      2.032,
      2.03,
      2.028,
      2.026,
      2.024,
      2.023,
      2.021,
      2.02,
      2.018,
      2.017,
      2.015,
      2.013,
      2.012,
      2.011,
      2.01,
    ];
    const radius = (t[n - 1] * sd) / Math.sqrt(n);
    return {
      n,
      mean,
      sd,
      median: q(0.5),
      q1: q(0.25),
      q3: q(0.75),
      ci: n < 2 ? null : [mean - radius, mean + radius],
    };
  }
  function match(batch, base, test, key) {
    const map = (label) =>
      new Map(
        batch.runs
          .filter(
            (r) =>
              r.variant === label &&
              r.state === "complete" &&
              r.result?.day === r.config.days &&
              Number.isFinite(r.result[key]),
          )
          .map((r) => [r.config.seed, r.result]),
      );
    const a = map(base),
      b = map(test),
      pairs = [];
    for (const [seed, one] of a) {
      const two = b.get(seed);
      if (two?.day === one.day) pairs.push([one[key], two[key]]);
    }
    return [
      stats(pairs.map((p) => p[0])),
      stats(pairs.map((p) => p[1])),
      stats(pairs.map((p) => p[1] - p[0])),
    ];
  }
  const signed = (x) => (x > 0 ? "+" : "") + fmt(x);
  const num = (x) =>
    x === null ? "—" : x.toLocaleString("en-US", { maximumFractionDigits: 2 });
  const ids = ["labA", "labB"];
  let session,
    scope,
    choices = [],
    timer;
  function init() {
    $("analysis").insertAdjacentHTML(
      "afterend",
      `
 <section id="paired" class="panel" hidden>
  <h2>Matched seeds</h2>
  <div class="lab-line"><label>Baseline<select id="baseline"></select></label>
  <label>Candidate<select id="candidate"></select></label>
  <label>Flag a mean drop of at least (%)<input id="dropLimit" type="number" value="10" min="0" max="100" step="any"></label></div>
  <p class="muted" id="pairNote"></p>
  <div class="pair-scroll"><table><thead><tr><th>Sample</th><th>Mean</th><th>Median</th><th>Middle 50%</th><th>Sample SD</th><th>95% CI for mean Δ</th></tr></thead><tbody id="pairRows"></tbody></table></div>
  <p id="pairFlag" role="status"></p>
  <div id="declines" class="lab-line"></div>
 </section>
 <details id="lab" class="panel">
  <summary>Comparison lab <small>Overlays and synchronized maps</small></summary>
  <p id="labStatus" role="status"></p>
  <div id="labPick" class="lab-line">
    <label>A · Baseline<select id="labA"></select></label>
    <label>B · Candidate<select id="labB"></select></label>
    <label>History<select id="labMetric"></select></label>
  </div>
  <div id="labOutput" hidden>
    <div id="labKey"></div><canvas id="labPlot" aria-label="History of the two selected runs"></canvas>
    <p id="labRead" class="muted"></p>
    <div id="labSync">
      <div class="lab-line">
        <button id="labPlay">▶ Play</button><input type="range" min="0" id="labSeek" aria-label="Shared map day">
        <strong id="labDate"></strong>
        <select id="labLayer" aria-label="Shared map layer"><option value="population">Settlement population</option><option value="food">Meals stored</option><option value="fields">Fields</option><option value="forage">Local forage</option></select>
        <button id="labOut" aria-label="Zoom both maps out">−</button><button id="labIn" aria-label="Zoom both maps in">+</button>
        <button id="labReset">Fit</button>
      </div>
      <p class="muted" id="labMapNote"></p>
      <div class="lab-maps">
        <figure><figcaption id="labCapA"></figcaption><canvas aria-label="Baseline map"></canvas></figure>
        <figure><figcaption id="labCapB"></figcaption><canvas aria-label="Candidate map"></canvas></figure>
        <figure id="labDelta"><figcaption>Δ · B minus A</figcaption><canvas aria-label="Difference map"></canvas></figure>
      </div>
      <p id="labCell" class="muted"></p>
    </div>
  </div>
 </details>`,
    );
    for (const k of [
      "population",
      "food",
      "settlements",
      "births",
      "deaths",
      "fields",
      "roads",
      "livestock",
      "harvest",
      "buildings",
      "wildlife",
      "ruins",
    ])
      $("labMetric").add(new Option(title(k), k));
    for (const [key, label] of [
      ["orders", "Open trade orders"],
      ["caravans", "Active caravans"],
      ["escrow", "Trade escrow (coins)"],
      ["delivered", "Delivered trade goods"],
      ["gini", "Treasury inequality (Gini, 0–100)"],
      ["moves", "Recorded migrant departures"],
      ["perPerson", "Meals per person"],
      ["birthRate", "Births per 1,000 in 30 days"],
      ["deathRate", "Deaths per 1,000 in 30 days"],
    ])
      $("labMetric").add(new Option(label, key));
    for (const id of ["baseline", "candidate", "dropLimit"])
      $(id).oninput = paired;
    $("lab").ontoggle = () => {
      if ($("lab").open) load();
      else stop();
    };
    for (const id of ids) $(id).onchange = load;
    $("labMetric").onchange = plot;
    $("labPlot").onclick = (e) => {
      const s = session;
      if (!s?.days?.length || !Number.isFinite(s.start)) return;
      const clicked =
        s.start +
        ((e.offsetX - 50) * (s.end - s.start)) /
          Math.max(1, e.currentTarget.clientWidth - 75);
      let i = 0;
      for (let j = 1; j < s.days.length; j++)
        if (Math.abs(clicked - s.days[j]) < Math.abs(clicked - s.days[i]))
          i = j;
      stop();
      $("labSeek").value = i;
      seek();
    };
    for (const [key, label] of Object.entries(geography))
      $("labLayer").add(new Option(label, key));
    $("labLayer").onchange = maps;
    $("labSeek").oninput = () => {
      stop();
      seek();
    };
    $("labPlay").onclick = () => {
      if (timer) return stop();
      if (+$("labSeek").value === session.days.length - 1)
        $("labSeek").value = 0;
      else $("labSeek").stepUp();
      timer = true;
      $("labPlay").textContent = "Ⅱ Pause";
      seek();
    };
    $("labIn").onclick = () => zoomBy(1.5);
    $("labOut").onclick = () => zoomBy(1 / 1.5);
    $("labReset").onclick = () => {
      Object.assign(session, { x: 0.5, y: 0.5, z: 1 });
      maps();
    };
    for (const el of document.querySelectorAll(".lab-maps canvas")) {
      el.onpointerdown = (e) => el.setPointerCapture(e.pointerId);
      el.onpointermove = (e) => {
        if (!session?.frames) return;
        if (el.hasPointerCapture(e.pointerId)) {
          session.x -= e.movementX / (session.z * el.clientWidth);
          session.y -= e.movementY / (session.z * el.clientHeight);
          zoomBy(1);
        }
        inspect(e, el);
      };
      el.onclick = (e) => inspect(e, el);
    }
    document
      .querySelectorAll("[data-tab]")
      .forEach((b) => b.addEventListener("click", stop));
    document.addEventListener("themechange", plot);
    let width;
    new ResizeObserver((entries) => {
      const next = entries[0].contentRect.width;
      if (width === next) return;
      width = next;
      plot();
      maps();
    }).observe($("lab"));
  }
  function select(id, items, defaultValue, reset) {
    const s = $(id),
      value = s.value;
    if (
      reset ||
      items.length !== s.length ||
      items.some(
        ([v, label], i) =>
          s.options[i].value !== v || s.options[i].text !== label,
      )
    ) {
      s.replaceChildren(...items.map(([v, label]) => new Option(label, v)));
      s.value =
        !reset && items.some(([v]) => v === value) ? value : defaultValue;
    }
  }
  function update(batch) {
    const reset = scope !== batch?.name;
    scope = batch?.name;
    const groups = [...new Set(batch?.runs.map((r) => r.variant))].map((v) => [
      v,
      v,
    ]);
    $("paired").hidden = groups.length < 2;
    if (groups.length >= 2) {
      select("baseline", groups, groups[0][0], reset);
      select("candidate", groups, groups[1][0], reset);
      paired();
    }
    choices = batch
      ? batch.runs
          .filter((r) => r.result)
          .map((r) => ({ ...r.result, variant: r.variant }))
      : runs;
    const items = choices.map((r) => [
      r.id,
      (r.variant ? r.variant + " · " : "") + r.id + " · seed " + r.seed,
    ]);
    const other = choices.find(
      (r) => r.variant !== choices[0].variant && r.seed === choices[0].seed,
    );
    select("labA", items, items[0]?.[0], reset);
    select("labB", items, other?.id ?? items[1]?.[0], reset);
    $("labPick").hidden = items.length < 2;
    if ($("lab").open) load();
    else if (reset) session = null;
  }
  function paired() {
    const base = $("baseline").value,
      test = $("candidate").value,
      metric = $("batchMetric");
    const rows = match(batches.current(), base, test, metric.value);
    $("pairRows").replaceChildren();
    $("pairFlag").textContent = "";
    $("declines").replaceChildren();
    $("pairNote").textContent =
      base === test
        ? "Choose different configurations."
        : !rows[0]
          ? "No completed pairs with matching seeds and target days."
          : `${metric.selectedOptions[0].text} · ${rows[0].n} completed pairs at matching target days · Δ is candidate minus baseline.`;
    if (base === test || !rows[0]) return;
    rows.forEach((row, i) => {
      const tr = document.createElement("tr");
      for (const value of [
        [base, test, "Δ"][i],
        num(row.mean),
        num(row.median),
        num(row.q1) + " to " + num(row.q3),
        num(row.sd),
        i === 2 && row.ci ? row.ci.map(num).join(" to ") : "—",
      ]) {
        const td = document.createElement("td");
        td.textContent = value;
        tr.append(td);
      }
      $("pairRows").append(tr);
    });
    const ratio = rows[0].mean ? (100 * rows[2].mean) / rows[0].mean : null;
    const limit = $("dropLimit").valueAsNumber;
    const flag = ratio !== null && ratio < 0 && -ratio >= limit;
    $("pairFlag").classList.toggle("decline", flag);
    // Surface regressions for other outcomes even when the selected metric is stable.
    if (Number.isFinite(limit) && $("dropLimit").validity.valid) {
      for (const [key, label] of batches.metrics) {
        if (key === metric.value) continue;
        const [a, , change] = match(batches.current(), base, test, key);
        if (!a?.mean || change.mean >= 0) continue;
        const drop = (-100 * change.mean) / a.mean;
        if (drop < limit) continue;
        const button = document.createElement("button");
        button.textContent = label + " ↓ " + num(drop) + "%";
        button.onclick = () => {
          metric.value = key;
          batches.draw();
        };
        $("declines").append(button);
      }
    }
    $("pairFlag").textContent =
      !Number.isFinite(limit) || !$("dropLimit").validity.valid
        ? "Choose a threshold from 0 to 100."
        : (ratio === null
            ? "Zero baseline · relative change unavailable"
            : (flag ? "Review decline · " : "") +
              "Mean change " +
              signed(ratio) +
              "%") +
          (rows[2].n < 2
            ? " · Add more pairs to estimate uncertainty."
            : " · Paired t interval assumes independent seeds and approximately normal differences.");
  }
  function stop() {
    if (timer !== true) clearTimeout(timer);
    timer = null;
    $("labPlay").textContent = "▶ Play";
  }
  async function load() {
    const names = ids.map((id) => $(id).value);
    const key = JSON.stringify(
      names.map((name) => [name, choices.find((r) => r.id === name)?.revision]),
    );
    if (session?.key === key) {
      plot();
      maps();
      return;
    }
    const previous = session?.worlds?.every((w, i) => w.info.id === names[i])
      ? session
      : null;
    // Keep a historical comparison pinned during automatic polling.
    if (previous && (timer || previous.day < previous.days.at(-1))) return;
    stop();
    const s = (session = {
      key,
      x: previous?.x ?? 0.5,
      y: previous?.y ?? 0.5,
      z: previous?.z ?? 1,
      epoch: 0,
    });
    $("labOutput").hidden = true;
    if (choices.length < 2 || !names[0] || !names[1] || names[0] === names[1]) {
      $("labStatus").textContent =
        "Choose two different indexed runs to compare.";
      return;
    }
    $("labStatus").textContent = "Loading both histories…";
    try {
      const worlds = await Promise.all(
        names.map((name) => get("/api/runs/" + name)),
      );
      if (s !== session) return;
      const [a, b] = worlds,
        days = new Set(b.frames.map((r) => r[0]));
      s.days = a.frames.map((r) => r[0]).filter((d) => days.has(d));
      // Retain just the map and observations needed for this comparison.
      s.worlds = worlds.map(
        ({
          info,
          terrain,
          series,
          trends = [],
          sites,
          population,
          explorer,
        }) => ({
          fields: explorer?.fields,
          info,
          terrain,
          series,
          trends,
          sites,
          moves: population?.moves
            ?.map((m) => [m.day, m.count])
            .sort((a, b) => a[0] - b[0]),
        }),
      );
      s.compatible =
        a.info.seed === b.info.seed &&
        Number.isFinite(a.info.width) &&
        a.info.width === b.info.width &&
        a.terrain.grid.join() === b.terrain.grid.join();
      $("labOutput").hidden = false;
      $("labSync").hidden = !s.days.length;
      $("labStatus").textContent = s.days.length
        ? ""
        : "No shared map days. Compare the recorded histories below.";
      $("labDelta").hidden = !s.compatible;
      for (const [i, c] of ["A", "B"].entries())
        $("labCap" + c).textContent = c + " · " + names[i];
      const last = s.days.length - 1;
      $("labSeek").max = Math.max(0, last);
      $("labSeek").value = last;
      $("labPlay").disabled = $("labSeek").disabled = last <= 0;
      if (s.days.length) seek();
      else plot();
    } catch (error) {
      if (s === session) {
        session = null;
        $("labStatus").textContent =
          "Could not load histories. Reopen to retry.";
      }
    }
  }
  async function seek() {
    const s = session,
      version = ++s.epoch;
    s.day = s.days[+$("labSeek").value];
    s.frames = null;
    $("labDate").textContent = "Day " + fmt(s.day);
    $("labMapNote").textContent = "Loading maps…";
    $("labCell").textContent = "";
    document.querySelector(".lab-maps").style.visibility = "hidden";
    plot();
    try {
      const frames = await Promise.all(
        s.worlds.map((w) =>
          w.info.day === s.day
            ? w
            : get("/api/runs/" + w.info.id + "/frames/" + s.day),
        ),
      );
      if (s !== session || s.epoch !== version) return;
      s.frames = frames;
      document.querySelector(".lab-maps").style.visibility = "";
      maps();
      if (timer) {
        if (s.day === s.days.at(-1)) stop();
        else
          timer = setTimeout(() => {
            $("labSeek").stepUp();
            seek();
          }, 580);
      }
    } catch (error) {
      if (s !== session || s.epoch !== version) return;
      stop();
      $("labMapNote").textContent =
        "Unable to load maps. Select another shared day.";
    }
  }
  function historyLine(w, metric) {
    const col = { population: 1, food: 2, settlements: 3 }[metric];
    if (col) return w.series.map((r) => [r[0], r[col]]);
    if (metric === "perPerson")
      return w.series.filter((r) => r[1] > 0).map((r) => [r[0], r[2] / r[1]]);
    if (metric === "moves") {
      if (!w.moves) return [];
      let total = 0,
        i = 0;
      return w.series.map(([day]) => {
        while (i < w.moves.length && w.moves[i][0] <= day)
          total += w.moves[i++][1];
        return [day, total];
      });
    }
    if (metric === "birthRate" || metric === "deathRate") {
      // Use exact 30-day windows only. Sparse archives may lack the opening sample.
      const key = metric === "birthRate" ? "births" : "deaths";
      const totals = new Map(w.trends.map((r) => [r.day, r[key]]));
      const population = new Map(w.series);
      return w.trends
        .filter(
          (r) =>
            population.get(r.day - 30) > 0 &&
            Number.isFinite(totals.get(r.day - 30)) &&
            Number.isFinite(r[key]),
        )
        .map((r) => [
          r.day,
          ((r[key] - totals.get(r.day - 30)) * 1000) /
            population.get(r.day - 30),
        ]);
    }
    return w.trends
      .map((r) => [r.day, r[metric]])
      .filter((r) => Number.isFinite(r[1]));
  }
  function plot() {
    const s = session;
    if (!s?.worlds || !$("labPlot").clientWidth) return;
    const metric = $("labMetric").value;
    if (s.metric !== metric) {
      s.lines = s.worlds.map((w) => historyLine(w, metric));
      s.metric = metric;
    }
    const lines = s.lines;
    const [ctx, w, h] = canvas($("labPlot")),
      colors = darkMode() ? ["#6bdab5", "#efad71"] : ["#147259", "#ad4f1a"];
    let lo = Infinity,
      hi = 0,
      max = 1;
    for (const line of lines)
      for (const [d, v] of line) {
        lo = Math.min(lo, d);
        hi = Math.max(hi, d);
        max = Math.max(max, v);
      }
    s.start = lo;
    s.end = hi;
    $("labKey").replaceChildren();
    const values = lines.map((line) => line.find((r) => r[0] === s.day)?.[1]);
    $("labRead").textContent = values.every(Number.isFinite)
      ? "Day " + fmt(s.day) + " · B minus A " + signed(values[1] - values[0])
      : "Only recorded values are plotted. Gaps between samples are joined.";
    const x = (d) =>
        lo === hi ? w / 2 : 50 + ((d - lo) * (w - 75)) / (hi - lo),
      y = (v) => h - 25 - (v * (h - 40)) / max;
    ctx.font = "12px system-ui";
    ctx.fillStyle = getComputedStyle($("lab")).color;
    for (const n of [0, 0.5, 1]) {
      ctx.fillText(
        Intl.NumberFormat("en", { notation: "compact" }).format(max * n),
        0,
        y(max * n) + 4,
      );
      ctx.globalAlpha = 0.17;
      ctx.fillRect(46, y(max * n), w - 60, 1);
      ctx.globalAlpha = 1;
    }
    if (lo !== Infinity) {
      ctx.fillText("Day " + fmt(lo), 46, h - 4);
      ctx.textAlign = "right";
      if (hi > lo) ctx.fillText("Day " + fmt(hi), w - 7, h - 4);
      if (s.day >= lo && s.day <= hi) {
        ctx.globalAlpha = 0.4;
        ctx.fillRect(x(s.day), 10, 1, h - 35);
        ctx.globalAlpha = 1;
      }
    }
    lines.forEach((line, i) => {
      const label = document.createElement("strong");
      label.style.color = colors[i];
      label.textContent =
        (i ? "B ┄ " : "A ━ ") +
        s.worlds[i].info.id +
        " · " +
        (line.length ? num(values[i] ?? null) : "No data");
      $("labKey").append(label);
      ctx.strokeStyle = ctx.fillStyle = colors[i];
      ctx.lineWidth = 2;
      ctx.setLineDash(i ? [6, 4] : []);
      ctx.beginPath();
      for (const [d, v] of line) ctx.lineTo(x(d), y(v));
      ctx.stroke();
      for (const [d, v] of line)
        if (d === s.day || line.length < 20) {
          ctx.beginPath();
          ctx.arc(x(d), y(v), d === s.day ? 4 : 2, 0, 7);
          ctx.fill();
        }
    });
  }
  function zoomBy(factor) {
    const s = session;
    s.z = Math.max(1, Math.min(16, s.z * factor));
    const edge = 0.5 / s.z;
    for (const k of ["x", "y"]) s[k] = Math.min(1 - edge, Math.max(edge, s[k]));
    maps();
  }
  // Multiple settlements can occupy a chunk. Keep missing values explicit.
  function aggregate(sites, key) {
    const cells = new Map();
    for (const site of sites) {
      const id = site.chunk.join();
      if (site[key] == null || cells.get(id) === null) cells.set(id, null);
      else cells.set(id, (cells.get(id) || 0) + site[key]);
    }
    return cells;
  }
  function inspect(e, el) {
    const s = session;
    if (!s?.frames) return;
    const x = s.x + (e.offsetX / el.clientWidth - 0.5) / s.z,
      y = s.y + (e.offsetY / el.clientHeight - 0.5) / s.z;
    if (Object.hasOwn(geography, $("labLayer").value) && s.atlas) {
      const labels = s.atlas.grids.map(({ width, height, values }, i) => {
        const a = Math.min(width - 1, Math.max(0, Math.floor(width * x))),
          b = Math.min(height - 1, Math.max(0, Math.floor(height * y)));
        const v = values?.[a + b * width];
        const text =
          v == null
            ? "—"
            : s.atlas.key === "biome"
              ? i === 2
                ? v
                  ? "Changed"
                  : "Same"
                : title(v)
              : v.toLocaleString("en-US", { maximumFractionDigits: 6 });
        return ["A", "B", "Δ"][i] + " (" + a + "," + b + ") " + text;
      });
      $("labCell").textContent = labels.join("   ·   ");
      return;
    }
    const labels = s.worlds.map((w, i) => {
      const [cols, rows] = w.terrain.grid;
      const id = [Math.floor(cols * x), Math.floor(rows * y)].join();
      const names = s.frames[i].sites
        .filter((r) => r.chunk.join() === id)
        .map((r) => r.name);
      const value = s.cells[i].has(id) ? s.cells[i].get(id) : 0;
      return (
        (i ? "B" : "A") + " (" + id + ") " + names.join(", ") + " " + num(value)
      );
    });
    $("labCell").textContent = labels.join("   ·   ");
  }
  const geography = {
    biome: "Biome and lakes",
    elevation: "Elevation",
    temperature_c: "Mean temperature (°C)",
    moisture: "Moisture",
    runoff: "Runoff",
    discharge: "Discharge",
  };
  function atlasLayer(s, key) {
    const grids = s.worlds.map(({ terrain: t, fields }) => {
      const [width, height] = t.dimensions.map((n) => n / t.size);
      const values =
        key === "biome"
          ? t.cells.map(([id, , lake]) => (lake ? "lake" : id))
          : key === "elevation"
            ? t.cells.map((cell) => cell[1])
            : fields?.[key];
      return { width, height, values };
    });
    const [a, b] = grids,
      compatible = s.compatible && a.width === b.width && a.height === b.height;
    let low = Infinity,
      high = -Infinity,
      delta = 0,
      count = 0,
      changed = 0;
    if (key !== "biome")
      for (const grid of grids) {
        for (const value of grid.values || [])
          if (Number.isFinite(value)) {
            low = Math.min(low, value);
            high = Math.max(high, value);
          }
      }
    if (compatible) {
      const values = new Array(a.width * a.height);
      for (let i = 0; i < values.length; i++) {
        const x = a.values?.[i],
          y = b.values?.[i];
        if (x == null || y == null) continue;
        count++;
        const v = key === "biome" ? Number(x !== y) : y - x;
        if (v !== 0) changed++;
        delta = Math.max(delta, Math.abs(v));
        values[i] = v;
      }
      grids.push({ width: a.width, height: a.height, values });
    }
    const images = grids.map(({ width, height, values }, i) => {
      if (key === "biome" && i < 2) return raster(s.worlds[i].terrain);
      const image = document.createElement("canvas");
      image.width = width;
      image.height = height;
      const ctx = image.getContext("2d"),
        raw = ctx.createImageData(width, height);
      const neutral = [238, 238, 230],
        cold = i === 2 ? [192, 79, 20] : [238, 213, 151],
        hot = i === 2 ? [25, 104, 163] : [13, 89, 92];
      for (let j = 0; j < width * height; j++) {
        const value = values?.[j];
        const intensity =
          i === 2
            ? Math.abs(value) / (delta || 1)
            : (value - low) / (high - low || 1);
        const start = i === 2 ? neutral : cold;
        const end = value < 0 && i === 2 ? cold : hot;
        for (let k = 0; k < 3; k++)
          raw.data[j * 4 + k] =
            value == null ? 120 : start[k] + intensity * (end[k] - start[k]);
        raw.data[j * 4 + 3] = 255;
      }
      ctx.putImageData(raw, 0, 0);
      return image;
    });
    const legend =
      key === "biome"
        ? "Blue marks changed terrain."
        : Number.isFinite(low)
          ? "Gold to teal · " +
            num(low) +
            " to " +
            num(high) +
            ". Blue marks increases and orange decreases."
          : "No measurements.";
    const change = compatible
      ? fmt(changed) + " of " + fmt(count) + " comparable cells changed."
      : "Seeds, extent or resolution differ. Only relative positions are shared.";
    return {
      key,
      grids,
      images,
      note:
        "Static atlas · " + legend + " " + change + " Gray marks missing data.",
    };
  }
  function physicalMaps(s, key) {
    if (s.atlas?.key !== key) s.atlas = atlasLayer(s, key);
    const { images, note } = s.atlas;
    $("labDelta").hidden = images.length < 3;
    $("labMapNote").textContent = note;
    $("labCell").textContent = "Point to a cell to compare recorded samples.";
    const canvases = document.querySelectorAll(".lab-maps canvas");
    images.forEach((image, i) => {
      const el = canvases[i];
      el.style.aspectRatio = image.width + " / " + image.height;
      const [c, w, h] = canvas(el),
        W = w * s.z,
        H = h * s.z;
      c.imageSmoothingEnabled = false;
      c.drawImage(image, w / 2 - W * s.x, h / 2 - H * s.y, W, H);
    });
  }
  function raster(t) {
    const el = document.createElement("canvas");
    el.width = t.dimensions[0] / t.size;
    el.height = t.dimensions[1] / t.size;
    const c = el.getContext("2d");
    const palette = {
      grassland: "#c2c487",
      hills: "#a7a872",
      desert: "#e6c281",
      woodland: "#719764",
      dense_woods: "#467557",
      wetland: "#77a490",
      mountains: "#afa18c",
      tundra: "#cad0b7",
      rainforest: "#356749",
      savanna: "#d4ba72",
    };
    t.cells.forEach(([biome, h, lake], i) => {
      c.fillStyle = lake ? "#6eaabe" : palette[biome] || "#b2bd83";
      c.fillRect(i % el.width, Math.floor(i / el.width), 1, 1);
    });
    return el;
  }
  function maps() {
    const s = session;
    if (!s?.frames || !$("lab").open || !$("lab").clientWidth) return;
    const key = $("labLayer").value;
    if (Object.hasOwn(geography, key)) return physicalMaps(s, key);
    $("labDelta").hidden = !s.compatible;
    s.cells = s.frames.map((f) => aggregate(f.sites, key));
    if (s.compatible) {
      const [a, b] = s.cells,
        delta = new Map();
      for (const id of new Set([...a.keys(), ...b.keys()])) {
        delta.set(
          id,
          a.get(id) === null || b.get(id) === null
            ? null
            : (b.get(id) || 0) - (a.get(id) || 0),
        );
      }
      s.cells.push(delta);
    }
    let max = 1;
    for (const cells of s.cells)
      for (const n of cells.values()) max = Math.max(max, Math.abs(n));
    s.terrain ??= s.worlds.map((w) => raster(w.terrain));
    $("labMapNote").textContent =
      (s.compatible
        ? "Δ compares the same chunk coordinates. Blue is higher in B, orange lower."
        : "Seeds, extents or grids differ. Maps share relative positions only.") +
      " Drag either map to pan. Gray marks missing values.";
    $("labCell").textContent = "Point to a position for both chunk totals.";
    const canvases = document.querySelectorAll(".lab-maps canvas");
    s.cells.forEach((cells, i) => {
      const el = canvases[i],
        t = s.worlds[i % 2].terrain,
        [cols, rows] = t.grid;
      el.style.aspectRatio = cols + " / " + rows;
      const [c, w, h] = canvas(el),
        W = w * s.z,
        H = h * s.z;
      c.translate(w / 2 - W * s.x, h / 2 - H * s.y);
      const x = (n) => ((n + 0.5) * W) / cols,
        y = (n) => ((n + 0.5) * H) / rows;
      if (i < 2) {
        c.drawImage(s.terrain[i], 0, 0, W, H);
        c.strokeStyle = "#6e492f";
        c.lineWidth = 1.5;
        for (const path of s.frames[i].roads ?? t.roads) {
          c.beginPath();
          for (const [a, b] of path) c.lineTo(x(a), y(b));
          c.stroke();
        }
      } else {
        c.fillStyle = "#e0e5df";
        c.fillRect(0, 0, W, H);
        c.globalAlpha = 0.18;
        c.drawImage(s.terrain[0], 0, 0, W, H);
        c.globalAlpha = 1;
      }
      for (const [id, n] of cells) {
        const [a, b] = id.split(",").map(Number);
        if (i === 2 && n === 0) continue;
        c.fillStyle =
          n === null
            ? "#666"
            : i === 2
              ? n < 0
                ? "#c45114"
                : "#1968a3"
              : n
                ? "#18483e"
                : "#fff";
        c.strokeStyle = n === 0 ? "#18483e" : "#fff";
        c.lineWidth = 1;
        c.beginPath();
        c.arc(x(a), y(b), 3 + Math.sqrt(Math.abs(n) / max) * 12, 0, 7);
        c.fill();
        c.stroke();
      }
    });
  }
  return { init, update };
})();
