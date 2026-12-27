import { getJson } from "./api.js";
import { Controls } from "./controls.js";
import { comparison, explain } from "./explain.js";
import { prepareExport } from "./export.js";
import { element, scientific } from "./format.js";
import { language, setLanguage, t, translatePage } from "./i18n.js";
import { Lessons } from "./lessons.js";
import { Pane } from "./pane.js";
import { prepareShare } from "./share.js";
import { applyLink, hashOf, own, readHash, tidy } from "./state.js";

const byId = (id) => document.getElementById(id);
const PAUSE = 450;
translatePage();
const phone = window.matchMedia("(max-width: 860px)");
const app = { ...readHash(location.hash), active: 0, learning: false };
const panes = [];
const timers = [[], []];

const current = () => app.states[app.active];
const shownPanes = () => panes.slice(0, app.compare ? 2 : 1);

function addPane() {
  panes.push(
    new Pane(byId("viewports"), byId("plots"), panes.length, {
      onActivate: (chosen) => activate(panes.indexOf(chosen)),
      onChange: loaded,
      onPick: (chosen, key, value) => {
        activate(panes.indexOf(chosen));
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
  history.replaceState(null, "", `#${hashOf(app.states, app.compare)}`);
}

function load(index) {
  timers[index].forEach(clearTimeout);
  document.body.dataset.busy = "true";
  return panes[index].load(app.states[index]);
}

function edit(change) {
  change(current());
  controls.markExample(null);
  sync();
  const index = app.active;
  const pane = panes[index];
  document.body.dataset.busy = "true";
  pane.box.dataset.busy = "true";
  pane.present(app.states[index]);
  timers[index].forEach(clearTimeout);
  timers[index] = [setTimeout(() => pane.loadStack(app.states[index]), 40), setTimeout(() => load(index), PAUSE)];
}

function relook(change) {
  change(current());
  if (app.compare) Object.assign(app.states[1 - app.active].view, current().view);
  sync();
  shownPanes().forEach((pane, index) => pane.present(app.states[index]));
}

function loaded() {
  describe();
  if (shownPanes().every((pane) => pane.box.dataset.busy === "false")) document.body.dataset.busy = "false";
}

function describe() {
  const pane = panes[app.active];
  if (!pane?.state) return;
  controls.sync();
  const field = pane.box.dataset.busy === "false" ? pane.field : null;
  explain(byId("explanation"), { state: pane.state, field, stack: pane.stack }, () => showAccuracy("limits"));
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
  const { palette, outline, moving } = app.states[0].view;
  Object.assign(app, saved, { active: 0 });
  Object.assign(app.states[0].view, { palette, outline, moving });
  if (app.compare && panes.length < 2) addPane();
  controls.markExample(link);
  sync();
  return Promise.all(shownPanes().map((_, index) => load(index)));
}

function openInActive(link) {
  applyLink(current(), link);
  controls.markExample(link);
  sync();
  return load(app.active);
}

function showTab(name) {
  document.body.dataset.tab = name;
  for (const button of document.querySelectorAll("#tabs button")) button.setAttribute("aria-selected", button.dataset.tab === name);
}

function setLearning(on) {
  app.learning = on;
  document.body.dataset.learning = on;
  byId("learn").setAttribute("aria-pressed", on);
  if (!on) return;
  showTab("explain");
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
  message(t("Measuring now. It takes from half a minute to a minute."));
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
  shownPanes().forEach((_, index) => load(index));
});
byId("sides").addEventListener("click", (event) => {
  const button = event.target.closest("button");
  if (button) activate(Number(button.dataset.side));
});
byId("language").value = language;
byId("language").addEventListener("change", (event) => setLanguage(event.target.value));
byId("learn").addEventListener("click", () => setLearning(!app.learning));
byId("tabs").addEventListener("click", (event) => {
  const button = event.target.closest("button");
  if (button) showTab(button.dataset.tab);
});
for (const button of document.querySelectorAll("dialog .close")) button.addEventListener("click", () => button.closest("dialog").close());
for (const dialog of document.querySelectorAll("dialog")) {
  dialog.addEventListener("click", (event) => {
    if (event.target === dialog) dialog.close();
  });
}
byId("accuracy").addEventListener("click", () => showAccuracy("checks"));
prepareShare(() => hashOf(app.states, app.compare));
prepareExport(() => ({ pane: panes[app.active], state: current() }));

window.addEventListener("hashchange", () => {
  Object.assign(app, readHash(location.hash), { active: 0 });
  if (app.compare && panes.length < 2) addPane();
  sync();
  shownPanes().forEach((_, index) => load(index));
});

addPane();
if (app.compare) addPane();
showTab(phone.matches ? "explain" : "controls");
sync();
shownPanes().forEach((_, index) => load(index));
