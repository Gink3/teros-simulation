"use strict";
const batches = {
  serial: 0,
  selected: "",
  items: [],
  versions: 0,
  metrics: [
    ["population", "Population"],
    ["food", "Meals stored"],
    ["settlements", "Inhabited sites"],
    ["harvest", "Harvest"],
    ["livestock", "Livestock"],
    ["buildings", "Buildings"],
  ],
  init(makeFields, settings) {
    setInterval(() => {
      if (
        view === "compare" &&
        !document.hidden &&
        this.current()?.runs.some((r) =>
          ["running", "generating", "queued", "pausing"].includes(r.state),
        )
      )
        this.load();
    }, 4000);
    this.metrics.forEach(([key, label]) =>
      $("batchMetric").add(new Option(label, key)),
    );
    $("batchSelect").onchange = (e) => {
      this.selected = e.target.value;
      this.draw();
    };
    $("batchMetric").onchange = () => this.draw();
    $("batchDownload").onclick = () => this.export();
    const blocks = new Map();
    const seeds = (el) =>
      el.value
        .trim()
        .split(/[,\s]+/)
        .filter(Boolean);
    function estimate() {
      let total = 0,
        budget = 0;
      for (const v of blocks.values()) {
        const n = seeds(v.seeds).length;
        total += n;
        budget += n * v.max_mb.valueAsNumber;
      }
      $("estimate").textContent =
        total +
        " runs · " +
        fmt(budget || 0) +
        " MiB total save budget" +
        (total < 2 || total > 100 ? " · Use 2–100 runs" : "");
      $("queueBatch").disabled = total < 2 || total > 100;
      $("duplicate").disabled = blocks.size >= 100;
      for (const node of blocks.keys())
        node.querySelector("button").disabled = blocks.size === 1;
    }
    const add = () => {
      const block = document.createElement("fieldset");
      block.innerHTML =
        '<legend>Configuration</legend><div></div><button type="button">Remove</button>';
      const fields = makeFields(block.querySelector("div"), [
        ["label", "Configuration name"],
        ["seeds", "Seeds, separated by commas"],
        ...settings,
      ]);
      const previous = Array.from(blocks.values()).at(-1);
      if (previous) {
        for (const [key, el] of Object.entries(fields))
          el.value = previous[key].value;
        fields.biome.disabled = previous.biome.disabled;
      } else fields.seeds.value = "42, 43, 44";
      fields.label.value = "variant-" + ++this.serial;
      for (const el of Object.values(fields))
        el.name = "variant-" + this.serial + "-" + el.name;
      blocks.set(block, fields);
      block.querySelector("button").onclick = () => {
        blocks.delete(block);
        block.remove();
        estimate();
      };
      $("variants").append(block);
      estimate();
      return fields;
    };
    $("newbatch").onclick = () => {
      $("generator").hidden = true;
      $("batchForm").hidden = false;
      if (!blocks.size) add();
      $("batchName").focus();
    };
    $("duplicate").onclick = () => add().label.select();
    $("closeBatch").onclick = () => {
      $("batchForm").hidden = true;
    };
    $("batchForm").oninput = estimate;
    $("batchForm").onsubmit = async (e) => {
      e.preventDefault();
      $("batchError").textContent = "";
      const name = $("batchName").value.trim();
      const variants = [];
      for (const { label, seeds: input, ...fields } of blocks.values()) {
        const list = seeds(input);
        if (
          !list.length ||
          list.some((n) => !/^\d+$/.test(n) || Number(n) > 2147483647)
        ) {
          $("batchError").textContent =
            "Use integer seeds from 0 to 2147483647.";
          input.focus();
          return;
        }
        const config = {};
        for (const [key, el] of Object.entries(fields))
          config[key] = el.type === "number" ? el.valueAsNumber : el.value;
        variants.push({
          label: label.value.trim(),
          seeds: list.map(Number),
          config,
        });
      }
      if (await controls.submit({ action: "batch", name, variants })) {
        $("batchForm").hidden = true;
        $("batchName").value = "";
        blocks.clear();
        $("variants").replaceChildren();
        this.serial = 0;
        this.open(name);
      } else $("batchError").textContent = $("jobmsg").textContent;
    };
  },
  open(name) {
    this.selected = name;
    tab("compare");
  },
  async load() {
    const version = ++this.versions;
    try {
      const groups = await get("/api/batches");
      if (version !== this.versions || view !== "compare") return;
      this.items = groups;
      $("batchSelect").replaceChildren(
        new Option("All runs", ""),
        ...groups.map((b) => new Option(b.name, b.name)),
      );
      $("batchSelect").value = this.selected;
      $("compareError").textContent = "";
      this.draw();
    } catch (e) {
      $("compareError").textContent = "Could not update comparisons. Retrying…";
      console.error(e);
    }
  },
  current() {
    return this.items.find((b) => b.name === this.selected);
  },
  draw() {
    lab.update(this.current());
    const batch = this.current();
    $("analysis").hidden = $("batchDownload").hidden = !batch;
    if (!batch) return compareAll();
    const key = $("batchMetric").value;
    const rows = batch.runs;
    const variants = new Map();
    for (const row of rows) {
      if (!variants.has(row.variant)) variants.set(row.variant, []);
      variants.get(row.variant).push(row);
    }
    const complete = (r) =>
      r.state === "complete" && r.result?.day === r.config.days;
    const n = rows.filter(complete).length;
    $("batchProgress").textContent =
      n +
      " of " +
      rows.length +
      " completed · " +
      variants.size +
      " configurations · " +
      rows.filter((r) => r.state === "failed").length +
      " failed";
    const notes = ["Only completed runs contribute to the averages."];
    if (new Set(rows.map((r) => r.config.days)).size > 1)
      notes.push("Target days differ across configurations.");
    if (
      new Set(
        Array.from(variants.values(), (group) =>
          group
            .map((r) => r.config.seed)
            .sort()
            .join(","),
        ),
      ).size > 1
    )
      notes.push("Seed sets differ across configurations.");
    $("batchNote").textContent = notes.join(" ");
    const panel = $("means");
    panel.replaceChildren();
    const maximum = Math.max(
      1,
      ...rows.filter(complete).map((r) => r.result[key]),
    );
    for (const [name, group] of variants) {
      const cfg = group[0].config;
      const values = group.filter(complete).map((r) => r.result[key]);
      const average = values.length
        ? values.reduce((a, b) => a + b, 0) / values.length
        : null;
      const card = document.createElement("div");
      card.className = "variant-result";
      const label = document.createElement("div"),
        heading = document.createElement("b"),
        desc = document.createElement("small");
      heading.textContent = name + " · " + values.length + "/" + group.length;
      desc.textContent = [
        cfg.landscape,
        title(cfg.biome),
        title(cfg.scope),
        cfg.width + " × " + cfg.height,
        cfg.width_km + " km",
        cfg.settler_parties + " parties",
        cfg.days + " days",
      ].join(" · ");
      label.append(heading, desc);
      const bar = document.createElement("progress");
      bar.max = maximum;
      bar.value = average ?? 0;
      bar.setAttribute("aria-label", name + " mean " + key);
      const value = document.createElement("strong");
      value.textContent =
        average === null
          ? "Pending"
          : average.toLocaleString("en-US", { maximumFractionDigits: 2 }) +
            " avg";
      if (values.length) {
        const range = document.createElement("small");
        range.textContent =
          "Range " +
          fmt(Math.min(...values)) +
          " – " +
          fmt(Math.max(...values));
        value.append(range);
      }
      card.append(label, bar, value);
      panel.append(card);
    }
    table(
      "runs",
      [
        ["name", "Run"],
        ["variant", "Configuration"],
        ["seed", "Seed"],
        ["state", "Status"],
        ["day", "Day"],
        ["days", "Target"],
        ...this.metrics,
      ],
      rows.map((r) => ({
        ...r.result,
        id: r.name,
        name: r.name,
        seed: r.config.seed,
        days: r.config.days,
        variant: r.variant,
        state: title(r.state),
        available: !!r.result,
      })),
      (r) => {
        tab("overview");
        refresh(r.id);
      },
    );
  },
  export() {
    const batch = this.current();
    const keys = Object.keys(batch.runs[0].config);
    const lines = [
      [
        "batch",
        "run",
        "variant",
        "state",
        ...keys,
        "checkpoint_day",
        ...this.metrics.map((m) => m[0]),
      ],
    ];
    for (const r of batch.runs)
      lines.push([
        batch.name,
        r.name,
        r.variant,
        r.state,
        ...keys.map((k) => r.config[k]),
        r.result?.day,
        ...this.metrics.map(([k]) => r.result?.[k]),
      ]);
    // Names are validated slugs. Settings and metrics are numeric or allowlisted.
    const a = document.createElement("a");
    a.href = URL.createObjectURL(
      new Blob([lines.map((row) => row.join(",")).join("\r\n")], {
        type: "text/csv",
      }),
    );
    a.download = batch.name + "-batch.csv";
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 1000);
  },
};
