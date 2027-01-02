import { getJson } from "./api.js";
import { Controls } from "./controls.js";
import { comparison, explain } from "./explain.js";
import { prepareExport } from "./export.js";
import { element, scientific } from "./format.js";
import { language, setLanguage, t, translatePage } from "./i18n.js";
import { calm, insulators } from "./boot.js";
import { Lessons } from "./lessons.js";
import { Pane } from "./pane.js";
import { prepareShare } from "./share.js";
import { applyLink, hashOf, own, readHash, showsWaves, tidy } from "./state.js";

const byId = (id) => document.getElementById(id);
const PAUSE = 120;
translatePage();
const phone = window.matchMedia("(max-width: 860px)");
const PLACE = "light-lab-place";
const MENU = "light-lab-menu";
const app = { ...readHash(location.hash), active: 0, learning: false };
const panes = [];
const timers = [null, null];

const current = () => app.states[app.active];
const shownPanes = () => panes.slice(0, app.compare ? 2 : 1);

function addPane() {
  panes.push(
    new Pane(byId("viewports"), byId("plots"), panes.length, {
      onActivate: (chosen) => activate(panes.indexOf(chosen)),
      onChange: loaded,
      onPieces: (pieces) => edit((state) => (state.bench.pieces = pieces)),
      onSelect: () => {
        panes.forEach((pane) => pane.wake());
        controls.sync();
      },
      onPlay: () => play(),
      onPick: (chosen, key, value) => {
        activate(panes.indexOf(chosen));
        if (key === "equivalent") {
          edit(({ chip }) => (chip.thickness = Math.max(0.3, Math.round((20 * value * insulators.get(chip.insulator).permittivity) / insulators.get("sio2").permittivity) / 20)));
          return;
        }
        const digits = key === "angle" ? 10 : 1;
        edit((state) => (own(state)[key] = Math.round(value * digits) / digits));
      },
    }),
  );
}

function activate(index) {
  if (!app.compare || index === app.active) return;
  app.active = index;
  sync();
  describe();
}

function sync() {
  app.states.forEach(tidy);
  const state = current();
  document.body.dataset.mode = state.mode;
  document.body.dataset.compare = app.compare;
  for (const button of document.querySelectorAll(".modes button")) button.setAttribute("aria-pressed", button.dataset.mode === state.mode);
  byId("compare").setAttribute("aria-pressed", app.compare);
  for (const button of document.querySelectorAll("#sides button")) button.setAttribute("aria-pressed", Number(button.dataset.side) === app.active);
  panes.forEach((pane, index) => {
    const visible = index === 0 || app.compare;
    pane.box.hidden = pane.plots.hidden = !visible;
    pane.box.classList.toggle("active", app.compare && index === app.active);
  });
  controls.sync();
  syncDeck(state);
  history.replaceState(null, "", `#${hashOf(app.states, app.compare)}`);
}

function syncDeck({ view }) {
  const shown = shownPanes();
  const computing = shown.some((pane) => pane.computing);
  const waiting = shown.some((pane) => pane.state && pane.idle);
  byId("pause").textContent = computing ? t("Stop") : !waiting && view.moving ? t("Pause") : t("Play");
  byId("restart").disabled = computing || waiting;
  byId("speed").value = view.speed;
  byId("speed-value").textContent = `× ${view.speed}`;
}

function setMoving(moving) {
  if (current().view.moving !== moving) relook((state) => (state.view.moving = moving));
}

async function play() {
  const shown = shownPanes();
  if (shown.some((pane) => pane.computing)) {
    shown.forEach((pane) => pane.halt());
    shown.forEach((pane) => pane.finish());
    return;
  }
  const waiting = shown.filter((pane) => pane.idle);
  if (!waiting.length) {
    setMoving(!current().view.moving);
    return;
  }
  setMoving(!calm);
  await Promise.all(waiting.map((pane) => pane.start()));
}

function openPane(index) {
  clearTimeout(timers[index]);
  return panes[index].open(app.states[index]);
}

function edit(change) {
  const { mode } = current();
  change(current());
  controls.markExample(null);
  sync();
  const index = app.active;
  const pane = panes[index];
  clearTimeout(timers[index]);
  if (current().mode !== mode) {
    pane.open(app.states[index]);
    return;
  }
  pane.present(app.states[index]);
  if (pane.special) pane.quick(app.states[index]);
  timers[index] = setTimeout(() => pane.change(app.states[index]), PAUSE);
}

function relook(change) {
  change(current());
  if (app.compare) Object.assign(app.states[1 - app.active].view, current().view);
  sync();
  shownPanes().forEach((pane, index) => pane.present(app.states[index]));
}

function loaded() {
  describe();
  syncDeck(current());
  document.body.dataset.busy = shownPanes().some((pane) => pane.computing);
}

function describe() {
  const pane = panes[app.active];
  if (!pane?.state) return;
  controls.sync();
  const field = showsWaves(pane.state) && pane.fresh ? pane.field : null;
  explain(byId("explanation"), { state: pane.state, field, stack: pane.stack, rays: pane.bench.data, chip: pane.live ? pane.chip : { data: null } }, () => showAccuracy("limits"));
  byId("versus").hidden = !app.compare;
  if (app.compare) comparison(byId("versus-table"), panes);
}

function setCompare(on) {
  if (on && !app.compare) applyLink(app.states[1], hashOf([app.states[0]], false));
  if (!on && app.active === 1) applyLink(app.states[0], hashOf([app.states[1]], false));
  app.compare = on;
  if (on && panes.length < 2) addPane();
  app.active = on ? 1 : 0;
}

