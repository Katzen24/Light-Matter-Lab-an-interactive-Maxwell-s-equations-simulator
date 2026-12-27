import { choices, defaults, examples, materials, mostFilms, ranges } from "./boot.js";
import { colourName } from "./data.js";
import { button, element } from "./format.js";
import { t } from "./i18n.js";
import { own, readFilms, writeFilms } from "./state.js";

const byId = (id) => document.getElementById(id);
const clamp = (value, low, high) => Math.min(high, Math.max(low, value));

export class Controls {
  constructor({ getState, getStack, edit, relook, openLink }) {
    Object.assign(this, { getState, getStack, edit, relook });
    this.fillMaterials();
    this.bound = [...document.querySelectorAll("[data-bind]")].map((node) => this.bind(node));
    this.fillExamples(openLink);
    byId("add-film").addEventListener("click", () => {
      this.changeFilms((films) => films.push({ key: "mgf2", nm: 115 }));
    });
    byId("repeat-films").addEventListener("click", () => this.changeFilms((films) => films.push(...structuredClone(films))));
  }

  fillMaterials() {
    for (const select of document.querySelectorAll("select[data-materials]")) {
      const [group, key] = select.dataset.bind.split(".");
      select.append(...choices[group][key].map((name) => new Option(materials.get(name).name, name)));
    }
  }

  bind(node) {
    const [group, key] = node.dataset.bind.split(".");
    const set = (value) => (group === "view" ? this.relook : this.edit)((state) => (state[group][key] = value));
    if (node.matches(".slider")) return { group, key, sync: this.bindSlider(node, group, key, set) };
    if (node.matches(".segmented")) {
      node.addEventListener("click", (event) => {
        const chosen = event.target.closest("button");
        if (chosen) set(chosen.dataset.value);
      });
      const sync = (value) => [...node.children].forEach((child) => child.setAttribute("aria-pressed", child.dataset.value === String(value)));
      return { group, key, sync };
    }
    if (node.type === "checkbox") {
      node.addEventListener("change", () => set(node.checked));
      return { group, key, sync: (value) => (node.checked = value) };
    }
    node.addEventListener("change", () => set(node.value));
    return { group, key, sync: (value) => (node.value = value) };
  }

  bindSlider(node, group, key, set) {
    const [range, box] = node.querySelectorAll("input");
    const [low, high] = ranges[group === "view" ? "look" : group][key];
    const reach = Number(node.dataset.reach || high);
    const step = node.dataset.step || (Number.isInteger(defaults[group][key]) ? 1 : 0.1);
    for (const input of [range, box]) Object.assign(input, { min: low, max: high, step });
    range.max = reach;
    range.addEventListener("input", () => set(range.valueAsNumber));
    box.addEventListener("change", () => {
      if (Number.isFinite(box.valueAsNumber)) set(clamp(box.valueAsNumber, low, high));
      this.sync();
    });
    return (value) => {
      range.max = Math.max(reach, value);
      range.value = value;
      if (document.activeElement !== box) box.value = value;
    };
  }

  fillExamples(openLink) {
    for (const { key, title, note, link } of examples) {
      const picture = element("img");
      Object.assign(picture, { src: `static/examples/${key}.png`, alt: "", loading: "lazy", width: 88, height: 66 });
      const card = button(undefined, () => openLink(link), "example");
      card.title = note;
      card.dataset.link = link;
      card.append(picture, element("span", title));
      document.querySelector(`.examples[data-mode="${new URLSearchParams(link).get("mode")}"]`).append(card);
    }
  }

  changeFilms(change) {
    const films = readFilms(this.getState().layers.films);
    change(films);
    this.edit((state) => (state.layers.films = writeFilms(films.slice(0, mostFilms))));
  }

  filmRow(film, at, indices) {
    const row = element("li");
    const select = element("select");
    select.setAttribute("aria-label", t("Material of film {n}", { n: at + 1 }));
    select.append(...choices.layers.exit.map((name) => new Option(materials.get(name).name, name)));
    select.value = film.key;
    select.addEventListener("change", () => this.changeFilms((films) => (films[at].key = select.value)));
    const box = element("input");
    Object.assign(box, { type: "number", min: 1, max: 5000, step: 1, value: film.nm });
    box.setAttribute("aria-label", t("Thickness of film {n}, nm", { n: at + 1 }));
    box.addEventListener("change", () => {
      if (box.valueAsNumber > 0) this.changeFilms((films) => (films[at].nm = box.valueAsNumber));
    });
    const quarter = button("λ/4", () => {
      const nm = this.getState().layers.wavelength / (4 * indices[at][0]);
      this.changeFilms((films) => (films[at].nm = Math.round(10 * nm) / 10));
    });
    quarter.title = t("Make it a quarter of a wave thick");
    quarter.disabled = !indices?.[at] || indices[at][1] > 0.1;
    const remove = button("×", () => this.changeFilms((films) => films.splice(at, 1)));
    remove.setAttribute("aria-label", t("Remove film {n}", { n: at + 1 }));
    row.append(select, box, quarter, remove);
    return row;
  }

  syncFilms(state) {
    const films = readFilms(state.layers.films);
    const indices = this.getStack()?.facts.film_indices;
    const list = byId("films");
    if (list.contains(document.activeElement) && document.activeElement.matches("input")) document.activeElement.blur();
    list.replaceChildren(...films.map((film, at) => this.filmRow(film, at, indices?.length === films.length ? indices : null)));
    byId("no-films").hidden = films.length > 0;
    byId("add-film").disabled = films.length >= mostFilms;
    byId("repeat-films").disabled = films.length === 0 || 2 * films.length > mostFilms;
  }

  sync() {
    const state = this.getState();
    for (const { group, key, sync } of this.bound) sync(state[group][key]);
    for (const node of document.querySelectorAll("[data-when]")) {
      const [path, wanted] = node.dataset.when.split("=");
      const [group, key] = path.split(".");
      node.hidden = !wanted.split("|").includes(String(state[group][key]));
    }
    for (const node of document.querySelectorAll(".colour-name")) node.textContent = colourName(state[node.dataset.group].wavelength);
    byId("spacing-row").hidden = own(state).count === 1;
    this.syncFilms(state);
  }

  markExample(link) {
    for (const card of document.querySelectorAll(".example")) card.classList.toggle("current", card.dataset.link === link);
  }
}
