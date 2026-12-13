"use strict";

function renderPopulation(payload) {
  const root = document.getElementById("population");
  const sameWorld = payload?.world === root.dataset.world;
  const saved = sameWorld ? {
    id: root.dataset.resident,
    query: root.querySelector(".pop-filters input")?.value,
    filter: root.querySelector(".pop-filters select")?.value,
  } : {};
  root.replaceChildren();
  if (!payload?.people) {
    root.textContent = "Population details are available after the next checkpoint is indexed.";
    return;
  }
  const p = payload;
  root.dataset.world = p.world;
  const journeys = new Map();
  for (const move of p.moves) {
    for (const id of move.members) {
      if (!journeys.has(id)) journeys.set(id, []);
      journeys.get(id).push(move);
    }
  }
  const people = new Map(p.people.map((person) => [person.id, person]));
  const children = new Map();
  for (const person of p.people) {
    for (const parent of person.parents) {
      if (!children.has(parent)) children.set(parent, []);
      children.get(parent).push(person.id);
    }
  }
  const format = (n) => n.toLocaleString("en-US");
  const label = (word) => word.replaceAll("_", " ").replace(/^./, c => c.toUpperCase());
  const age = (person) => person.age === null ? "Age unknown" :
    person.age === 0 ? "Under 1" : "Age " + format(person.age);
  function el(tag, cls, text) {
    const item = document.createElement(tag);
    if (cls) item.className = cls;
    if (text !== undefined) item.textContent = text;
    return item;
  }
  function section(name, note) {
    const box = el("section", "panel");
    const heading = el("div", "heading");
    heading.append(el("h2", "", name), el("span", "muted", note));
    box.append(heading);
    return box;
  }
  function button(text, cls, act) {
    const control = el("button", cls, text);
    control.type = "button";
    control.onclick = act;
    return control;
  }
  function meter(value, limit, title, cls) {
    const bar = el("meter", cls);
    bar.max = Math.max(1, limit);
    bar.value = value;
    bar.setAttribute("aria-label", title);
    return bar;
  }
  const totals = el("div", "panel pop-totals");
  for (const [title, value, note] of [
    ["Living", p.living, "Day " + format(p.day)],
    ["Under 16", p.children, "Living children"],
    ["Births", p.births, "After day " + format(p.start)],
    ["Deaths", p.deaths, "All recorded"],
    ["Departures", p.moves.length, "Moving parties"],
    ["Migrants", journeys.size, "Distinct people"],
  ]) {
    const item = el("div");
    item.append(el("div", "eyebrow", title), el("strong", "", format(value)),
      el("span", "muted", note));
    totals.append(item);
  }

  const overview = el("div", "pop-overview");
  const ages = section("Age distribution", "Living residents");
  const pyramid = el("div", "pop-pyramid");
  const max = Math.max(...p.ages.flatMap(band => [band.female, band.male]));
  const key = el("div", "pop-key");
  key.append(el("span", "", "Female · " + format(p.sexes.female || 0)),
    el("span", "", "Male · " + format(p.sexes.male || 0)));
  for (const band of [...p.ages].reverse()) {
    const row = el("div", "pop-band");
    row.append(el("span", "", format(band.female)),
      meter(band.female, max, "Female aged " + band.label, "pop-left"),
      el("span", "muted", band.label),
      meter(band.male, max, "Male aged " + band.label, "pop-right"),
      el("span", "", format(band.male)));
    pyramid.append(row);
  }
  ages.append(key, pyramid);
  if (p.sexes.unknown) ages.append(el("p", "muted", "Sex unrecorded, excluded from bars · " + p.sexes.unknown));

  const deaths = section("Mortality", format(p.deaths) + " deaths");
  const victims = p.people.filter(person => !person.alive)
    .sort((a,b) => (b.died ?? -1) - (a.died ?? -1));
  const causes = el("div", "pop-causes");
  for (const [cause, count] of Object.entries(p.mortality).sort((a,b) => b[1] - a[1])) {
    const group = el("div", "pop-cause");
    group.append(el("span", "", label(cause)), meter(count, p.deaths, label(cause)), el("b", "", format(count)));
    causes.append(group);
  }
  if (!victims.length) {
    deaths.append(el("p", "muted", "No deaths recorded in this population."));
  } else {
    const lost = el("div", "pop-losses");
    for (const person of victims.slice(0, 5)) {
      const row = button("", "pop-loss", () => visit(person.id));
      row.append(el("span", "", person.name), el("span", "muted", label(person.cause)),
        el("span", "muted", person.died === null ? "Day unknown" : "Day " + format(person.died)));
      lost.append(row);
    }
    deaths.append(causes, lost, button("See all deceased ↓", "pop-link", () => {
      status.value = "deceased";
      search.value = "";
      showDirectory();
      visit(victims[0].id);
    }));
  }
  overview.append(ages, deaths);

  const families = section("Family tree", "Select a person to trace their relatives");
  const layout = el("div", "pop-family");
  const directory = el("div", "pop-directory");
  const filters = el("div", "pop-filters");
  const search = el("input");
  search.type = "search";
  search.placeholder = "Name, household or place";
  search.setAttribute("aria-label", "Search by name, household or place");
  const status = el("select");
  status.setAttribute("aria-label", "Filter people");
  for (const [value, title] of [["all","Everyone"], ["living","Living"], ["deceased","Deceased"],
    ["children","Under 16"], ["births","New births"], ["migrants","Migrants"]]) status.add(new Option(title, value));
  search.value = saved.query || "";
  status.value = saved.filter || "all";
  search.oninput = status.onchange = () => showDirectory();
  const list = el("div", "pop-list");
  const count = el("div", "muted");
  count.setAttribute("aria-live", "polite");
  filters.append(search, status);
  directory.append(filters, count, list);
  const tree = el("div", "pop-tree");
  tree.setAttribute("aria-live", "polite");
  let current;
  function showDirectory() {
    const query = search.value.trim().toLowerCase();
    const matches = p.people.filter(person => {
      if (status.value === "living" && !person.alive ||
          status.value === "deceased" && person.alive ||
          status.value === "children" && (!person.alive || person.age >= 16) ||
          status.value === "births" && person.born <= p.start ||
          status.value === "migrants" && !journeys.has(person.id)) return false;
      return [person.name, person.household, person.location].some(text => text?.toLowerCase().includes(query));
    });
    count.textContent = format(matches.length) + (matches.length === 1 ? " person" : " people");
    list.replaceChildren();
    list.scrollTop = 0;
    let offset = 0;
    const more = button("Show more", "pop-more", appendPage);
    function appendPage() {
      more.remove();
      for (const person of matches.slice(offset, offset + 50)) {
        const row = button("", "pop-person", () => visit(person.id, false));
        row.dataset.person = person.id;
        row.setAttribute("aria-pressed", String(current === person.id));
        row.append(el("b", "", person.name),
          el("span", "muted", [age(person), person.location, !person.alive && "Deceased"].filter(Boolean).join(" · ")));
        list.append(row);
      }
      offset += 50;
      if (offset < matches.length) list.append(more);
    }
    appendPage();
  }
  function relatives(title, ids) {
    const group = el("div", "pop-relatives");
    group.append(el("div", "eyebrow", title));
    const row = el("div", "pop-kin");
    for (const id of ids) {
      const kin = people.get(id);
      if (!kin) continue;
      const card = button("", "pop-relative", () => visit(id));
      card.append(el("b", "", kin.name), el("span", "muted",
        age(kin) + (kin.alive ? "" : " at death")));
      row.append(card);
    }
    if (!row.childElementCount) row.append(el("span", "muted", "None recorded"));
    group.append(row);
    return group;
  }
  function visit(id, focus = true) {
    const person = people.get(id);
    if (!person) return;
    current = root.dataset.resident = id;
    list.querySelectorAll("button[data-person]").forEach(btn =>
      btn.setAttribute("aria-pressed", String(btn.dataset.person === id)));
    const self = el("div", "pop-self");
    const name = el("h3", "", person.name);
    name.tabIndex = -1;
    const born = person.born < 0 ? "Born before the simulation" : "Born day " + format(person.born);
    const life = person.alive ? "Living" : "Died" + (person.died === null ? "" : " day " + format(person.died)) +
      " · " + label(person.cause);
    self.append(el("div", "pop-caption", [label(person.sex), age(person), life].join(" · ")),
      name, el("div", "", [person.household, person.location].filter(Boolean).join(" · ")),
      el("div", "pop-caption", born));
    tree.replaceChildren(relatives("Parents", person.parents), self, relatives("Children", children.get(id) || []));
    const siblings = new Set(person.parents.flatMap(parent => children.get(parent) || []));
    siblings.delete(id);
    if (siblings.size) tree.append(relatives("Siblings with a shared parent", siblings));
    const carers = person.caregivers.filter(carer => !person.parents.includes(carer));
    if (carers.length) tree.append(relatives("Other caregivers", carers));
    for (const move of journeys.get(id) || []) {
      const dest = move.settled ? " · Settled in " + move.settled.name + " on day " +
        format(move.settled.day) : "";
      tree.append(el("div", "pop-journey muted", "Day " + format(move.day) +
        " · Left " + (move.source || "unknown origin") + dest));
    }
    if (focus) name.focus();
    else if (window.matchMedia("(max-width: 760px)").matches && root.offsetHeight) {
      tree.scrollIntoView({block:"nearest"});
    }
  }
  layout.append(directory, tree);
  families.append(layout);
  showDirectory();
  const first = people.get(saved.id) || p.people.find(person => person.alive && children.has(person.id)) || p.people[0];
  if (first) visit(first.id, false);
  else tree.append(el("p", "muted", "No named residents in this export."));

  const movements = section("Migration", "Recorded household and displacement journeys");
  if (!p.moves.length) movements.append(el("p", "muted", "No departures recorded."));
  const routes = el("div", "pop-routes");
  function routesPage(offset) {
    for (const move of p.moves.slice(offset, offset + 30)) {
      const row = el("article", "pop-route");
      const identity = el("div");
      identity.append(el("div", "eyebrow", move.type + " · Day " + format(move.day)),
        el("h3", "", move.name), el("span", "muted", move.reason ? label(move.reason) : "Reason unrecorded"));
      const route = el("div");
      route.append(el("div", "muted", "Intended route"),
        el("b", "", (move.source || "Unknown") + " → " + (move.target || "Unknown")),
        el("div", "muted", move.settled ?
          label(move.settled.kind) + " · " + move.settled.name + " · Day " + format(move.settled.day) :
          "No later settlement recorded"));
      const members = el("div");
      members.append(el("div", "muted", format(move.count) + (move.count === 1 ? " person" : " people") +
        (move.provisions == null ? "" : " · " + format(move.provisions) + " food")));
      for (const id of move.members) {
        if (people.has(id)) members.append(button(people.get(id).name, "pop-link", () => visit(id)));
      }
      row.append(identity, route, members);
      routes.append(row);
    }
    if (p.moves.length > offset + 30) {
      const more = button("Show more journeys", "pop-more", () => {
        more.remove();
        routesPage(offset + 30);
      });
      routes.append(more);
    }
  }
  routesPage(0);
  movements.append(routes);
  root.append(totals, overview, families, movements);
}
