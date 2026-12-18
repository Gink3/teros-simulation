"use strict";
const darkMode = () => document.documentElement.dataset.theme === "dark";
const $ = (id) => document.getElementById(id);
const fmt = (value) => value.toLocaleString("en-US");
const title = (s) =>
  s.replace(/[_-]/g, " ").replace(/\b\w/g, (c) => c.toUpperCase());
const paths = {
  population:
    "M3 21v-3a6 6 0 0 1 12 0v3 M13 7a4 4 0 1 1-8 0 4 4 0 1 1 8 0 M16 4q6 3 0 7m1 3q5 1 4 7",
  settlements: "M2 11 12 3l10 8m-17-2v12h14V9m-9 12v-7h4v7",
  food: "M3 21 19 5M8 16Q1 15 3 9q6 1 5 7m4-4Q5 11 7 5q6 1 5 7m4-4q-1-6 6-6 0 7-6 6M8 16q6-1 7 5-7 1-7-5m4-4q6-1 7 5-7 1-7-5",
  livestock:
    "M7 8Q1 8 2 3l5 2h10l5-2q1 5-5 5m-11 0 2 10m10-10-2 10M9 15h6a3 3 0 0 1 0 6H9a3 3 0 0 1 0-6M9 10v1m6-1v1",
  day: "M4 5h16v16H4zM4 10h16M8 3v4m8-4v4",
  csv: "M12 2v13m-5-5 5 5 5-5M4 16v5h16v-5",
};
const icon = (k) =>
  '<svg width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="' +
  paths[k] +
  '"/></svg>';
let runs = [],
  data,
  selected,
  view = "overview",
  page = 100,
  request = 0,
  sortKey = "population",
  reverse = true;
const map = $("map").querySelector("canvas"),
  plot = $("chart").querySelector("canvas");
$("csv").insertAdjacentHTML("afterbegin", icon("csv"));
const metrics = ["day", "population", "food", "settlements"];
const urlRun = () => new URLSearchParams(location.search).get("run");
async function get(url) {
  const res = await fetch(url);
  if (!res.ok) throw Error(res.status);
  return res.json();
}
function status(ok) {
  $("sync").classList.toggle("bad", !ok);
  $("sync").textContent = ok
    ? "Server connected"
    : "Connection lost · retrying";
}
async function refresh(id) {
  const version = ++request;
  try {
    const list = await get("/api/runs");
    if (version !== request) return;
    runs = list;
    if (view === "compare") compare();
    if (view === "quality" && data) review.sweep();
    if (!runs.length) {
      $("empty").hidden = ["controls", "compare", "live"].includes(view);
      $("empty").textContent =
        "Waiting for a validated checkpoint. Import a save or add a run to the watched directory.";
      return status(true);
    }
    const run = runs.find((r) => r.id === (id || urlRun())) || runs[0];
    const changed = run.id !== data?.info.id;
    const reviewing =
      view === "overview" &&
      (!$("follow").checked || replay.playing || replay.frame);
    if (changed || (!reviewing && data.info.revision !== run.revision)) {
      const next = await get("/api/runs/" + run.id);
      if (version !== request) return;
      data = next;
      if (changed) {
        $("follow").checked = true;
        selected = null;
        page = 100;
        zoom = 1;
        dx = dy = 0;
        $("search").value = $("filter").value = "";
      }
      history.replaceState(null, "", "?run=" + run.id);
      $("dashboard").hidden = ["controls", "compare", "live"].includes(view);
      $("empty").hidden = true;
      render();
    }
    $("run").replaceChildren(
      ...runs.map((r) => new Option(title(r.id), r.id, false, r.id === run.id)),
    );
    status(true);
  } catch (e) {
    console.error(e);
    status(false);
  }
}
$("run").onchange = () => refresh($("run").value);
function tab(name) {
  view = name;
  $("dashboard").hidden = !data || ["controls", "compare", "live"].includes(name);
  $("empty").hidden = !!data || ["controls", "compare", "live"].includes(name);
  if (name !== "overview") replay.stop();
  if (name === "controls") controls.poll();
  document.querySelectorAll("[data-tab]").forEach((b) => {
    b.classList.toggle("active", b.dataset.tab === name);
    $(b.dataset.tab).hidden = b.dataset.tab !== name;
  });
  if (view === "live") return liveCampaign.poll();
  if (view === "compare") return compare();
  if (!data) return;
  if (view === "overview") draw();
  else if (view === "population") renderPopulation(data.population);
  else if (view === "economy") renderEconomy(data.economy);
  else if (view === "quality") review.render();
  else if (view === "events") events();
}
document
  .querySelectorAll("[data-tab]")
  .forEach((b) => (b.onclick = () => tab(b.dataset.tab)));
