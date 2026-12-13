"use strict";
function mapSites() {
  return replay.frame?.sites ?? data.sites;
}
const replay = {
  frame: null,
  day: null,
  epoch: 0,
  load(run) {
    this.stop();
    this.epoch++;
    this.frame = null;
    this.day = run.info.day;
    this.totals = new Map(run.series.map((row) => [row[0], row]));
    this.trends = new Map(run.trends.map((row) => [row.day, row]));
    this.days = run.frames.map(([day]) => day);
    const windows = $("historyWindow");
    windows.replaceChildren();
    for (let i = this.days.length - 1; i >= 0; i -= 2000) {
      const first = this.days[Math.max(0, i - 1999)],
        end = this.days[i];
      windows.add(new Option("Days " + fmt(first) + "–" + fmt(end), end));
    }
    windows.hidden = windows.length < 2;
    windows.onchange = () => this.local();
    this.exact = new Set(run.frames.filter((a) => a[1]).map((a) => a[0]));
    const last = Math.max(0, this.days.length - 1);
    $("seek").max = last;
    $("seek").value = last;
    $("seek").disabled = $("play").disabled = last === 0;
    $("seek").oninput = () => {
      this.stop();
      $("follow").checked = false;
      this.jump(+$("seek").value);
    };
    $("latest").onclick = () => {
      this.stop();
      this.jump(last);
    };
    $("follow").onchange = () => {
      if ($("follow").checked) {
        this.stop();
        this.jump(last);
        refresh();
      } else $("latest").disabled = false;
    };
    $("play").onclick = () => {
      if (this.playing) return this.stop();
      $("follow").checked = false;
      this.playing = true;
      $("play").textContent = "Ⅱ Pause";
      if (+$("seek").value === last) this.jump(0);
      else this.advance();
    };
    this.describe();
  },
  local() {
    const site = mapSites().find((s) => s.id === selected);
    const panel = $("development");
    panel.hidden = !site;
    if (!site) {
      this.key = null;
      return;
    }
    panel.querySelector("summary").textContent =
      site.name + " · Settlement history";
    const end = $("historyWindow").value || data.info.day;
    const key = JSON.stringify([
      data.info.id,
      data.info.revision,
      site.id,
      end,
    ]);
    panel.ontoggle = () => this.local();
    if (!panel.open || key === this.key) return;
    this.key = key;
    $("milestones").replaceChildren();
    $("localRange").textContent = "Reading recorded changes…";
    get(
      "/api/runs/" +
        data.info.id +
        "/development/" +
        encodeURIComponent(site.id) +
        "/" +
        end,
    )
      .then((rows) => {
        if (this.key !== key) return;
        if (!rows.length) {
          $("localRange").textContent =
            "No records for this settlement in this window.";
          return;
        }
        const changes = rows.filter(
          (row, i) =>
            i === 0 ||
            i === rows.length - 1 ||
            [1, 3, 4, 5].some((k) => row[k] !== rows[i - 1][k]),
        );
        $("localRange").textContent =
          rows.length +
          " observations in this window · Days " +
          rows[0][0] +
          "–" +
          rows.at(-1)[0] +
          ". Select a day to see changes in population, fields, structures or status.";
        table(
          "milestones",
          [
            ["day", "Day"],
            ["status", "Status"],
            ["residents", "Residents"],
            ["food", "Meals"],
            ["fields", "Fields"],
            ["structures", "Structures"],
            ["condition", "Condition"],
          ],
          changes
            .reverse()
            .map(
              ([
                day,
                residents,
                food,
                fields,
                status,
                structures,
                condition,
              ]) => ({
                id: String(day),
                day,
                residents,
                food,
                fields,
                status: title(status),
                structures,
                condition,
              }),
            ),
          (r) => {
            const index = this.days.indexOf(r.day);
            if (index < 0) return;
            this.stop();
            $("follow").checked = false;
            this.jump(index);
            $("timeline").scrollIntoView({ block: "start" });
          },
        );
      })
      .catch(() => {
        if (this.key === key) {
          this.key = null;
          $("localRange").textContent =
            "Could not read history. Reopen to retry.";
        }
      });
  },
  describe() {
    $("stamp").textContent = "Day " + fmt(this.day);
    const w = this.frame ? this.frame.wildlife : data.wildlife;
    const forage = mapSites().reduce((n, s) => n + (s.forage || 0), 0);
    $("frameInfo").textContent = !this.days.length
      ? "Reimport this save to enable playback."
      : (this.exact.has(this.day) ? "Checkpoint" : "History sample") +
        " · " +
        mapSites().length +
        " sites · " +
        fmt(forage) +
        " local forage · " +
        (w
          ? fmt(w.reduce((n, a) => n + a[2], 0)) + " wild animals"
          : "Wildlife unrecorded") +
        (this.frame
          ? " · Only the atlas and settlement details are rewound."
          : "");
    $("latest").disabled = !this.frame && $("follow").checked;
    const [, population, food, settlements] = this.totals.get(this.day) || [];
    const point = this.trends.get(this.day) || {};
    const measures = {
      population,
      food,
      settlements,
      births: point.births,
      deaths: point.deaths,
      fields: point.fields,
      roads: point.roads,
      ruins: point.ruins,
      buildings: point.buildings,
      livestock: point.livestock,
    };
    $("historyReadout").replaceChildren(
      ...Object.entries(measures)
        .filter(([, v]) => v != null)
        .map(([name, v]) => {
          const label = document.createElement("span");
          label.textContent = title(name) + " " + fmt(v);
          return label;
        }),
    );
  },
  stop() {
    clearTimeout(this.timer);
    this.playing = false;
    $("play").textContent = "▶ Play";
  },
  advance() {
    const i = +$("seek").value,
      step = +$("step").value;
    let j = i + 1;
    while (
      j < this.days.length - 1 &&
      (step
        ? this.days[j] < this.days[i] + step
        : !this.exact.has(this.days[j]))
    )
      j++;
    if (j >= this.days.length) this.stop();
    else this.jump(j);
  },
  async jump(i) {
    const version = ++this.epoch,
      day = this.days[i] ?? data.info.day;
    $("seek").value = i;
    try {
      const frame =
        day === data.info.day
          ? null
          : await get("/api/runs/" + data.info.id + "/frames/" + day);
      if (version !== this.epoch) return;
      this.day = day;
      this.frame = frame;
      if (!mapSites().some((s) => s.id === selected))
        selected = mapSites()[0]?.id;
      this.describe();
      paint();
      sites();
      focusSite();
      if (this.playing) this.timer = setTimeout(() => this.advance(), 420);
    } catch (e) {
      if (version !== this.epoch) return;
      this.stop();
      $("frameInfo").textContent = "Could not load this sample. Try again.";
    }
  },
  layers(c, grid, W, H) {
    c.save();
    c.translate(dx, dy);
    const x = (v) => ((v + 0.5) * W) / grid[0],
      y = (v) => ((v + 0.5) * H) / grid[1];
    c.lineWidth = 1.6;
    c.strokeStyle = "#705135";
    c.setLineDash([5, 3]);
    for (const path of this.frame?.roads ?? data.terrain.roads) {
      c.beginPath();
      for (const [a, b] of path) c.lineTo(x(a), y(b));
      c.stroke();
    }
    c.setLineDash([]);
    const layer = $("layer").value;
    if (layer === "Wildlife") {
      const herds = new Map();
      for (const [a, b, n] of (this.frame
        ? this.frame.wildlife
        : data.wildlife) || []) {
        const key = a + "," + b;
        herds.set(key, (herds.get(key) || 0) + n);
      }
      c.fillStyle = "#55356dc4";
      c.strokeStyle = "#fff6e8";
      c.lineWidth = 1;
      for (const [key, n] of herds) {
        const [a, b] = key.split(",").map(Number);
        c.beginPath();
        c.arc(x(a), y(b), Math.min(26, 3 + Math.sqrt(n) * 1.8), 0, 7);
        c.fill();
        c.stroke();
      }
    }
    if (layer === "Forage") {
      c.fillStyle = "#b3f74982";
      for (const site of mapSites()) {
        c.beginPath();
        c.arc(
          x(site.chunk[0]),
          y(site.chunk[1]),
          Math.min(50, Math.sqrt(site.forage || 0)),
          0,
          7,
        );
        c.fill();
      }
    }
    c.restore();
  },
};
