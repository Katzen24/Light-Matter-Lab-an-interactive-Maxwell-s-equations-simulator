import { getBlob } from "./api.js";
import { viewTitle } from "./data.js";
import { viewParams } from "./state.js";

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
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .replace(/[^a-z0-9-]+/g, "-")
    .replace(/^-|-$/g, "");

export function prepareExport(getView) {
  const dialog = byId("export-dialog");
  const problem = byId("export-problem");
  byId("export").addEventListener("click", () => {
    problem.textContent = "";
    byId("export-image").disabled = !getView().pane.field;
    dialog.showModal();
  });
  byId("export-image").addEventListener("click", () => {
    const { pane, state } = getView();
    pane.image().toBlob((blob) => download(blob, `${fileName(state)}.png`));
  });
  for (const button of dialog.querySelectorAll("[data-table]")) {
    button.addEventListener("click", async () => {
      const { state } = getView();
      const kind = button.dataset.table;
      button.disabled = true;
      problem.textContent = "";
      try {
        download(await getBlob(`api/${kind}.csv`, viewParams(state, { look: false })), `${fileName(state)}-${kind}.csv`);
      } catch (error) {
        problem.textContent = error.message;
      }
      button.disabled = false;
    });
  }
}