function openAll(link) {
  const saved = readHash(link);
  const { palette, outline, moving, speed } = app.states[0].view;
  Object.assign(app, saved, { active: 0 });
  Object.assign(app.states[0].view, { palette, outline, moving, speed });
  if (app.compare && panes.length < 2) addPane();
  controls.markExample(link);
  sync();
  return Promise.all(shownPanes().map((_, index) => openPane(index)));
}

function openInActive(link) {
  applyLink(current(), link);
  controls.markExample(link);
  sync();
  return openPane(app.active);
}

function showPage(name) {
  document.body.dataset.page = name;
  for (const button of document.querySelectorAll(".pages button")) button.setAttribute("aria-selected", button.dataset.page === name);
}

function keepPlace() {
  const place = { page: document.body.dataset.page, running: shownPanes().every((pane) => !pane.idle && !pane.computing) };
  try {
    sessionStorage.setItem(PLACE, JSON.stringify(place));
  } catch {
    return;
  }
}

function takePlace() {
  try {
    const place = JSON.parse(sessionStorage.getItem(PLACE));
    sessionStorage.removeItem(PLACE);
    return place ?? {};
  } catch {
    return {};
  }
}

function setMenu(open, keep = true) {
  document.body.dataset.menu = open ? "open" : "closed";
  byId("menu").setAttribute("aria-expanded", open);
  if (!keep) return;
  try {
    localStorage.setItem(MENU, open ? "open" : "closed");
  } catch {
    return;
  }
}

function menuWanted() {
  if (phone.matches) return false;
  try {
    return localStorage.getItem(MENU) !== "closed";
  } catch {
    return true;
  }
}

function setLearning(on) {
  app.learning = on;
  document.body.dataset.learning = on;
  byId("learn").setAttribute("aria-pressed", on);
  if (!on) {
    setMenu(menuWanted(), false);
    return;
  }
  showPage("simulation");
  setMenu(false, false);
  lessons.start(0);
}

async function showAccuracy(part) {
  byId("accuracy-dialog").showModal();
  if (part === "limits") {
    byId("limits").scrollIntoView();
    return;
  }
  const body = byId("checks").querySelector("tbody");
  if (body.dataset.ready) return;
  const message = (text) => {
    const cell = element("td", text);
    cell.colSpan = 5;
    const row = element("tr");
    row.append(cell);
    body.replaceChildren(row);
  };
  message(t("Measuring now. It takes a few seconds."));
  try {
    const checks = await getJson("api/validation");
    body.dataset.ready = "true";
    body.replaceChildren(
      ...checks.map(({ group, name, error, limit, passes }) => {
        const row = element("tr");
        const cells = [t(group), t(name), scientific(error), scientific(limit), passes ? t("Pass") : t("Fail")];
        row.append(...cells.map((text) => element("td", text)));
        return row;
      }),
    );
  } catch (error) {
    message(error.message);
  }
}

const controls = new Controls({
  getState: current,
  getStack: () => panes[app.active]?.stack,
  getBench: () => panes[app.active]?.bench,
  edit,
  relook,
  openLink: openInActive,
});
const lessons = new Lessons(byId("lesson"), { open: openAll, close: () => setLearning(false) });

document.querySelector(".modes").addEventListener("click", (event) => {
  const button = event.target.closest("button");
  if (button) edit((state) => (state.mode = button.dataset.mode));
});
byId("compare").addEventListener("click", () => {
  setCompare(!app.compare);
  sync();
  shownPanes().forEach((_, index) => openPane(index));
});
byId("sides").addEventListener("click", (event) => {
  const button = event.target.closest("button");
  if (button) activate(Number(button.dataset.side));
});
for (const button of document.querySelectorAll("#language button")) {
  button.setAttribute("aria-pressed", button.dataset.language === language);
  button.addEventListener("click", () => {
    keepPlace();
    setLanguage(button.dataset.language);
  });
}
byId("learn").addEventListener("click", () => setLearning(!app.learning));
document.querySelector(".pages").addEventListener("click", (event) => {
  const button = event.target.closest("button");
  if (button) showPage(button.dataset.page);
});
byId("menu").addEventListener("click", () => {
  const closed = document.body.dataset.menu === "closed" || document.body.dataset.page === "information";
  showPage("simulation");
  setMenu(closed);
});
byId("pause").addEventListener("click", play);
byId("restart").addEventListener("click", () => {
  shownPanes().forEach((pane) => pane.restart());
  if (!current().view.moving) relook((state) => (state.view.moving = true));
});
byId("speed").addEventListener("input", (event) => relook((state) => (state.view.speed = event.target.valueAsNumber)));
for (const button of document.querySelectorAll("dialog .close")) button.addEventListener("click", () => button.closest("dialog").close());
for (const dialog of document.querySelectorAll("dialog")) {
  dialog.addEventListener("click", (event) => {
    if (event.target === dialog) dialog.close();
  });
}
byId("accuracy").addEventListener("click", () => showAccuracy("checks"));
prepareShare(() => hashOf(app.states, app.compare));
prepareExport(() => ({ pane: panes[app.active], state: current(), parameters: controls.parameters() }));

window.addEventListener("hashchange", () => {
  Object.assign(app, readHash(location.hash), { active: 0 });
  if (app.compare && panes.length < 2) addPane();
  sync();
  shownPanes().forEach((_, index) => openPane(index));
});

addPane();
if (app.compare) addPane();
const place = takePlace();
showPage(place.page ?? "simulation");
setMenu(menuWanted(), false);
sync();
Promise.all(shownPanes().map((_, index) => openPane(index))).then(() => place.running && play());
