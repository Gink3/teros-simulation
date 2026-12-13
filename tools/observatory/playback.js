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
    this.days = run.frames.map(([day]) => day);
    this.exact = new Set(run.frames.filter((a) => a[1]).map((a) => a[0]));
    const last = Math.max(0, this.days.length - 1);
    $("seek").max = last;
    $("seek").value = last;
    $("seek").disabled = $("play").disabled = last === 0;
    $("seek").oninput = () => {
      this.stop();
      this.jump(+$("seek").value);
    };
    $("latest").onclick = () => {
      this.stop();
      this.jump(last);
    };
    $("play").onclick = () => {
      if (this.playing) return this.stop();
      this.playing = true;
      $("play").textContent = "Ⅱ Pause";
      if (+$("seek").value === last) this.jump(0);
      else this.advance();
    };
    this.describe();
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
    $("latest").disabled = !this.frame;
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
