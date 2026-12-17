"use strict";
const sitePlan = {
  colors: [
    "#9eb670",
    "#bdb67d",
    "#659455",
    "#c09764",
    "#468ea6",
    "#999887",
    "#ebd3a0",
    "#8e6542",
    "#766b60",
  ],
  names: [
    "Grass",
    "Sparse grass",
    "Lush grass",
    "Soil",
    "Water",
    "Rock",
    "Lane",
    "Bridge",
    "Rubble",
  ],
  show(site) {
    const panel = $("localPlan");
    const key = JSON.stringify([data.info.id, data.info.revision, site?.id]);
    panel.hidden = !site || !!replay.frame;
    if (panel.hidden || key === this.key) return;
    this.key = key;
    const button = $("campaignDownload");
    const status = $("campaignStatus");
    const run = data.info.id, day = data.info.day;
    button.disabled = false;
    status.textContent = "Keep this checkpoint to synchronize your expedition later.";
    button.onclick = async () => {
      button.disabled = true;
      status.textContent = "Preparing the physical region…";
      try {
        const response = await fetch(
          "/api/runs/" + run + "/campaign/" + encodeURIComponent(site.id) + "/" + day,
        );
        const blob = await response.blob();
        const page = JSON.parse(await blob.text());
        if (!response.ok) throw new Error(page.error || "Campaign unavailable.");
        if (this.key !== key) return;
        const book = page.campaign;
        const home = page.settlements[page.start];
        status.textContent = [
          home.adventure.risk, Object.keys(page.settlements).length + " settlements",
          page.roads.length + " roads", "Day " + book.day,
          "Revision " + book.revision.slice(0, 12), "Acknowledged " + book.ack,
        ].join(" · ");
        const link = document.createElement("a");
        link.href = URL.createObjectURL(blob);
        link.download = run + "-day-" + day + "-campaign.json";
        link.click();
        setTimeout(() => URL.revokeObjectURL(link.href), 60000);
      } catch (error) {
        if (key === this.key) status.textContent = error.message;
      } finally {
        if (key === this.key) button.disabled = false;
      }
    };
    panel.open = false;
    this.bundle = null;
    $("planView").hidden = true;
    $("planHint").textContent =
      "Open to prepare a local map from the latest saved checkpoint.";
    panel.querySelector("summary").textContent = site.name + " · Local plan";
    panel.ontoggle = () => {
      if (panel.open && !this.bundle && !this.busy) this.load(site, key);
    };
    this.busy = false;
  },
  async load(site, key) {
    this.busy = true;
    $("planHint").textContent = "Checking the save and preparing the map…";
    try {
      const response = await fetch(
        "/api/runs/" +
          data.info.id +
          "/plan/" +
          encodeURIComponent(site.id) +
          "/" +
          data.info.day,
      );
      const bundle = await response.json();
      if (key !== this.key) return;
      if (!response.ok) throw Error(bundle.error || "The plan is unavailable.");
      this.bundle = bundle;
      $("planHint").textContent =
        "Day " +
        fmt(bundle.day) +
        " · " +
        bundle.dimensions.join(" × ") +
        (bundle.physical.persistent
          ? " · Saved settlement"
          : " · Derived terrain") +
        " · Select a plot for details.";
      $("planView").hidden = false;
      this.draw(bundle);
    } catch (error) {
      if (key === this.key) {
        $("planHint").textContent = error.message + " Reopen to retry.";
        this.bundle = null;
      }
    } finally {
      if (key === this.key) this.busy = false;
    }
  },
  draw(b) {
    const canvas = $("planCanvas"),
      ctx = canvas.getContext("2d");
    const tiles = b.physical.rows,
      unit = 8;
    const craft = b.craftsmanship;
    const woods = new Map();
    if (craft) {
      woods.set(craft.material.id, craft.material);
      for (const { material } of Object.values(craft.suppliers))
        woods.set(material.id, material);
    }
    const woodFor = (plot) =>
      woods.get(plot?.material ?? craft?.structures?.[plot?.building]);
    const side = tiles.length;
    canvas.width = canvas.height = side * unit;
    const ruins = (b.ruins || []).filter((r) => !r.reclaimed);
    const shapes = [...b.buildings, ...b.plots, ...ruins];
    const name = (s) =>
      s.day != null
        ? "Ruined " + title(s.kind)
        : s.building
          ? title(
              s.building
                .replace(/^works_/, "")
                .replace(/^shelter_(\d+)$/, (_, n) => "shelter_" + (+n + 1)),
            )
          : s.kind === "field"
            ? "Field " + (s.index + 1)
            : title(s.kind);
    const select = $("planLots");
    select.replaceChildren(
      new Option("Village center", ""),
      ...shapes.map((v, i) => new Option(name(v), String(i))),
    );
    // Texture is cosmetic and stable across zoom or selection changes.
    const surface = document.createElement("canvas");
    surface.width = surface.height = canvas.width;
    const ground = surface.getContext("2d");
    let noise = b.world_seed | 0;
    const sample = () =>
      ((noise = (Math.imul(noise, 1664525) + 1013904223) | 0) >>> 0) /
      4294967296;
    for (let y = 0; y < side; y++)
      for (let x = 0; x < side; x++) {
        const code = +tiles[y][x],
          left = x * unit,
          top = y * unit;
        ground.fillStyle = this.colors[code];
        ground.fillRect(left, top, unit, unit);
        ground.fillStyle = sample() < 0.5 ? "#31271e0c" : "#fff9c711";
        ground.fillRect(left, top, unit, unit);
        if (code === 6 && b.civic?.paved) {
          ground.fillStyle = "#877961";
          ground.fillRect(left, top, unit, unit);
          ground.fillStyle = "#cfbd97";
          for (const col of [0,4])
            for (const row of [0,4]) ground.fillRect(left+col,top+row,3,3);
        } else if (code === 7) {
          ground.fillStyle = "#563e2d";
          ground.fillRect(left, top, unit, 1);
          ground.fillRect(left, top + 4, unit, 1);
        } else if (code === 4) {
          ground.fillStyle = "#daffff76";
          if (tiles[y - 1]?.[x] !== "4") ground.fillRect(left, top, unit, 2);
          else if (sample() < 0.3) ground.fillRect(left + 1, top + 4, 5, 1);
        } else if (sample() < 0.6) {
          ground.fillStyle = "#393e2840";
          ground.fillRect(
            left + 1 + Math.floor(sample() * 4),
            top + 2,
            2,
            code === 2 ? 4 : 2,
          );
          ground.fillStyle = "#ffffc352";
          ground.fillRect(left + 4, top + 5, 2, 2);
        }
      }
    const paint = () => {
      ctx.drawImage(surface, 0, 0);
      for (const [i, s] of shapes.entries()) {
        const [x, y, w, h] = s.bounds.map((n) => n * unit);
        if (s.day == null && s.kind === "field") {
          ctx.fillStyle = "#47210b4d";
          for (let offset = 4; offset < w; offset += unit)
            ctx.fillRect(x + offset, y, 2, h);
        }
        if (s.building) {
          ctx.fillStyle = "#24170c4a";
          ctx.fillRect(x + 3, y + 4, w, h);
          ctx.fillStyle =
            s.stage === "foundation"
              ? "#cba993"
              : (woodFor(s)?.color ??
                (s.building.startsWith("works_") ? "#704d43" : "#a84e33"));
          ctx.fillRect(x, y, w, h);
          ctx.fillStyle = "#ffffff32";
          ctx.fillRect(x, y, w, h / 2);
          ctx.fillStyle = "#32181147";
          for (let offset = 4; offset < h; offset += 5)
            ctx.fillRect(x, y + offset, w, 1);
          ctx.fillStyle = "#fbd29790";
          ctx.fillRect(x, y + h / 2 - 2, w, 2);
        }
        ctx.setLineDash(["grazing", "pasture"].includes(s.kind) ? [4, 3] : []);
        ctx.strokeStyle = select.value === String(i) ? "#ffffa8" : "#473b2f";
        ctx.lineWidth = select.value === String(i) ? 5 : 2;
        ctx.strokeRect(x, y, w, h);
        ctx.setLineDash([]);
        if (s.entrance) {
          ctx.fillStyle = "#ffefad";
          ctx.fillRect(s.entrance[0] * unit, s.entrance[1] * unit, unit, unit);
        }
      }
      for (const detail of b.civic?.details || []) {
        const [x,y] = detail.point.map(v => v * unit);
        ctx.fillStyle = "#302d27";
        ctx.fillRect(x, y, unit, unit);
        ctx.fillStyle = detail.kind === "statue" ? "#c4ccbf" : "#ffd889";
        ctx.fillRect(x+1, y+1, 6, 5);
        ctx.fillStyle = "#493622";
        if (detail.kind === "window") ctx.fillRect(x+3, y, 1, 7);
        if (detail.kind === "plaque") ctx.fillRect(x+2, y+3, 4, 1);
        if (detail.kind === "statue") ctx.fillRect(x+1, y+5, 6, 1);
      }
      const [a, c] = b.window.arrival;
      ctx.strokeStyle = "#184837";
      ctx.fillStyle = "#fffbe3";
      ctx.lineWidth = 4;
      ctx.beginPath();
      ctx.arc((a + 0.5) * unit, (c + 0.5) * unit, 8, 0, 7);
      ctx.fill();
      ctx.stroke();
      const plot = select.value === "" ? null : shapes[+select.value];
      const focus = plot ? plot.bounds : b.window.arrival;
      const details = $("planDetails");
      details.replaceChildren(
        explorer.element("h3", plot ? name(plot) : "Village center"),
      );
      if (plot) {
        const [x, y, w, h] = plot.bounds;
        const field =
          plot.day == null && plot.kind === "field"
            ? b.census.fields[plot.index]
            : null;
        const facility =
          b.census.development?.facilities?.[
            plot.kind || plot.building?.replace(/^works_/, "")
          ];
        explorer.facts(details, {
          tile: x + ", " + y,
          footprint: w + " × " + h,
          door: plot.entrance?.join(", "),
          owner: plot.owner || field?.owner,
          stage: plot.day == null ? facility?.status || plot.stage : "Ruined",
          collapse_day: plot.day,
          timber: woodFor(plot)?.name,
          salvage: plot.salvage,
          condition: plot.condition == null ? undefined : plot.condition + "%",
          crop: field?.crop,
          phase: field?.phase,
          harvest: field?.harvested_food,
        });
      } else {
        explorer.facts(details, {
          arrival: focus.join(", "),
          buildings: b.buildings.length,
          land_plots: b.plots.length,
          ruins: ruins.length,
          reclaimed: (b.ruins || []).length - ruins.length,
          road_exits: b.gateways.length,
          bridge_tiles: tiles.join("").split("7").length - 1,
        });
      }
      if (b.civic) {
        if (b.civic.inn)
          details.append(explorer.element("p", "Inn · " + b.civic.inn.name + " offers food and lodging"));
        if (b.civic.paved) details.append(explorer.element("p", "Paved streets"));
        for (const d of b.civic.details.filter(d => d.maker))
          details.append(explorer.element("p", title(d.kind) + " by " + d.maker + " · day " + d.day));
      }
      if (craft) {
        const wood = woodFor(plot) ?? craft.material;
        details.append(
          explorer.element(
            "h3",
            wood.name +
              (wood.id === craft.material.id
                ? " · Local timber"
                : " · Imported timber"),
          ),
        );
        explorer.facts(details, {
          style: craft.style,
          artisan: craft.artisan || undefined,
          practice: craft.practice,
          recovered: craft.salvaged,
          imports: craft.imports,
          exports: craft.exports,
        });
        const specs = document.createElement("details");
        specs.append(explorer.element("summary", "Material properties"));
        explorer.facts(
          specs,
          Object.fromEntries(
            Object.entries(wood.properties).map(([key, v]) => [key, "×" + v]),
          ),
        );
        for (const [source, batch] of Object.entries(craft.suppliers)) {
          specs.append(
            explorer.element("p", batch.material.name + " from " + source),
          );
          explorer.facts(specs, {
            delivered: batch.delivered,
            used: batch.used,
            paid: batch.paid,
          });
        }
        details.append(specs);
      }
      for (const artifact of b.artifacts || []) {
        details.append(explorer.element("h3", artifact.name));
        explorer.facts(details, {
          material: artifact.material?.name,
          creator: artifact.creator || undefined,
          origin: artifact.origin,
          base_value: artifact.base_value,
          historical_value: artifact.value,
        });
        for (const event of artifact.history) {
          details.append(
            explorer.element(
              "p",
              "Day " +
                fmt(event.day) +
                " · " +
                title(event.kind) +
                (event.bonus ? " +" + fmt(event.bonus) : ""),
            ),
          );
        }
      }
      canvas.style.width = $("planZoom").value + "%";
      const port = canvas.parentElement;
      port.scrollLeft =
        ((focus[0] + (focus[2] || 1) / 2) / side) * canvas.clientWidth -
        port.clientWidth / 2;
      port.scrollTop =
        ((focus[1] + (focus[3] || 1) / 2) / side) * canvas.clientHeight -
        port.clientHeight / 2;
    };
    select.onchange = $("planZoom").onchange = paint;
    canvas.onclick = (e) => {
      const x = Math.floor((side * e.offsetX) / canvas.clientWidth),
        y = Math.floor((side * e.offsetY) / canvas.clientHeight);
      const i = shapes.findIndex(
        ({ bounds: [a, b, w, h] }) =>
          x >= a && y >= b && x < a + w && y < b + h,
      );
      if (i >= 0) {
        select.value = String(i);
        paint();
      }
      $("planTile").textContent =
        "Tile " + x + ", " + y + " · " + this.names[tiles[y]?.[x]];
    };
    $("planZoom").value = "100";
    $("planTile").textContent = "";
    $("planSave").onclick = () => {
      const link = document.createElement("a");
      link.href = URL.createObjectURL(
        new Blob([JSON.stringify(b)], { type: "application/json" }),
      );
      link.download =
        data.info.id +
        "-" +
        b.window.site.replace(/[^a-zA-Z0-9_-]/g, "-") +
        "-day-" +
        b.day +
        ".teros.json";
      link.click();
      setTimeout(() => URL.revokeObjectURL(link.href), 1000);
    };
    paint();
  },
};