function render() {
  const r = data.info;
  $("meta").textContent = [
    title(r.biome) + " region",
    "Seed " + r.seed,
    r.model,
  ].join("   ·   ");
  $("day").innerHTML = icon("day") + "Day " + fmt(r.day);
  const stats = [
    ["population", "Population"],
    ["settlements", "Inhabited sites"],
    ["food", "Food reserves"],
    ["livestock", "Livestock"],
  ];
  $("stats").innerHTML = stats
    .map(
      ([k, label]) =>
        '<div class="stat"><label>' +
        icon(k) +
        label +
        "</label><strong>" +
        fmt(r[k]) +
        "</strong>" +
        (k === "livestock"
          ? '<span class="muted">animals</span>'
          : "<canvas></canvas>") +
        "</div>",
    )
    .join("");
  replay.load(data);
  if (!data.sites.some((s) => s.id === selected))
    selected = [...data.sites].sort((a, b) => b.population - a.population)[0]
      ?.id;
  terrain();
  sites();
  focusSite();
  tab(view);
}
function focusSite() {
  explorer.render();
  replay.local();
  const s = mapSites().find((s) => s.id === selected),
    node = $("focus");
  if (!s) {
    node.textContent = "No settlements have formed yet.";
    return;
  }
  if (replay.frame) {
    node.innerHTML =
      '<div class="eyebrow"></div><h2></h2><div class="numbers"></div><span class="muted"></span>';
    node.querySelector(".eyebrow").textContent = "Map · Day " + replay.day;
    node.querySelector("h2").textContent = s.name;
    node.querySelector(".numbers").innerHTML = [
      ["Residents", s.population],
      ["Meals", s.food],
      ["Forage", s.forage],
    ]
      .map(
        ([label, value]) =>
          "<div><b>" +
          fmt(value ?? "—") +
          "</b><span class='muted'>" +
          label +
          "</span></div>",
      )
      .join("");
    node.querySelector(":scope > .muted").textContent =
      title(s.status) + " · " + (s.fields ?? "—") + " fields";
    return;
  }
  node.innerHTML =
    '<div class="eyebrow">Selected settlement</div><h2></h2><div class="numbers"></div><details><summary></summary><span></span></details>';
  node.querySelector("h2").textContent = s.name;
  node.querySelector(".numbers").innerHTML = [
    ["Residents", s.population],
    ["Meals", s.food],
    ["Livestock", s.livestock],
  ]
    .map(
      ([label, n]) =>
        "<div><b>" +
        fmt(n) +
        '</b><span class="muted">' +
        label +
        "</span></div>",
    )
    .join("");
  node.querySelector("summary").textContent =
    s.buildings.length +
    " buildings · " +
    s.fields +
    " fields · " +
    fmt(s.harvest) +
    " meals harvested";
  node.querySelector("details span").textContent = [
    title(s.status),
    s.species,
    ...s.buildings.map(title),
  ]
    .filter(Boolean)
    .join(" · ");
}
function table(id, columns, rows, action, sortable = false) {
  const t = document.createElement("table"),
    head = t.createTHead().insertRow(),
    body = t.createTBody();
  for (const [key, label] of columns) {
    const th = document.createElement("th");
    if (sortable) {
      const b = document.createElement("button");
      b.textContent = label + (sortKey === key ? (reverse ? " ↓" : " ↑") : "");
      b.onclick = () => {
        reverse = key === sortKey ? !reverse : key !== "name";
        sortKey = key;
        sites();
      };
      th.append(b);
    } else th.textContent = label;
    head.append(th);
  }
  for (const r of rows) {
    const tr = body.insertRow();
    const clickable = action && r.available !== false;
    if (clickable) {
      tr.dataset.id = r.id;
      tr.onclick = () => action(r);
      tr.classList.toggle(
        "selected",
        r.id === (id === "runs" ? data?.info.id : selected),
      );
    }
    for (const [i, [key]] of columns.entries()) {
      const td = tr.insertCell();
      const target =
        clickable && !i ? td.appendChild(document.createElement("button")) : td;
      target.textContent = fmt(r[key] ?? "—");
    }
  }
  if (!rows.length) {
    const td = body.insertRow().insertCell();
    td.colSpan = columns.length;
    td.textContent = "No matching records";
  }
  $(id).replaceChildren(t);
}
function selectSite(s, center = false) {
  selected = s.id;
  focusSite();
  sites();
  if (center) {
    const { dimensions, grid } = data.terrain,
      aspect = dimensions[0] / dimensions[1];
    const w = map.clientWidth,
      h = map.clientHeight;
    dx =
      w / 2 -
      ((s.chunk[0] + 0.5) * Math.max(w, h * aspect * 0.88) * zoom) / grid[0];
    dy =
      h / 2 -
      ((s.chunk[1] + 0.5) * Math.max(h, (w / aspect) * 0.88) * zoom) / grid[1];
  }
  paint();
}
function sites() {
  const rows = mapSites()
    .filter((s) =>
      s.name.toLowerCase().includes($("search").value.toLowerCase()),
    )
    .map((s) => ({
      ...s,
      status: title(s.status),
      buildings: s.buildings?.length,
    }))
    .sort(
      (a, b) =>
        (reverse ? -1 : 1) *
        String(a[sortKey]).localeCompare(String(b[sortKey]), "en", {
          numeric: true,
        }),
    );
  table(
    "sites",
    [
      ["name", "Name"],
      ["status", "Status"],
      ["population", "Population"],
      ["food", "Meals stored"],
      ["fields", "Fields"],
      ...(replay.frame
        ? [["forage", "Forage"]]
        : [
            ["harvest", "Harvest"],
            ["livestock", "Livestock"],
            ["buildings", "Buildings"],
          ]),
    ],
    rows,
    (s) => {
      selectSite(s, true);
      $("map").scrollIntoView({ block: "center" });
    },
    true,
  );
}
function compare() {
  batches.load();
}
function compareAll() {
  table(
    "runs",
    [
      ["name", "Run"],
      ["model", "Model"],
      ["seed", "Seed"],
      ["day", "Day"],
      ["population", "Population"],
      ["food", "Meals stored"],
      ["settlements", "Inhabited"],
      ["harvest", "Harvest"],
      ["livestock", "Livestock"],
      ["buildings", "Buildings"],
    ],
    runs.map((r) => ({ ...r, name: title(r.id) })),
    (r) => {
      tab("overview");
      refresh(r.id);
    },
  );
}
function events() {
  const q = $("filter").value.toLowerCase();
  const rows = data.events
    .map((e) => ({ ...e, domain: title(e.domain), kind: title(e.kind) }))
    .filter((e) => Object.values(e).join(" ").toLowerCase().includes(q));
  table(
    "log",
    [
      ["day", "Day"],
      ["domain", "Domain"],
      ["kind", "Event"],
      ["subject", "Subject"],
      ["actor", "Actor"],
    ],
    rows.slice(0, page),
  );
  $("more").hidden = rows.length <= page;
}
$("search").oninput = sites;
$("filter").oninput = () => {
  page = 100;
  events();
};
$("more").onclick = () => {
  page += 100;
  events();
};
$("csv").onclick = () => {
  const csv = [metrics, ...data.series].map((r) => r.join(",")).join("\r\n");
  const a = document.createElement("a");
  a.href = URL.createObjectURL(new Blob([csv], { type: "text/csv" }));
  a.download = data.info.id + "-history.csv";
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 1000);
};
function canvas(el) {
  const w = el.clientWidth,
    h = el.clientHeight,
    dpr = Math.min(2, devicePixelRatio);
  el.width = w * dpr;
  el.height = h * dpr;
  const ctx = el.getContext("2d");
  ctx.scale(dpr, dpr);
  return [ctx, w, h];
}
function line(el, key, color, at) {
  const [c, w, h] = canvas(el),
    small = el !== plot,
    rows = data.series;
  const a = rows[0][0],
    b = rows.at(-1)[0],
    left = small ? 0 : 46,
    right = w - (small ? 0 : 14),
    top = 8,
    bottom = h - (small ? 2 : 25);
  let high = 1,
    low = Infinity;
  for (const row of rows) {
    high = Math.max(high, row[key]);
    low = Math.min(low, row[key]);
  }
  const base = small ? low : 0;
  if (!small) high = Math.ceil(high / 4) * 4;
  const x = (v) => left + ((v - a) / Math.max(1, b - a)) * (right - left);
  const y = (v) =>
    bottom - ((v - base) / Math.max(1, high - base)) * (bottom - top);
  if (!small) {
    c.fillStyle = darkMode() ? "#adbfba" : "#64736e";
    c.font = "11px system-ui";
    c.textAlign = "right";
    for (let n = 0; n <= 4; n++) {
      const py = y((n * high) / 4);
      c.fillText(fmt((n * high) / 4), left - 8, py + 4);
      c.fillStyle = darkMode() ? "#364c45" : "#e7e9e1";
      c.fillRect(left, py, right - left, 1);
      c.fillStyle = darkMode() ? "#adbfba" : "#64736e";
    }
    c.textAlign = "center";
    const step = Math.min(4, b - a);
    for (let i = 0; i <= step; i++) {
      const day = Math.round(a + (i * (b - a)) / (step || 1));
      c.fillText("D" + day, x(day), h - 4);
    }
  }
  const g = c.createLinearGradient(0, top, 0, bottom);
  g.addColorStop(0, color + "42");
  g.addColorStop(1, color + "03");
  c.beginPath();
  for (const row of rows) c.lineTo(x(row[0]), y(row[key]));
  c.strokeStyle = color;
  c.lineWidth = small ? 1.6 : 2;
  c.stroke();
  c.lineTo(x(b), bottom);
  c.lineTo(left, bottom);
  c.fillStyle = g;
  c.fill();
  if (small) return;
  const r = rows[at ?? rows.length - 1];
  c.fillStyle = color;
  c.fillRect(x(r[0]), y(r[key]), 1, bottom - y(r[key]));
  c.beginPath();
  c.arc(x(r[0]), y(r[key]), 4, 0, 7);
  c.fill();
  $("summary").innerHTML =
    "<strong>" +
    fmt(r[key]) +
    "</strong>" +
    ["", "residents", "meals", "inhabited sites"][key] +
    " · Day " +
    r[0];
}
let cursor;
function chart() {
  line(plot, +$("metric").value, darkMode() ? "#86dbb5" : "#21755c", cursor);
}
$("metric").onchange = chart;
plot.onpointermove = (e) => {
  const list = data.series,
    a = list[0][0],
    target =
      a + ((e.offsetX - 46) / (plot.clientWidth - 60)) * (list.at(-1)[0] - a);
  cursor = list.reduce(
    (best, row, i) =>
      Math.abs(row[0] - target) < Math.abs(list[best][0] - target) ? i : best,
    0,
  );
  chart();
};
plot.onpointerleave = () => {
  cursor = undefined;
  chart();
};
plot.onkeydown = (e) => {
  if (!["ArrowLeft", "ArrowRight"].includes(e.key)) return;
  const end = data.series.length - 1;
  cursor = Math.max(
    0,
    Math.min(end, (cursor ?? end) + (e.key === "ArrowLeft" ? -1 : 1)),
  );
  chart();
};
// Interpolate cell colours and elevations for display. Only saved coordinates drive markers.
let relief,
  zoom = 1,
  dx = 0,
  dy = 0,
  pins = [],
  drag;
