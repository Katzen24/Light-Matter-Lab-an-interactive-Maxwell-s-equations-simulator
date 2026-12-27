from __future__ import annotations

import csv
import io

import light_engine as engine

from web.views import View

CURVE_KINDS = {"prisms": ("gap", "angle"), "layers": ("wavelength", "angle")}
UNITS = {"gap": "gap_nm", "angle": "angle_deg", "wavelength": "wavelength_nm"}
HORIZONTAL = {
    "slits": "angle_deg",
    "grating": "angle_deg",
    "lens": "position_um",
    "guide": "position_um",
    "guides": "distance_um",
    "cylinder": "angle_deg",
    "pulse": "time_fs",
}


def stack(view: View) -> tuple:
    incident, exit_ = view.ends()
    return incident, view.films, exit_, float(view.values["wavelength"]), float(view.values["angle"])


def stack_curves(view: View) -> dict[str, dict]:
    return {kind: engine.stack_curves(kind, *stack(view)) for kind in CURVE_KINDS.get(view.scene, ())}


def results_csv(view: View, solution: engine.Solution) -> str:
    page = io.StringIO()
    writer = csv.writer(page, lineterminator="\n")
    writer.writerow(["quantity", "order", "formula", "exact_same_beam", "simulated"])
    for row in solution.rows():
        writer.writerow([row["key"], row["order"], row["ideal"], row["exact"], row["simulated"]])
    writer.writerow([])
    writer.writerow(["grid", "value"])
    writer.writerows(solution.report().items())
    writer.writerow([])
    writer.writerow(["view", view.link()])
    return page.getvalue()


def curves_csv(view: View, solution: engine.Solution) -> str:
    page = io.StringIO()
    writer = csv.writer(page, lineterminator="\n")
    for kind, curve in stack_curves(view).items():
        writer.writerow([UNITS[kind], "reflected_s", "transmitted_s", "reflected_p", "transmitted_p"])
        writer.writerows(zip(*(curve[key] for key in ("x", "rs", "ts", "rp", "tp")), strict=True))
        writer.writerow([])
    groups: dict[tuple, dict[str, list]] = {}
    for name, (x, y) in solution.curves().items():
        groups.setdefault(tuple(x), {})[name] = y
    for x, lines in groups.items():
        writer.writerow([HORIZONTAL[view.scene], *lines])
        writer.writerows(zip(x, *lines.values(), strict=True))
        writer.writerow([])
    return page.getvalue()
