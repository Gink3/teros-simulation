"use strict";

function renderEconomy(payload) {
  const root = document.getElementById("economy");
  const data = payload?.economy ?? payload;
  if (!data?.routes) {
    root.textContent = "Reimport this checkpoint to see economic records.";
    return;
  }
  function element(tag, text, css) {
    const el = document.createElement(tag);
    if (text != null) el.textContent = text;
    if (css) el.className = css;
    return el;
  }
  const fmt = (n) => n == null ? "—" : n.toLocaleString("en-US");
  const names = new Map(data.sites.map((s) => [s.id, s.name]));
  const name = (id) => names.get(id) || id;
  const filter = element("select");
  filter.setAttribute("aria-label", "Economic activity by settlement");
  filter.add(new Option("All settlements", ""));
  for (const s of data.sites) filter.add(new Option(s.name, s.id));
  const previous = root.querySelector("select")?.value;
  if (names.has(previous)) filter.value = previous;
  const header = element("div", null, "heading");
  header.append(element("h2", "Food accounts · Days " + fmt(data.start) + "–" + fmt(data.day)), filter);
  const body = element("div", null, "eco-body");
  root.replaceChildren(header, body);

  function panel(title, note, headings, rows, empty) {
    const box = element("section", null, "panel");
    box.append(element("h2", title), element("p", rows.length ? note : empty));
    if (rows.length) {
      const scroll = element("div", null, "eco-scroll");
      const table = element("table");
      table.setAttribute("aria-label", title);
      const head = table.createTHead().insertRow();
      for (const text of headings) head.append(element("th", text));
      const records = table.createTBody();
      for (const row of rows) {
        const tr = records.insertRow();
        for (const value of row) {
          const td = tr.insertCell();
          if (value instanceof Node) td.append(value);
          else td.textContent = fmt(value);
        }
      }
      scroll.append(table);
      box.append(scroll);
    }
    body.append(box);
  }

  function cover(days) {
    if (days == null) return null;
    const wrap = element("span", fmt(days) + " d", days < 7 ? "eco-risk" : "");
    const meter = element("meter");
    meter.max = 30;
    meter.value = Math.min(days, 30);
    meter.setAttribute("aria-hidden", "true");
    wrap.prepend(meter);
    return wrap;
  }

  function endpoint(id) {
    if (!names.has(id)) return id;
    const button = element("button", name(id));
    button.setAttribute("aria-label", "Filter by " + name(id));
    button.onclick = () => {
      filter.value = id;
      draw();
      filter.focus();
    };
    return button;
  }

  function routeLabel(route) {
    const label = element("span", null, "eco-route");
    label.append(endpoint(route.origin), " → ", endpoint(route.destination));
    return label;
  }

  function draw() {
    const id = filter.value;
    const sites = data.sites.filter((s) => !id || s.id === id);
    const routes = data.routes.filter((r) => !id || r.origin === id || r.destination === id);
    const orders = data.orders.filter((o) => !id || o.site === id);
    const stats = element("div", null, "eco-stats");
    for (const [key, label] of [
      ["harvested", "Meals produced"],
      ["consumed", "Meals eaten"],
      ["spoiled", "Meals spoiled"],
      ["missed", "Missed meals"],
    ]) {
      const values = sites.map((s) => s[key]).filter((v) => v != null);
      const total = values.length ? values.reduce((a, b) => a + b, 0) : null;
      const stat = element("div", null, "stat");
      stat.append(element("label", label), element("strong", fmt(total),
        key === "missed" && total > 0 ? "eco-risk" : ""));
      if (values.length < sites.length) stat.append(element("small",
        "From " + values.length + " of " + sites.length + " sites"));
      stats.append(stat);
    }
    body.replaceChildren(stats);
    panel("Settlement reserves",
      "Cover assumes one meal per resident per day. Bars show up to 30 days. Missed meals use recorded daily demand. A dash indicates unavailable data.",
      ["Settlement", "Residents", "Cover", "Missed", "Opening", "Produced", "Received", "Eaten", "Spoiled", "Sent", "Stored"],
      sites.map((s) => [endpoint(s.id), s.population, cover(s.cover),
        s.missed ? element("b", fmt(s.missed), "eco-risk") : s.missed,
        s.opening_reserve, s.harvested, s.received, s.consumed, s.spoiled, s.transferred, s.stocks]),
      "No settlements have formed yet.");
    panel("Fields and herds",
      "Cumulative meals from recorded plots and herds. Collections move animal products into settlement reserves.",
      ["Settlement", "Field harvest", "Animal products", "Collected"],
      sites.filter((s) => s.crops || s.produced || s.collected)
        .map((s) => [s.name, s.crops, s.produced, s.collected]),
      "No field harvest or livestock products recorded.");
    panel("Trade network",
      "Retained caravan journeys by direction. Delivered meals exclude cargo still travelling, consumed, spoiled or returned.",
      ["Trade route", "Trips", "Active", "Loaded", "Spoiled", "Delivered", "Coins earned"],
      routes.map((r) => [routeLabel(r),
        r.trips, r.active, r.loaded, r.lost, r.delivered, r.earned]),
      "No caravan journeys recorded. Roads alone do not indicate trade.");
    panel("Food orders",
      "Retained bids, with open orders first. Only open bids count toward outstanding demand.",
      ["Buyer site", "Day", "Status", "Requested", "Delivered", "Outstanding", "Bid per meal", "Escrow"],
      orders.map((o) => [endpoint(o.site), o.issued_day, o.status, o.quantity, o.delivered,
        o.status === "open" ? o.remaining : 0, o.bid, o.escrow]),
      "No food orders recorded.");
  }
  filter.onchange = draw;
  draw();
}
