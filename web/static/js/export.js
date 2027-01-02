import { getBlob, postBlob } from "./api.js";
import { materials } from "./boot.js";
import { pieceName } from "./bench.js";
import { describeRow, viewTitle } from "./data.js";
import { t } from "./i18n.js";
import { hashOf, own, readFilms, readPieces, sceneOf, viewParams } from "./state.js";

const byId = (id) => document.getElementById(id);

function download(blob, name) {
  const link = document.createElement("a");
  link.href = URL.createObjectURL(blob);
  link.download = name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 1000);
}

const fileName = (state) =>
  viewTitle(state)
    .toLowerCase()
    .normalize("NFKD")
    .replace(/[\u0300-\u036f]/g, "")
    .replace(/[^a-z0-9-]+/g, "-")
    .replace(/^-|-$/g, "");

function pictureOf(pane) {
  const full = pane.image();
  const scale = Math.min(1, 2000 / full.width);
  const page = document.createElement("canvas");
  Object.assign(page, { width: Math.round(full.width * scale), height: Math.round(full.height * scale) });
  page.getContext("2d").drawImage(full, 0, 0, page.width, page.height);
  return page.toDataURL("image/png");
}

function reportOf({ pane, state, parameters }) {
  const sections = [{ title: t("Parameters"), rows: parameters }];
  if (state.mode === "bench") {
    const heads = [t("Piece"), t("Material"), t("Place"), t("Size, µm"), t("Radius, angle or thickness"), t("Turn, degrees")];
    const pieces = readPieces(own(state).pieces).map((piece, n) => [`${n + 1}. ${pieceName(piece.kind)}`, materials.get(piece.key).name, `${piece.x}, ${piece.y} µm`, `${piece.height}`, `${piece.form}`, `${piece.tilt}`]);
    sections.push({ title: t("The pieces, in order"), rows: [heads, ...pieces] });
  }
  if (sceneOf(state) === "layers") {
    sections.push({ title: t("Films"), rows: readFilms(own(state).films).map(({ key, nm }) => [materials.get(key).name, `${nm} nm`]) });
  }
  const page = byId("explanation");
  const words = [...page.querySelectorAll(":scope > p")].map((node) => plain(node));
  sections.push({ title: t("What it shows"), text: words });
  if (pane.fresh && !pane.special) {
    const rows = pane.field.meta.rows.map((row) => describeRow(state, row));
    sections.push({ title: t("Theory and simulation"), rows: [["", t("Formula"), t("Exact"), t("Simulation")], ...rows.map(({ label, ideal, exact, simulated }) => [label, ideal, exact, simulated])] });
  }
  for (const part of page.querySelectorAll("section")) {
    const title = part.querySelector("h3").textContent;
    const table = part.querySelector("table");
    const list = [...part.querySelectorAll("dl.facts > div")];
    const items = [...part.querySelectorAll(".sources li")];
    const hints = [...part.querySelectorAll(".hint")].filter((node) => !node.querySelector(".katex")).map((node) => plain(node));
    if (table && pane.special) sections.push({ title, rows: [...table.rows].map((row) => [...row.cells].map((cell) => cell.textContent)), text: hints });
    else if (list.length) sections.push({ title, rows: list.map((box) => [box.querySelector("dt").textContent, spaced(box.querySelector("dd"), ", ")]) });
    else if (items.length) sections.push({ title, text: items.map((item) => spaced(item)) });
  }
  sections.push({ title: t("To open this view again"), text: [`${location.origin}/#${hashOf([state], false)}`] });
  return { title: viewTitle(state), warning: t("A teaching model. Not for designing real lenses or chips."), picture: pictureOf(pane), sections: sections.filter(({ rows, text }) => rows?.length || text?.length).slice(0, 14) };
}

const spaced = (node, separator = ". ") => [...node.childNodes].map((part) => part.textContent.trim()).filter(Boolean).join(separator);

function plain(node) {
  const copy = node.cloneNode(true);
  for (const formula of copy.querySelectorAll(".tex")) formula.replaceWith(formula.querySelector("annotation")?.textContent ?? "");
  return copy.textContent;
}

export function prepareExport(getView) {
  const dialog = byId("export-dialog");
  const problem = byId("export-problem");
  byId("export").addEventListener("click", () => {
    problem.textContent = "";
    byId("export-image").disabled = byId("export-report").disabled = !getView().pane.ready;
    dialog.showModal();
  });
  byId("export-image").addEventListener("click", () => {
    const { pane, state } = getView();
    pane.image().toBlob((blob) => download(blob, `${fileName(state)}.png`));
  });
  byId("export-report").addEventListener("click", async (event) => {
    const button = event.currentTarget;
    const view = getView();
    button.disabled = true;
    problem.textContent = "";
    try {
      download(await postBlob("api/report.pdf", reportOf(view)), `${fileName(view.state)}.pdf`);
    } catch (error) {
      problem.textContent = error.message;
    }
    button.disabled = false;
  });
  for (const button of dialog.querySelectorAll("[data-table]")) {
    button.addEventListener("click", async () => {
      const { pane, state } = getView();
      const shape = pane.fresh ? { shape: pane.solvedShape } : {};
      const kind = button.dataset.table;
      button.disabled = true;
      problem.textContent = "";
      try {
        download(await getBlob(`api/${kind}.csv`, { ...viewParams(state, { look: false }), ...shape }), `${fileName(state)}-${kind}.csv`);
      } catch (error) {
        problem.textContent = error.message;
      }
      button.disabled = false;
    });
  }
}
