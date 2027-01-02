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


def sheet(*blocks: list) -> str:
    page = io.StringIO()
    writer = csv.writer(page, lineterminator="\n")
    for index, block in enumerate(blocks):
        if index:
            writer.writerow([])
        writer.writerows(block)
    return page.getvalue()


def reading_lines(entries: list[dict], *extra: str) -> list:
    names = ("wavelength", "focus", "direction", *extra)
    heads = {"wavelength": "wavelength_nm", "focus": "focus_um", "direction": "direction_deg", "paraxial": "formula_um"}
    return [[heads.get(name, name) for name in names], *([entry[name] for name in names] for entry in entries)]


def rays_csv(view: View) -> str:
    pieces = [["shape", "material", "x_um", "y_um", "size_um", "form", "tilt_deg"], *view.pieces]
    return sheet(reading_lines(view.rays()["readings"], "paraxial", "through"), pieces, [["view", view.link()]])


def sweep_csv(view: View) -> str:
    return sheet(reading_lines(view.rays()["sweep"]))


CHIP_UNITS = {
    "density": "current_density_a_cm2",
    "current": "current_a",
    "rate": "electrons_per_second",
    "power": "power_w_cm2",
    "equivalent": "equivalent_thickness_nm",
    "crossing": "crossing_probability_at_fermi_level",
    "wkb": "wkb_probability_at_fermi_level",
    "sheet": "channel_electrons_cm2",
    "waiting": "channel_electrons",
    "silica": "same_capacitance_sio2_a_cm2",
}
FLIGHT = ("crossed", "expected", "single", "wkb", "total", "cells", "steps", "cell_nm", "step_fs")


def chip_csv(view: View) -> str:
    if view.scene == "electron":
        meta, _ = view.electron()
        lines = [[name, meta[name]] for name in FLIGHT]
    else:
        found = view.leakage()
        lines = [[name, found[key]] for key, name in CHIP_UNITS.items()]
    return sheet([["quantity", "value"], *lines], [["view", view.link()]])


def chip_curves_csv(view: View) -> str:
    if view.scene == "electron":
        meta, _ = view.electron()
        return sheet(
            [["time_fs", "inside", "beyond"], *zip(meta["times"], meta["inside"], meta["beyond"], strict=True)]
        )
    found = view.leakage()
    head = ["equivalent_thickness_nm", f"{view.values['insulator']}_a_cm2", "sio2_a_cm2"]
    return sheet([head, *zip(found["x"], found["mine"], found["usual"], strict=True)])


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