function terrain() {
  if (explorer.raster()) return;
  const t = data.terrain,
    cols = t.dimensions[0] / t.size,
    rows = t.dimensions[1] / t.size;
  const colors = {
    grassland: "c2c487",
    hills: "a7a872",
    desert: "e6c281",
    woodland: "719764",
    dense_woods: "467557",
    wetland: "77a490",
    mountains: "afa18c",
    tundra: "cad0b7",
    rainforest: "356749",
    savanna: "d4ba72",
  };
  const elevation = $("layer").value === "Elevation";
  const cells = t.cells.map(([biome, h, lake]) => {
    const color = parseInt(colors[biome] || "b2bd83", 16);
    return [
      ...(elevation && !lake
        ? [96 + 138 * h, 126 + 97 * h, 93 + 90 * h]
        : [color >> 16, (color >> 8) & 255, color & 255]),
      h,
      lake ? 1 : 0,
    ];
  });
  relief = document.createElement("canvas");
  const w = (relief.width = Math.round(1550 * Math.min(1, cols / rows))),
    h = (relief.height = Math.round(1550 * Math.min(1, rows / cols)));
  const c = relief.getContext("2d"),
    img = c.createImageData(w, h),
    pixels = img.data;
  let seed = 231;
  const random = () =>
    (seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0) / 4294967296;
  const noise = new Float32Array(65536).map(() => random() - 0.5);
  const mix = (a, b, t) => a + (b - a) * t;
  const sample = (x, y) => {
    const i = Math.floor(x),
      j = Math.floor(y),
      a = x - i,
      b = y - j,
      k = (i + 256 * j) & 65535;
    return mix(
      mix(noise[k], noise[(k + 1) & 65535], a),
      mix(noise[(k + 256) & 65535], noise[(k + 257) & 65535], a),
      b,
    );
  };
  const cell = (x, y) =>
    cells[
      Math.max(0, Math.min(cols - 1, x)) +
        cols * Math.max(0, Math.min(rows - 1, y))
    ];
  const heights = new Float32Array(w * h);
  for (let y = 0; y < h; y++)
    for (let x = 0; x < w; x++) {
      const i = y * w + x,
        n = sample(x / 9, y / 9),
        m = sample(y / 35, x / 35);
      const u = (x / w) * cols - 0.5 + 0.34 * m + 0.16 * n,
        v = (y / h) * rows - 0.5 + 0.33 * sample(x / 41, y / 41) + 0.12 * n;
      const l = Math.floor(u),
        k = Math.floor(v),
        a = u - l,
        b = v - k;
      const p = cell(l, k),
        q = cell(l + 1, k),
        r = cell(l, k + 1),
        s = cell(l + 1, k + 1);
      const z =
        mix(mix(p[3], q[3], a), mix(r[3], s[3], a), b) +
        0.045 * m +
        0.017 * n +
        0.006 * sample(x / 3, y / 3);
      heights[i] = z;
      const shade =
        (x && y ? (heights[i - 1] + heights[i - w] - 2 * z) * 2300 : 0) +
        18 * (random() - 0.5) -
        ((z * 24) % 1 < 0.075 ? 13 : 0);
      const wet = mix(mix(p[4], q[4], a), mix(r[4], s[4], a), b);
      if (wet > 0.45) {
        const rim = Math.max(0, 0.72 - wet) * 150 + random() * 6;
        pixels[4 * i] = 74 + rim;
        pixels[4 * i + 1] = 143 + rim;
        pixels[4 * i + 2] = 160 + rim;
      } else
        for (let j = 0; j < 3; j++)
          pixels[4 * i + j] =
            mix(mix(p[j], q[j], a), mix(r[j], s[j], a), b) + shade;
      pixels[4 * i + 3] = 255;
    }
  c.putImageData(img, 0, 0);
  if (!elevation) {
    for (let i = 0; i < 18000; i++) {
      const x = random() * w,
        y = random() * h;
      const [biome, , lake] =
        t.cells[Math.floor((y / h) * rows) * cols + Math.floor((x / w) * cols)];
      if (lake || !["woodland", "rainforest", "dense_woods"].includes(biome))
        continue;
      c.fillStyle = random() < 0.5 ? "#254f3575" : "#c4ce8860";
      c.beginPath();
      c.moveTo(x, y - 6);
      c.lineTo(x - 3, y + 2);
      c.lineTo(x + 3, y + 2);
      c.fill();
    }
  }
  function paths(lines, color, width, unit, offset) {
    c.beginPath();
    c.lineWidth = width;
    c.strokeStyle = color;
    for (const points of lines)
      points.forEach(([x, y], i) =>
        c[i ? "lineTo" : "moveTo"](
          ((x + offset) * w) / unit[0],
          ((y + offset) * h) / unit[1],
        ),
      );
    c.stroke();
  }
  paths(t.rivers, "#c0dcce", 4, t.dimensions, 0);
  paths(t.rivers, "#478fa6", 2.5, t.dimensions, 0);
}
function paint() {
  if (!data || view !== "overview") return;
  const [c, w, h] = canvas(map),
    grid = data.terrain.grid;
  const aspect = data.terrain.dimensions[0] / data.terrain.dimensions[1];
  const W = Math.max(w, h * aspect * 0.88) * zoom,
    H = Math.max(h, (w / aspect) * 0.88) * zoom;
  dx = Math.max(w - W, Math.min(0, dx));
  dy = Math.max(h - H, Math.min(0, dy));
  c.imageSmoothingEnabled = !explorer.numeric();
  c.drawImage(relief, dx, dy, W, H);
  explorer.overlay(c, W, H);
  const occupied = [
    [10, 60, 47],
    [10, 81, 47],
    [10, 102, 47],
    [10, 30, 47],
  ];
  const pop = $("layer").value === "Population";
  replay.layers(c, grid, W, H);
  const ordered = explorer
    .pins()
    .sort(
      (a, b) =>
        (b.id === selected) - (a.id === selected) ||
        (b.population ?? -1) - (a.population ?? -1),
    );
  pins = ordered
    .map((site) => ({
      site,
      x: dx + ((site.chunk[0] + 0.5) * W) / grid[0],
      y: dy + ((site.chunk[1] + 0.5) * H) / grid[1],
    }))
    .filter(({ x, y }) => x >= 0 && x <= w && y >= 0 && y <= h);
  for (const { x, y } of pins) occupied.push([x - 7, y - 10, 14]);
  for (const pin of pins) {
    const { site, x, y } = pin;
    const active = site.id === selected;
    const radius = pop ? 5 + Math.sqrt(site.population) * 2 : active ? 8 : 5;
    c.fillStyle = active ? "#db972f" : site.population ? "#154e39" : "#90634a";
    c.lineWidth = 2;
    c.strokeStyle = "#fff9e7";
    c.beginPath();
    if (site.resource) {
      c.fillStyle = "#76467c";
      c.moveTo(x, y - 7);
      c.lineTo(x + 7, y);
      c.lineTo(x, y + 7);
      c.lineTo(x - 7, y);
      c.closePath();
    } else c.arc(x, y, radius, 0, 7);
    c.fill();
    c.stroke();
    if (active) {
      c.beginPath();
      c.arc(x, y, radius + 4, 0, 7);
      c.stroke();
    }
    c.font = "600 12px system-ui";
    const text = explorer.label(site);
    const width = c.measureText(text).width + 14;
    const mid = Math.min(w - width - 3, Math.max(3, x - width / 2));
    const label = [
      [mid, y - radius - 29],
      [mid, y + radius + 7],
      [x + radius + 8, y - 10],
      [x - radius - width - 8, y - 10],
    ].find(
      ([left, top]) =>
        left >= 2 &&
        top >= 2 &&
        left + width < w &&
        top + 21 < h &&
        !occupied.some(
          ([X, Y, L]) =>
            left < X + L + 3 && left + width + 3 > X && Math.abs(top - Y) < 24,
        ),
    );
    if (!label) continue;
    const [left, top] = label;
    occupied.push([left, top, width]);
    c.fillStyle = active ? "#184637" : "#fffbebec";
    c.beginPath();
    c.roundRect(left, top, width, 21, 4);
    c.fill();
    c.fillStyle = active ? "#fffbeb" : "#243a2e";
    c.fillText(text, left + 7, top + 15);
    pin.label = [left, top, width];
  }
  c.textAlign = "center";
  c.font = "bold 13px Georgia";
  c.fillStyle = "#193b32";
  c.fillText("N", w - 28, 24);
  c.beginPath();
  c.moveTo(w - 28, 29);
  c.lineTo(w - 35, 53);
  c.lineTo(w - 28, 47);
  c.lineTo(w - 21, 53);
  c.fill();
  $("scale").textContent = data.info.width
    ? fmt(Math.round((data.info.width * w) / W)) + " km across"
    : "";
}
map.onpointerdown = (e) => {
  drag = { x: e.offsetX, y: e.offsetY, dx, dy };
  map.setPointerCapture(e.pointerId);
};
map.onpointermove = (e) => {
  if (drag) {
    dx = drag.dx + e.offsetX - drag.x;
    dy = drag.dy + e.offsetY - drag.y;
    paint();
  }
};
map.onpointercancel = () => {
  drag = null;
};
map.onpointerup = (e) => {
  if (drag && Math.hypot(e.offsetX - drag.x, e.offsetY - drag.y) < 6) {
    const hit = pins.find((p) => {
      const [left, top, width] = p.label || [];
      return (
        Math.hypot(e.offsetX - p.x, e.offsetY - p.y) < 13 ||
        (e.offsetX >= left &&
          e.offsetX <= left + width &&
          e.offsetY >= top &&
          e.offsetY <= top + 21)
      );
    });
    if (hit?.site.resource) explorer.resource(hit.site);
    else if (hit) {
      explorer.cell = null;
      selectSite(hit.site);
    } else explorer.inspect(e.offsetX, e.offsetY);
  }
  drag = null;
};
function scale(z) {
  const ratio = z / zoom;
  dx = dx * ratio + ((1 - ratio) * map.clientWidth) / 2;
  dy = dy * ratio + ((1 - ratio) * map.clientHeight) / 2;
  zoom = z;
  paint();
}
$("plus").onclick = () => scale(Math.min(64, zoom * 1.5));
$("minus").onclick = () => scale(Math.max(1, zoom / 1.5));
$("reset").onclick = () => scale(1);
$("layer").onchange = () => {
  terrain();
  replay.describe();
  paint();
};
function draw() {
  if (!data || view !== "overview") return;
  cursor = undefined;
  document
    .querySelectorAll(".stat canvas")
    .forEach((el, i) =>
      line(
        el,
        [1, 3, 2][i],
        (darkMode()
          ? ["#86dbb5", "#efc988", "#93c9ee"]
          : ["#368169", "#9b833e", "#337693"])[i],
      ),
    );
  chart();
  paint();
}
document.addEventListener("themechange", draw);
new ResizeObserver(draw).observe($("map"));
tab("overview");
controls.init();
explorer.init();
lab.init();
review.init();
refresh();
setInterval(() => {
  if (!document.hidden && view !== "live") refresh();
}, 15000);
