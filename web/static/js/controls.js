import { chips, choices, examples, insulators, isWhole, materials, mostFilms, mostPieces, ranges } from "./boot.js";
import { addPiece, fitPiece, isLens, pieceName, placePiece } from "./bench.js";
import { colourName } from "./data.js";
import { button, element } from "./format.js";
import { t } from "./i18n.js";
import { own, readFilms, readPieces, writeFilms, writePieces } from "./state.js";

const byId = (id) => document.getElementById(id);
const clamp = (value, low, high) => Math.min(high, Math.max(low, value));

export class Controls {
  constructor({ getState, getStack, getBench, edit, relook, openLink }) {
    Object.assign(this, { getState, getStack, getBench, edit, relook });
    this.fillMaterials();
    this.bound = [...document.querySelectorAll("[data-bind]")].map((node) => this.bind(node));
    this.fillExamples(openLink);
    byId("add-pieces").addEventListener("click", (event) => {
      const chosen = event.target.closest("button");
      if (!chosen) return;
      const pieces = addPiece(readPieces(this.getState().bench.pieces), chosen.dataset.kind);
      this.getBench().selected = pieces.length - 1;
      this.edit((state) => (state.bench.pieces = writePieces(pieces)));
    });
    byId("chips").append(
      ...chips.map((chip) => {
        const choice = button(chip.node, () => {
          const { insulator, thickness, voltage, gate } = chip;
          this.edit((state) => Object.assign(state.chip, { insulator, thickness, voltage, gate }));
        });
        choice.dataset.node = chip.node;
        choice.title = `${chip.year}. ${chip.source}`;
        return choice;
      }),
    );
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
    for (const select of document.querySelectorAll("select[data-insulators]")) {
      select.append(...[...insulators.values()].map(({ key, name }) => new Option(name, key)));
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
    const step = node.dataset.step || (isWhole(group, key) ? 1 : 0.1);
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

  changePiece(at, change) {
    const pieces = readPieces(this.getState().bench.pieces);
    if (!pieces[at]) return;
    change(pieces);
    this.edit((state) => (state.bench.pieces = writePieces(pieces)));
  }

  pieceSlider(label, at, key, [low, high], step) {
    const row = element("div", undefined, "slider");
    const [range, box] = ["range", "number"].map((type) => {
      const input = element("input");
      Object.assign(input, { type, min: low, max: high, step });
      input.setAttribute("aria-label", label);
      return input;
    });
    const set = (value) => {
      if (Number.isFinite(value)) this.changePiece(at, (pieces) => (pieces[at] = placePiece({ ...pieces[at], [key]: value })));
    };
    range.addEventListener("input", () => set(range.valueAsNumber));
    box.addEventListener("change", () => set(box.valueAsNumber));
    row.append(element("span", label, "name"), range, box);
    const sync = (piece) => {
      range.value = piece[key];
      if (document.activeElement !== box) box.value = piece[key];
    };
    return { row, sync };
  }

  buildEditor(at, piece) {
    const select = element("select");
    select.append(...choices.bench.piece_material.map((name) => new Option(materials.get(name).name, name)));
    select.addEventListener("change", () => this.changePiece(at, (pieces) => (pieces[at].key = select.value)));
    const field = element("label", t("Material"), "field");
    field.append(select);
    const lens = isLens(piece.kind);
    const lowest = lens ? fitPiece({ ...piece, form: 0 }).form : 0;
    const [label, reach, step] = lens ? [t("Radius of its faces, µm"), [lowest, 60], 0.1] : piece.kind === "prism" ? [t("Angle at its tip, degrees"), [10, 90], 1] : [t("Thickness, µm"), [0.3, 10], 0.1];
    const sliders = [
      this.pieceSlider(t("Place along the bench, µm"), at, "x", [1, 35], 0.1),
      this.pieceSlider(t("Height on the bench, µm"), at, "y", [-9, 9], 0.1),
      this.pieceSlider(t("Size, µm"), at, "height", [2, 18], 0.5),
      this.pieceSlider(label, at, "form", reach, step),
      this.pieceSlider(t("Turn, degrees"), at, "tilt", [-90, 90], 1),
    ];
    byId("piece-editor").replaceChildren(element("h3", pieceName(piece.kind)), field, ...sliders.map(({ row }) => row));
    this.syncEditor = (now) => {
      select.value = now.key;
      sliders.forEach(({ sync }) => sync(now));
    };
  }

  syncPieces(state) {
    const pieces = readPieces(state.bench.pieces);
    const bench = this.getBench();
    if (!bench) return;
    byId("pieces").replaceChildren(
      ...pieces.map((piece, at) => {
        const row = element("li");
        const name = button(`${at + 1}. ${pieceName(piece.kind)}`, () => {
          bench.select(at === bench.selected ? -1 : at);
        });
        name.setAttribute("aria-pressed", at === bench.selected);
        name.append(element("small", materials.get(piece.key).name));
        const remove = button("×", () => {
          bench.selected = Math.min(bench.selected, pieces.length - 2);
          this.changePiece(at, (all) => all.splice(at, 1));
        });
        remove.setAttribute("aria-label", t("Remove piece {n}", { n: at + 1 }));
        row.append(name, remove);
        return row;
      }),
    );
    byId("no-pieces").hidden = pieces.length > 0;
    for (const add of byId("add-pieces").children) add.disabled = pieces.length >= mostPieces;
    const chosen = pieces[bench.selected];
    const wanted = chosen ? `${bench.selected}:${chosen.kind}:${chosen.height}` : "";
    if (wanted !== this.editing) {
      const inside = byId("piece-editor").contains(document.activeElement);
      if (chosen && !(inside && this.editing?.split(":")[0] === String(bench.selected) && this.editing.split(":")[1] === chosen.kind)) {
        this.buildEditor(bench.selected, chosen);
        this.editing = wanted;
      } else if (!chosen) {
        byId("piece-editor").replaceChildren();
        this.editing = wanted;
      }
    }
    if (chosen) this.syncEditor(chosen);
  }

  syncChip({ chip }) {
    for (const choice of byId("chips").children) {
      const { insulator, thickness, voltage, gate } = chips.find(({ node }) => node === choice.dataset.node);
      const same = insulator === chip.insulator && thickness === chip.thickness && voltage === chip.voltage && gate === chip.gate;
      choice.setAttribute("aria-pressed", same);
    }
    const { permittivity } = insulators.get(chip.insulator);
    const equal = (chip.thickness * insulators.get("sio2").permittivity) / permittivity;
    byId("atoms").textContent =
      chip.insulator === "sio2" ? t("A silicon atom measures 0.26 nm: this is about {n} atoms.", { n: Math.max(1, Math.round(chip.thickness / 0.26)) }) : t("It controls the channel like {nm} nm of SiO₂.", { nm: equal.toFixed(2) });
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
    for (const node of document.querySelectorAll("[data-not]")) node.hidden = node.dataset.not === state.mode;
    byId("spacing-row").hidden = own(state).count === 1;
    this.syncFilms(state);
    this.syncPieces(state);
    this.syncChip(state);
  }

  parameters() {
    const { mode } = this.getState();
    const found = [];
    for (const node of document.querySelectorAll(`#drawer [data-for="${mode}"] [data-bind]`)) {
      if (node.closest("[hidden]")) continue;
      const title = node.closest(".fold").querySelector("summary").textContent;
      if (node.matches(".slider")) found.push([node.querySelector(".name").textContent, node.querySelectorAll("input")[1].value]);
      else if (node.matches(".segmented")) found.push([title, node.querySelector('[aria-pressed="true"]')?.textContent ?? ""]);
      else if (node.type === "checkbox") found.push([node.parentElement.textContent.trim(), node.checked ? t("Yes") : t("No")]);
      else found.push([node.parentElement.firstChild.textContent, node.selectedOptions[0]?.textContent ?? ""]);
    }
    return found;
  }

  markExample(link) {
    for (const card of document.querySelectorAll(".example")) card.classList.toggle("current", card.dataset.link === link);
  }
}
