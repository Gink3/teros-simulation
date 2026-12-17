"use strict";

const explorer = {
  layers: {
    temperature_c: ["Temperature", "#3369ae", "#fff0b9", "#bc452d"],
    moisture: ["Moisture", "#dfb773", "#b8d6aa", "#167577"],
    runoff: ["Runoff", "#f4ebcc", "#69bcaa", "#14577e"],
    discharge: ["Discharge", "#faf1ca", "#75bbce", "#334e99"],
  },
  init() {
    for (const [key, [label]] of Object.entries(this.layers))
      $("layer").add(new Option(label, key));
    for (const label of [
      "Fields",
      "Structures",
      "Resources",
      "Control",
      "Food capacity",
      "Groups",
      "Infestations",
      "Magic",
      "Trade",
    ])
      $("layer").add(new Option(label));
    $("map").insertAdjacentHTML(
      "beforeend",
      '<div id="atlasKey" hidden></div>',
    );
    $("overview")
      .querySelector(".split")
      .insertAdjacentHTML(
        "afterend",
        `
      <section class="panel" id="explorer">
        <div id="atlasCell"></div>
        <div id="siteLedger"></div>
      </section>`,
      );
  },
  numeric() {
    return !!this.layers[$("layer").value];
  },
  raster() {
    // The numeric layers have one pixel per saved sample. No procedural relief.
    const field = data.explorer?.fields || {};
    for (const opt of $("layer").options)
      if (this.layers[opt.value]) opt.disabled = !field[opt.value];
    if ($("layer").selectedOptions[0]?.disabled) $("layer").value = "Terrain";
    const key = $("layer").value,
      legend = $("atlasKey");
    legend.hidden = !this.numeric();
    if (legend.hidden) return false;
    const [label, ...colors] = this.layers[key];
    const values = field[key];
    let min = Infinity,
      max = -Infinity;
    for (const v of values)
      if (v != null) {
        min = Math.min(v, min);
        max = Math.max(v, max);
      }
    const log = key === "discharge";
    const fraction = (v) =>
      max === min
        ? 0
        : log
          ? Math.log1p(v - min) / Math.log1p(max - min)
          : (v - min) / (max - min);
    const [cols, rows] = this.shape();
    relief = document.createElement("canvas");
    relief.width = cols;
    relief.height = rows;
    const c = relief.getContext("2d");
    const ramp = c.createLinearGradient(0, 0, 256, 0);
    colors.forEach((v, i) => ramp.addColorStop(i / 2, v));
    // Palette is computed once for the entire atlas, including large planets.
    const strip = document.createElement("canvas");
    strip.width = 256;
    strip.height = 1;
    const palette = strip.getContext("2d");
    palette.fillStyle = ramp;
    palette.fillRect(0, 0, 256, 1);
    const shades = new Uint32Array(
      palette.getImageData(0, 0, 256, 1).data.buffer,
    );
    const image = c.createImageData(cols, rows);
    const pixels = new Uint32Array(image.data.buffer);
    values.forEach(
      (v, i) =>
        (pixels[i] =
          v == null ? 0xff888888 : shades[Math.round(255 * fraction(v))]),
    );
    c.putImageData(image, 0, 0);
    const scale = document.createElement("i");
    scale.style.background =
      "linear-gradient(to right," + colors.join(",") + ")";
    const unit = key === "temperature_c" ? " °C" : "";
    legend.replaceChildren(
      label + (log ? " (log) " : " "),
      fmt(min) + unit,
      scale,
      fmt(max) + unit,
    );
    return true;
  },
  shape() {
    return data.terrain.dimensions.map((v) => v / data.terrain.size);
  },
  resources() {
    return replay.frame ? replay.frame.resources : data.explorer?.resources;
  },
  groups() {
    return replay.frame ? replay.frame.groups : data.groups;
  },
  network(c, W, H) {
    const layer = $("layer").value;
    const [gx, gy] = data.terrain.grid;
    const x = (a) => (W * (a + 0.5)) / gx,
      y = (b) => (H * (b + 0.5)) / gy;
    let note;
    if (layer === "Magic") {
      let count = 0, casts = 0, trained = 0;
      for (const site of replay.frame ? [] : data.sites) {
        const town = data.explorer?.sites[site.id];
        const lore = town?.industry?.lore;
        if (!lore?.density) continue;
        count++;
        casts += lore.casts;
        trained += town.trained || 0;
        const [a, b] = site.chunk;
        c.strokeStyle = town.trained ? "#ffde68" : "#8559ef";
        c.lineWidth = 4;
        c.beginPath();
        c.arc(x(a), y(b), 9 + lore.density / 8, 0, Math.PI * 2);
        c.stroke();
      }
      note = replay.frame ? "Magic available at Latest" : !count ?
        "No magic surveys recorded" :
        count + " surveys · Larger rings indicate higher ambient magic · Gold marks trained residents · " +
        trained + " trained · " + casts + " casts";
    } else if (layer === "Infestations") {
      const model = !replay.frame && data.explorer?.infestations;
      const packs = model?.packs || [];
      const living = packs.filter((p) => p.population > 0);
      note = !model
        ? "No pack records for this observation"
        : living.length +
          " living packs · " +
          fmt(living.reduce((sum, p) => sum + p.population, 0)) +
          " creatures · " + packs.length + "/" + (model.pack_limit ?? 96) +
          " pack records · Red spiders, green trolls, violet wisps · × lost pack" +
          (model.extinct.length
            ? " · Extinct " + model.extinct.map(title).join(", ")
            : "");
      for (const pack of packs) {
        const [a, b] = pack.chunk;
        c.fillStyle =
          { giant_spider: "#ad343d", troll: "#165f3c", wisp: "#6c45c2" }[
            pack.species
          ] || "#61342a";
        c.strokeStyle = "#fff6e5";
        c.lineWidth = 1.5;
        c.beginPath();
        if (pack.population) {
          c.arc(
            x(a),
            y(b),
            5 + Math.min(10, Math.sqrt(pack.population)),
            0,
            Math.PI * 2,
          );
          c.fill();
        } else {
          c.strokeStyle = "#453a3b";
          for (const sign of [-1, 1]) {
            c.moveTo(x(a) - 5, y(b) - 5 * sign);
            c.lineTo(x(a) + 5, y(b) + 5 * sign);
          }
        }
        c.stroke();
      }
    } else if (layer === "Groups") {
      const groups = this.groups();
      note = groups
        ? groups.length + " located groups · select a sector for details"
        : "No group records";
      for (const group of groups || []) {
        const [a, b] = group.chunk;
        c.fillStyle = group.kind === "caravan" ? "#cc7538" : "#3d4194";
        c.strokeStyle = "#fcf8ed";
        c.lineWidth = 1.5;
        c.fillRect(x(a) - 8, y(b) - 8, 16, 16);
        c.strokeRect(x(a) - 8, y(b) - 8, 16, 16);
      }
    } else if (layer === "Trade") {
      const sectors = new Map(data.sites.map((s) => [s.id, s.chunk]));
      let count = 0;
      if (!replay.frame)
        for (const route of data.economy?.routes || []) {
          const a = sectors.get(route.origin),
            b = sectors.get(route.destination);
          if (!a || !b) continue;
          count++;
          c.strokeStyle = "#87371b";
          c.setLineDash([8, 4]);
          c.lineWidth = 2 + Math.min(6, Math.log2(1 + route.delivered));
          c.beginPath();
          c.moveTo(x(a[0]), y(a[1]));
          c.lineTo(x(b[0]), y(b[1]));
          c.stroke();
        }
      note = replay.frame
        ? "Trade links available at Latest"
        : count + " trade links · direct endpoints, width by deliveries";
    } else if (layer === "Control")
      note = "Recorded settlement controller · borders unknown";
    else if (layer === "Food capacity")
      note = "Estimated residents supported by local food policy";
    if (note) {
      $("atlasKey").hidden = false;
      $("atlasKey").textContent = note;
    }
  },
  pins() {
    return $("layer").value === "Resources"
      ? [...(this.resources() || []), ...mapSites()]
      : [...mapSites()];
  },
  label(site) {
    if (site.resource)
      return title(site.resource) + " · " + (site.remaining ?? "—");
    const structures = replay.frame
      ? site.structures
      : data.explorer?.sites[site.id]?.structures.length;
    const layer = $("layer").value;
    const values = {
      Population: site.population,
      Magic: replay.frame ? null : data.explorer?.sites[site.id]?.industry?.lore?.density,
      Forage: site.forage,
      Fields: site.fields,
      Structures: structures,
      Control: site.controller === "" ? "Unclaimed" : site.controller,
      "Food capacity": site.support,
    };
    return (
      site.name +
      (Object.hasOwn(values, layer) ? " · " + (values[layer] ?? "—") : "")
    );
  },
  resource(site) {
    const [cols, rows] = this.shape();
    const [gx, gy] = data.terrain.grid;
    this.cell =
      Math.floor(((site.chunk[0] + 0.5) * cols) / gx) +
      cols * Math.floor(((site.chunk[1] + 0.5) * rows) / gy);
    this.render();
    paint();
  },
  overlay(c, W, H) {
    if ($("layer").value === "Resources") {
      const note = !this.resources()
        ? "No resource observations"
        : this.resources().length
          ? "◆ Resource · units remaining"
          : "No resource sites recorded";
      if ($("atlasKey").textContent !== note) $("atlasKey").textContent = note;
      $("atlasKey").hidden = false;
    }
    this.width = W;
    this.height = H;
    const [cols, rows] = this.shape(),
      w = W / cols,
      h = H / rows;
    c.save();
    c.translate(dx, dy);
    this.network(c, W, H);
    if (Math.min(w, h) > 30) {
      c.strokeStyle = "#2f432e52";
      c.beginPath();
      for (let x = Math.ceil(-dx / w) * w; x <= map.clientWidth - dx; x += w) {
        c.moveTo(x, -dy);
        c.lineTo(x, map.clientHeight - dy);
      }
      for (let y = Math.ceil(-dy / h) * h; y <= map.clientHeight - dy; y += h) {
        c.moveTo(-dx, y);
        c.lineTo(map.clientWidth - dx, y);
      }
      c.stroke();
    }
    if (this.cell != null) {
      const x = this.cell % cols,
        y = Math.floor(this.cell / cols);
      c.lineWidth = 4;
      c.strokeStyle = "#19382e";
      c.strokeRect(x * w, y * h, w, h);
      c.lineWidth = 2;
      c.strokeStyle = "#ffe698";
      c.strokeRect(x * w, y * h, w, h);
    }
    c.restore();
  },
  inspect(x, y) {
    const [cols, rows] = this.shape();
    this.cell =
      Math.min(
        cols - 1,
        Math.max(0, Math.floor(((x - dx) * cols) / this.width)),
      ) +
      cols *
        Math.min(
          rows - 1,
          Math.max(0, Math.floor(((y - dy) * rows) / this.height)),
        );
    this.render();
    paint();
  },
  center(i) {
    const [cols, rows] = this.shape();
    this.cell = i;
    const ratio = Math.max(1, Math.min(64 / zoom, (40 * cols) / this.width));
    zoom *= ratio;
    dx = map.clientWidth / 2 - (((i % cols) + 0.5) * this.width * ratio) / cols;
    dy =
      map.clientHeight / 2 -
      ((Math.floor(i / cols) + 0.5) * this.height * ratio) / rows;
    this.render();
    paint();
  },
  render() {
    if (!data) return;
    const site = mapSites().find((s) => s.id === selected);
    if (this.run !== data.info.id || this.selection !== selected)
      this.cell = null;
    this.run = data.info.id;
    this.selection = selected;
    if (this.payload !== data) {
      this.payload = data;
      this.people = new Map(
        (data.population?.people || []).map((p) => [p.id, p]),
      );
    }
    this.showCell(site);
    sitePlan.show(site);
    if (
      this.ledgerSite !== site ||
      this.ledgerDay !== replay.day ||
      this.ledgerRun !== data.info.id
    ) {
      this.ledgerSite = site;
      this.ledgerDay = replay.day;
      this.ledgerRun = data.info.id;
      this.showSite(site);
    }
  },
  element(tag, text, cls = "") {
    const node = document.createElement(tag);
    node.textContent = text;
    node.className = cls;
    return node;
  },
  button(text, fn) {
    const button = this.element("button", text);
    button.type = "button";
    button.onclick = fn;
    return button;
  },
  facts(box, record) {
    const list = this.element("dl", "");
    for (const [k, v] of Object.entries(record)) {
      if (v == null || v === "") continue;
      const label = k === "area_km2" ? "Area (km²)" : title(k);
      const text =
        typeof v === "number"
          ? v.toLocaleString("en-US", { maximumFractionDigits: 4 })
          : typeof v === "boolean"
            ? v
              ? "Yes"
              : "No"
            : v;
      list.append(this.element("dt", label), this.element("dd", text));
    }
    if (list.childElementCount) box.append(list);
  },
  showCell(site) {
    const box = $("atlasCell"),
      [cols, rows] = this.shape(),
      grid = data.terrain.grid;
    const [cx, cy] = site?.chunk ?? [
      Math.floor(grid[0] / 2),
      Math.floor(grid[1] / 2),
    ];
    const i =
      this.cell ??
      Math.floor(((cx + 0.5) * cols) / grid[0]) +
        cols * Math.floor(((cy + 0.5) * rows) / grid[1]);
    const x = i % cols,
      y = Math.floor(i / cols);
    const [biome, elevation, lake] = data.terrain.cells[i];
    const f = data.explorer?.fields || {};
    const chunk = [
      Math.floor((x * grid[0]) / cols),
      Math.floor((y * grid[1]) / rows),
    ];
    box.replaceChildren(
      this.element(
        "div",
        "Atlas cell " + x + ", " + y + " · sector " + chunk.join(", "),
        "eyebrow",
      ),
      this.element("h2", title(biome) + (lake ? " · Lake" : "")),
    );
    this.facts(box, {
      elevation,
      "Temperature (°C)": f.temperature_c?.[i],
      "Latitude (°)": f.latitude?.[i],
      moisture: f.moisture?.[i],
      runoff: f.runoff?.[i],
      discharge: f.discharge?.[i],
    });
    const controls = this.element("div", "", "atlasActions");
    controls.append(this.button("Zoom to cell", () => this.center(i)));
    const next = f.drain_to?.[i];
    if (Number.isInteger(next) && next >= 0 && next < cols * rows && next !== i)
      controls.append(this.button("Follow drainage", () => this.center(next)));
    box.append(
      controls,
      this.element(
        "p",
        "Select any point on the atlas to inspect its saved terrain sample.",
        "muted",
      ),
    );
    if (!replay.frame)
      for (const p of data.explorer?.infestations?.packs || []) {
        if (p.chunk[0] !== chunk[0] || p.chunk[1] !== chunk[1]) continue;
        box.append(
          this.element(
            "h3",
            title(p.species) + " · " + (p.population || "Extinct"),
          ),
        );
        this.facts(box, {
          pack: p.id,
          split_from: p.parent,
          founded: p.founded,
          food_consumed: p.food_consumed,
          hunger: p.hunger,
          births: p.births,
          starved: p.starved,
          hunted: p.hunted,
          player_kills: p.player_kills || 0,
          threat: p.threat,
          resident_kills: p.resident_kills || 0,
          wildlife_kills: p.wildlife_kills || 0,
          pack_kills: p.pack_kills || 0,
          lost_to_predators: p.monster_losses || 0,
          last_prey: p.last_prey ? p.last_prey.prey + " · day " + p.last_prey.day : null,
          remaining_meals: p.meals || 0,
          departures: p.departures,
          extinct_day: p.extinct_day >= 0 ? p.extinct_day : null,
        });
      }
    for (const group of this.groups() || []) {
      if (group.chunk[0] !== chunk[0] || group.chunk[1] !== chunk[1]) continue;
      box.append(this.element("b", title(group.kind) + " · " + group.id));
      this.facts(box, {
        population: group.population,
        status: group.status,
        destination: group.destination,
      });
    }
    if (this.resources()) {
      for (const {
        name,
        resource,
        chunk: [a, b],
        id,
        ...stats
      } of this.resources()) {
        if (a !== chunk[0] || b !== chunk[1]) continue;
        box.append(this.element("b", name || title(resource)));
        this.facts(box, stats);
      }
    }
    const herds = new Map();
    for (const [a, b, n, species] of (replay.frame
      ? replay.frame.wildlife
      : data.wildlife) || [])
      if (a === chunk[0] && b === chunk[1])
        herds.set(species, (herds.get(species) || 0) + n);
    if (herds.size) {
      box.append(this.element("b", "Sector wildlife"));
      this.facts(box, Object.fromEntries(herds));
    }
  },
  visit(id) {
    $("population").dataset.world = data.population.world;
    $("population").dataset.resident = id;
    tab("population");
    $("population").querySelector(".pop-self h3")?.focus();
  },
  showIndustry(section, t, resident) {
    const box = section("Industry · " + fmt(t.fulfilled) + " deliveries");
    box.id = "industry";
    this.facts(box, {
      failed_orders: t.failed, repairs: t.repairs, recovered_parts: t.salvaged,
      export_income: t.revenue, import_cost: t.spent,
    });
    const lore = t.lore;
    if (lore?.density) {
      box.append(this.element("h4", "Magic and local resources"));
      this.facts(box, {
        ambient_magic: lore.density + "/100", casts: lore.casts,
        discoveries: lore.discoveries, manuscripts: lore.manuscripts,
        spoiled_units: lore.spoiled, spells: lore.known_spells.map(title).join(", ") || "None",
      });
      for (const [name, rows] of [["Opportunities", lore.opportunities], ["Recent traces", lore.traces]]) {
        if (!rows.length) continue;
        const log = this.element("details", "");
        log.append(this.element("summary", name + " · " + rows.length));
        for (const event of [...rows].reverse()) this.facts(log, event);
        box.append(log);
      }
    }
    if (t.order) {
      const o = t.order;
      box.append(this.element("p", title(o.product) + " for " + o.buyer +
        " · ordered day " + o.day + " · quoted " + o.price + " coins"));
    }
    const search = this.element("input", "");
    search.type = "search";
    search.placeholder = "Filter goods";
    search.setAttribute("aria-label", "Filter goods");
    const chart = this.element("div", "");
    box.append(this.element("h4", "Production and stock"), search, chart);
    const products = [...new Set([t.produced, t.deposits, t.stock, t.imports,
      t.exports, t.consumed, t.prices].flatMap(Object.keys))]
      .sort((a,b) => (t.produced[b] || 0) - (t.produced[a] || 0) || a.localeCompare(b));
    const peak = Math.max(1, ...Object.values(t.produced));
    search.oninput = () => {
      chart.replaceChildren();
      for (const k of products) {
        if (!title(k).toLowerCase().includes(search.value.trim().toLowerCase())) continue;
        const row = this.element("details", "");
        const b = t.stock[k];
        const label = this.element("summary", title(k) + " · " + (t.produced[k] || 0) +
          " made · " + (b?.quantity || 0) + " held ");
        const bar = this.element("meter", "");
        bar.max = peak;
        bar.value = t.produced[k] || 0;
        bar.setAttribute("aria-label", title(k) + " output relative to peak");
        label.append(bar);
        row.append(label);
        this.facts(row, {local_supply:t.deposits[k], price:t.prices[k], consumed:t.consumed[k],
          imported:t.imports[k], exported:t.exports[k], origin:b?.origin, quality:b?.quality,
          maker:b?.maker, ...b?.materials});
        const source = lore?.sites[k];
        if (source) this.facts(row, {
          method: title(source.method), capacity: source.capacity,
          status: source.hidden ? "Hidden" : "Surveyed", affinity: source.affinity,
          player_harvest: source.taken, preserved_until: lore.preservation[k],
        });
        chart.append(row);
      }
      if (!chart.childElementCount) chart.append(this.element("p", "No matching goods."));
    };
    search.oninput();
    for (const [name, {owner, ...shop}] of Object.entries(t.shops)) {
      box.append(this.element("h4", title(name)));
      resident(box, owner);
      this.facts(box, shop);
    }
    for (const [home, items] of Object.entries(t.homes)) {
      box.append(this.element("h4", "Household · " + home));
      for (const {lot, ...item} of Object.values(items)) {
        this.facts(box, {...item, maker:lot.maker, origin:lot.origin, quality:lot.quality});
      }
    }
    box.append(this.element("h4", "Recent activity"));
    for (const {action_id, ...event} of [...t.recent].reverse()) this.facts(box, event);
  },
  showSite(site) {
    const box = $("siteLedger");
    box.replaceChildren(
      this.element("div", "Settlement · Day " + fmt(replay.day), "eyebrow"),
      this.element("h2", site?.name || "No selected settlement"),
    );
    if (!site) return;
    const detail = data.explorer?.sites[site.id];
    if (replay.frame)
      this.facts(box, {
        status: site.status,
        condition: site.condition,
        housing_capacity: site.housing_capacity,
        households: site.households,
        food_capacity: site.support,
        structures: site.structures,
        fields: site.fields,
        controller: site.controller,
      });
    if (replay.frame || !detail) {
      box.append(
        this.element(
          "p",
          replay.frame
            ? "Return to Latest to inspect households and works."
            : "Reimport this save to inspect households and works.",
          "muted",
        ),
      );
      return;
    }
    const {
      structures,
      works,
      households,
      plots,
      herd,
      ecology,
      industry,
      garments,
      resident_races,
      ...facts
    } = detail;
    if (facts.owner_household)
      facts.owner_household =
        households[facts.owner_household]?.name || facts.owner_household;
    this.facts(box, {
      ...facts,
      food_capacity: site.support,
      residents: Object.entries(resident_races || {})
        .map(([k, n]) => title(k) + " " + n)
        .join(" · "),
    });
    const section = (label) => {
      const node = this.element("details", "");
      node.append(this.element("summary", label));
      box.append(node);
      return node;
    };
    const resident = (node, id) => {
      if (!id) return;
      const p = this.people.get(id);
      if (p)
        node.append(
          this.button(
            p.name + (p.age == null ? "" : " · " + fmt(p.age) + " yr"),
            () => this.visit(id),
          ),
        );
      else node.append(this.element("span", id));
    };
    if (garments?.length) {
      const orders = section("Dyer’s commissions · " + garments.length);
      orders.id = "dyerOrders";
      for (const row of garments) {
        resident(orders, row.person);
        this.facts(orders, {
          day: row.day,
          garment: title(row.item.replace(/^guild:/, "")),
          cloth: title(row.fiber.replace(/^guild:/, "")),
          primary: title(row.primary),
          trim: title(row.trim),
          quality: row.quality,
          coins_paid: row.reward,
        });
      }
    }
    if (industry) this.showIndustry(section, industry, resident);
    const homes = section("Households · " + Object.keys(households).length);
    for (const [id, { members = [], name, ...goods }] of Object.entries(
      households,
    )) {
      homes.append(
        this.element("b", name + " · " + members.length + " present"),
      );
      this.facts(homes, goods);
      for (const [pid, skills] of members) {
        resident(homes, pid);
        this.facts(homes, skills);
      }
    }
    const buildings = section(
      "Structures and public works · " +
        (structures.length + Object.keys(works).length),
    );
    for (const { kind, ...structure } of structures) {
      buildings.append(this.element("b", title(kind || "Structure")));
      this.facts(buildings, structure);
    }
    for (const [kind, { builder, ...work }] of Object.entries(works)) {
      buildings.append(this.element("b", title(kind)));
      this.facts(buildings, work);
      if (builder) buildings.append(this.element("span", "Builder"));
      resident(buildings, builder);
    }
    const farms = section(
      "Fields · " +
        plots.length +
        "   /   Livestock · " +
        (herd.population ?? 0),
    );
    plots.forEach(({ owner, ...plot }, i) => {
      farms.append(this.element("b", "Plot " + (i + 1)));
      this.facts(farms, plot);
      if (owner) farms.append(this.element("span", "Owner"));
      resident(farms, owner);
    });
    if (herd.species) {
      const { species, keeper, ...values } = herd;
      farms.append(this.element("b", title(species)));
      this.facts(farms, values);
      if (keeper) farms.append(this.element("span", "Keeper"));
      resident(farms, keeper);
    }
    if (Object.keys(ecology).length) {
      const catchment = section("Catchment");
      this.facts(catchment, ecology);
    }
    for (const node of box.querySelectorAll("details"))
      if (node.childElementCount === 1)
        node.append(this.element("p", "None recorded.", "muted"));
  },
};
