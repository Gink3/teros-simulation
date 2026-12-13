"use strict";
const controls = {
  epoch: 0,
  init() {
    const fields = [
      ["name", "Run name"],
      ["seed", "Seed", 73, 0, 2147483647],
      ["days", "Days to simulate", 365, 1, 1000000],
      [
        "landscape",
        "World model",
        ["living_v3", "living_v2", "living_v1", "watershed_v1"],
      ],
      ["scope", "Scope", ["region", "planet"]],
      ["biome", "Biome", ["mixed", "forest", "desert", "tundra"]],
      ["width", "Width in chunks", 24, 2, 512],
      ["height", "Height in chunks", 14, 2, 512],
      ["width_km", "Width in km", 384, 1, 25000000],
      ["settler_parties", "Settler parties", 24, 1, 3584],
      ["interval", "Checkpoint every (days)", 30, 1, 10000],
      ["keep", "Saves to keep", 2, 1, 100],
      ["max_mb", "Save budget (MiB)", 1024, 1, 65536],
    ];
    const makeFields = (container, specs) => {
      const inputs = {};
      for (const [key, text, value, min, max] of specs) {
        const label = document.createElement("label");
        label.textContent = text;
        const el = document.createElement(
          Array.isArray(value) ? "select" : "input",
        );
        if (Array.isArray(value))
          value.forEach((v) => el.add(new Option(title(v), v)));
        else if (["name", "seeds", "label"].includes(key))
          Object.assign(el, {
            placeholder: key === "seeds" ? "42, 43, 44" : "amber-vale",
            maxLength: key === "seeds" ? 1400 : 80,
          });
        else Object.assign(el, { type: "number", min, max, value });
        el.name = key;
        el.required = true;
        inputs[key] = el;
        label.append(el);
        container.append(label);
      }
      inputs.scope.onchange = () => {
        const planet = inputs.scope.value === "planet";
        inputs.width.value = planet ? 32 : 24;
        inputs.height.value = planet ? 16 : 14;
        inputs.width_km.value = planet ? 40000 : 384;
        inputs.biome.value = "mixed";
        inputs.biome.disabled = planet;
      };
      return inputs;
    };
    const inputs = makeFields($("parameters"), fields);
    batches.init(makeFields, fields.slice(2));
    $("limits").onsubmit = async (e) => {
      e.preventDefault();
      const concurrency = $("concurrency").valueAsNumber;
      if (await this.submit({ action: "configure", concurrency })) {
        this.editingLimit = false;
        $("concurrency").value = concurrency;
      }
    };
    $("concurrency").oninput = () => {
      this.editingLimit = true;
    };
    $("generator").onsubmit = async (e) => {
      e.preventDefault();
      const params = { action: "start" };
      for (const [k, el] of Object.entries(inputs))
        params[k] = el.type === "number" ? el.valueAsNumber : el.value;
      if (await this.submit(params)) {
        $("generator").hidden = true;
        inputs.name.value = "";
      }
    };
    $("newrun").onclick = () => {
      $("batchForm").hidden = true;
      $("generator").hidden = false;
      inputs.name.focus();
    };
    $("cancel").onclick = () => {
      $("generator").hidden = true;
    };
    $("forget").onclick = () => {
      $("token").value = "";
    };
    setInterval(() => {
      if (view === "controls" && !document.hidden) this.poll();
    }, 2500);
  },
  async submit(body) {
    if (!$("token").value) {
      $("jobmsg").textContent = "Enter the server control token first.";
      $("token").focus();
      return false;
    }
    if (this.busy) return false;
    this.busy = true;
    this.epoch++;
    $("jobmsg").textContent = "Sending request…";
    try {
      const res = await fetch("/api/jobs", {
        method: "POST",
        headers: {
          "Content-Type": "application/json",
          Authorization: "Bearer " + $("token").value,
        },
        body: JSON.stringify(body),
      });
      const state = await res.json();
      if (!res.ok) {
        $("jobmsg").textContent = state.error;
        return false;
      }
      $("jobmsg").textContent = "";
      this.show(state);
      return true;
    } catch {
      $("jobmsg").textContent =
        "Connection interrupted. Check job status before retrying.";
      return false;
    } finally {
      this.busy = false;
    }
  },
  async poll() {
    if (this.busy) return;
    const id = ++this.epoch;
    try {
      const s = await get("/api/status");
      if (id === this.epoch) this.show(s);
    } catch {
      $("heartbeat").textContent = "Unable to refresh server metrics";
    }
  },
  show(s) {
    const bytes = (n) =>
      n == null
        ? "—"
        : n >= 1073741824
          ? (n / 1073741824).toFixed(1) + " GiB"
          : (n / 1048576).toFixed(1) + " MiB";
    const duration = (n) =>
      n == null
        ? "—"
        : n < 60
          ? Math.ceil(n) + "s"
          : n < 3600
            ? Math.floor(n / 60) + "m " + Math.floor(n % 60) + "s"
            : Math.floor(n / 3600) + "h " + Math.floor((n % 3600) / 60) + "m";
    const active = new Set(s.running);
    const rate = s.jobs.reduce(
      (sum, j) => sum + (active.has(j.name) ? j.days_per_second : 0),
      0,
    );
    const full = active.size >= s.concurrency;
    $("scheduler").hidden = !s.available;
    $("concurrency").max = s.max_concurrency;
    if (!this.editingLimit) $("concurrency").value = s.concurrency;
    $("capacity").textContent =
      active.size +
      " active · " +
      s.queue.length +
      " queued · limit " +
      s.concurrency;
    $("generator").querySelector('[type="submit"]').textContent = full
      ? "Add to queue"
      : "Generate and start";
    $("heartbeat").textContent = "Updated " + new Date().toLocaleTimeString();
    $("vitals").innerHTML = [
      [
        "Combined speed",
        rate ? rate.toFixed(2) + " days/s" : active.size ? "Starting" : "Idle",
      ],
      ["Free disk", bytes(s.free_bytes)],
      ["Available RAM", bytes(s.memory_available_bytes)],
      ["1 min load · " + s.cpu_count + " CPUs", s.load_average.toFixed(2)],
    ]
      .map(
        ([k, v]) =>
          "<div class='stat'><label>" +
          k +
          "</label><strong>" +
          v +
          "</strong></div>",
      )
      .join("");
    $("newbatch").hidden =
      $("newrun").hidden =
      $("access").hidden =
        !s.available;

    const list = $("joblist");
    if (!s.jobs.length) {
      list.textContent = s.available
        ? "No managed simulations yet. Generate a world to start a run."
        : "Read-only server. Enable --watch and --token-file for simulation controls.";
      return;
    }
    list.replaceChildren();
    const byName = new Map(s.jobs.map((j) => [j.name, j]));
    const order = [
      ...active,
      ...s.queue,
      ...s.jobs
        .filter((j) => !active.has(j.name) && !j.queue_position)
        .map((j) => j.name),
    ];
    for (const key of order) {
      const j = byName.get(key);
      const row = document.createElement("article");
      row.className = "panel job";
      const name = document.createElement("h2");
      name.textContent = title(j.name);
      const header = document.createElement("div");
      header.className = "heading";
      const tag = document.createElement("span");
      row.dataset.state = j.state;
      tag.textContent = j.queue_position
        ? "Queued · #" + j.queue_position
        : title(j.state);
      header.append(name, tag);
      const progress = document.createElement("progress");
      progress.max = j.days;
      progress.value = j.day;
      progress.setAttribute("aria-label", "Days simulated");
      const caption = document.createElement("p");
      caption.textContent =
        (j.batch ? j.variant + " · " : "") +
        "Day " +
        fmt(j.day) +
        " / " +
        fmt(j.days) +
        " · Saved day " +
        fmt(j.saved_day) +
        " · " +
        j.config.landscape +
        " · Seed " +
        j.config.seed;
      const stats = document.createElement("div");
      stats.className = "readings";
      stats.innerHTML = [
        ["Elapsed", duration(j.elapsed_seconds)],
        [
          "Est. remaining",
          j.state === "running" ? duration(j.eta_seconds) : "—",
        ],
        ["Days / sec", j.days_per_second.toFixed(2)],
        ["Worker RAM", bytes(j.rss_bytes)],
        ["Peak RAM", bytes(j.peak_rss_bytes)],
        ["Saves", bytes(j.disk_bytes) + " / " + fmt(j.config.max_mb) + " MiB"],
      ]
        .map(([k, v]) => "<div><small>" + k + "</small><b>" + v + "</b></div>")
        .join("");
      row.append(header, caption, progress, stats);
      if (j.error) {
        const error = document.createElement("p");
        error.textContent = j.error;
        row.append(error);
      }
      const actions = document.createElement("footer");
      const button = (text, fn) => {
        const b = document.createElement("button");
        b.textContent = text;
        b.onclick = fn;
        actions.append(b);
      };
      if (s.available && ["generating", "running"].includes(j.state))
        button("Pause", () => this.submit({ action: "pause", name: j.name }));
      if (s.available && j.state === "queued")
        button("Remove from queue", () =>
          this.submit({ action: "dequeue", name: j.name }),
        );
      if (s.available && ["paused", "failed"].includes(j.state))
        button(full ? "Requeue" : "Resume", () => {
          const cmd = { action: "resume", name: j.name };
          if (j.error?.includes("max_mb")) {
            const size = prompt(
              "New save budget in MiB",
              Math.min(65536, 2 * j.config.max_mb),
            );
            if (!size) return;
            cmd.max_mb = Number(size);
          }
          this.submit(cmd);
        });
      if (j.batch) button("Compare · " + j.batch, () => batches.open(j.batch));
      if (j.saved_day || runs.some((r) => r.id === j.name))
        button("View results", async () => {
          await refresh(j.name);
          tab("overview");
        });
      row.append(actions);
      list.append(row);
    }
  },
};
