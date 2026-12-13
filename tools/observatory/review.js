"use strict";
const review = {
  rules: {
    extinct: ["Extinction", "1 when no residents survive", null, 0],
    growth: ["Population change", "% since initial arrival", -50, 500],
    density: ["Regional density", "Residents per km² of regional extent"],
    concentration: [
      "Population concentration",
      "% of settled residents in the largest settlement",
      null,
      90,
    ],
    survival: [
      "Occupied settlements",
      "% of recorded settlements currently inhabited",
      50,
    ],
    stress: [
      "Settlement stress",
      "% of inhabited sites marked stressed",
      null,
      50,
    ],
    empty: [
      "Empty reserves",
      "% of inhabited sites with no stored meals",
      null,
      50,
    ],
    water: [
      "Local water",
      "% of inhabited sites with water in the catchment",
      25,
    ],
    farm_water: [
      "Farm water access",
      "% of inhabited farming sites with catchment water",
    ],
    cultivation: ["Cultivation", "% of inhabited sites with farm plots"],
    connected: [
      "Road access",
      "% of inhabited sites linked to another by an open road",
    ],
    diversity: [
      "Wildlife persistence",
      "% of recorded species with living animals",
      50,
    ],
    capacity: [
      "Food capacity exceeded",
      "% of inhabited sites above their estimated support capacity",
      null,
      50,
    ],
    backgrounds: [
      "Origin diversity",
      "Distinct declared origin profiles among living founders",
    ],
    types: [
      "Settlement diversity",
      "Distinct recorded types at inhabited sites",
    ],
  },
  init() {
    const saved = "teros-checks-v1";
    let prefs;
    try {
      prefs = JSON.parse(localStorage.getItem(saved));
    } catch {}
    this.limits = {};
    for (const [key, [name, description, min, max]] of Object.entries(
      this.rules,
    )) {
      const row = document.createElement("div");
      row.innerHTML =
        '<div><b></b><small></small></div><strong></strong><label>Min <input type="number" step="any"></label><label>Max <input type="number" step="any"></label><span></span>';
      row.querySelector("b").textContent = name;
      row.querySelector("small").textContent = description;
      $("checks").append(row);
      const inputs = [...row.querySelectorAll("input")];
      inputs.forEach((i, j) => {
        i.defaultValue = [min, max][j] ?? "";
        i.setAttribute("aria-label", name + (j ? " maximum" : " minimum"));
        if (Array.isArray(prefs?.[key])) i.value = prefs[key][j] ?? "";
      });
    }
    const update = () => {
      const limits = {};
      let i = 0;
      for (const key in this.rules) {
        const inputs = $("checks").children[i++].querySelectorAll("input");
        const [lo, hi] = Array.from(inputs, (i) =>
          i.value === "" ? null : i.valueAsNumber,
        );
        const invalid = lo != null && hi != null && hi < lo;
        inputs[1].setCustomValidity(
          invalid ? "Maximum must be at least the minimum" : "",
        );
        if (invalid) {
          inputs[1].reportValidity();
          return;
        }
        limits[key] = [lo, hi];
      }
      this.limits = limits;
      if (data) {
        try {
          localStorage.setItem(saved, JSON.stringify(this.limits));
        } catch {}
        this.render();
      }
    };
    update();
    $("checks").onchange = update;
    $("defaults").onclick = () => {
      for (const i of $("checks").querySelectorAll("input"))
        i.value = i.defaultValue;
      update();
    };
    $("flagged").onchange = () => this.sweep();
    $("saveChecks").onclick = () => {
      const rows = [
        [
          "run",
          "day",
          "seed",
          "metric",
          "value",
          "minimum",
          "maximum",
          "status",
        ],
      ];
      for (const r of runs)
        for (const key in this.rules)
          rows.push([
            r.id,
            r.day,
            r.seed,
            key,
            r.quality?.[key],
            ...this.limits[key],
            this.result(r, key),
          ]);
      const a = document.createElement("a");
      a.href = URL.createObjectURL(
        new Blob([rows.map((r) => r.join(",")).join("\r\n")], {
          type: "text/csv",
        }),
      );
      a.download = "world-checks.csv";
      a.click();
      setTimeout(() => URL.revokeObjectURL(a.href), 1000);
    };
  },
  result(r, key) {
    const v = r.quality?.[key],
      [lo, hi] = this.limits[key];
    if (v == null) return "Unknown";
    if (lo == null && hi == null) return "Measured";
    return (lo != null && v < lo) || (hi != null && v > hi)
      ? "Review"
      : "In range";
  },
  render() {
    let i = 0,
      flagged = 0;
    for (const key in this.rules) {
      const row = $("checks").children[i++],
        v = data.info.quality?.[key];
      row.querySelector("strong").textContent =
        v == null
          ? "—"
          : v.toLocaleString("en-US", { maximumFractionDigits: 5 });
      const result = this.result(data.info, key);
      row.dataset.result = row.querySelector("span").textContent = result;
      flagged += result === "Review";
    }
    $("assessment").textContent = data.info.quality
      ? flagged + " flagged · Day " + fmt(data.info.day)
      : "Reindex the latest save to enable these checks.";
    this.sweep();
  },
  sweep() {
    const rows = runs
      .map((r) => {
        const issues = Object.keys(this.rules).filter(
          (k) => this.result(r, k) === "Review",
        );
        return {
          id: r.id,
          day: r.day,
          count: issues.length,
          details: r.quality
            ? issues.map((k) => this.rules[k][0]).join(" · ") || "—"
            : "Reindex needed",
        };
      })
      .filter((r) => !$("flagged").checked || r.count)
      .sort((a, b) => b.count - a.count);
    table(
      "outliers",
      [
        ["id", "Run"],
        ["day", "Day"],
        ["count", "Flags"],
        ["details", "Investigate"],
      ],
      rows,
      (r) => refresh(r.id),
    );
  },
};
