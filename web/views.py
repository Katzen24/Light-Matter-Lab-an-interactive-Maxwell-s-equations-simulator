from __future__ import annotations

from collections.abc import Mapping
from dataclasses import dataclass, field
from functools import lru_cache
from urllib.parse import urlencode

import light_engine as engine

from web.params import BadParameter, flag, number, option

QUALITIES = {"fast": 16.0, "normal": 24.0, "fine": 34.0}
PALETTES = {
    "blue-amber": ("#4f9dff", "#ffc247"),
    "blue-coral": ("#4f9dff", "#ff6b6b"),
    "teal-orange": ("#1fc7b6", "#ff8f4a"),
}


@lru_cache(maxsize=1)
def materials() -> list[dict]:
    return engine.materials()


ALL = tuple(material["key"] for material in materials() if not material["ideal"])
CLEAR = tuple(material["key"] for material in materials() if material["transparent"])
GLASSES = tuple(key for key in CLEAR if key != "air")
CORES = (*GLASSES, "silicon")

COMMON: dict[str, object] = {"wavelength": 633, "polarisation": "s", "quality": "normal"}
GUIDE: dict[str, object] = {"core": "nitride", "cladding": "silica"}

PIECES = "convex:bk7:5:2:8:60:22;prism:sf11:12:3.6:11:55:0"

DEFAULTS: dict[str, dict] = {
    "bench": {
        "view": "rays",
        "light": "white",
        **COMMON,
        "lamp": "parallel",
        "beam": 4.0,
        "angle": 22.0,
        "rays": 11,
        "reflections": False,
        "pieces": PIECES,
    },
    "waves": {
        "scene": "slits",
        **COMMON,
        "count": 2,
        "width": 400,
        "spacing": 2000,
        "ridges": "silica",
        "period": 1500,
        "depth": 600,
        "glass": "bk7",
        "curvature": 6.0,
        "aperture": 6.0,
        **GUIDE,
        "core_width": 500,
        "order": 0,
        "rod": "silica",
        "radius": 800,
        "block": "sf11",
        "length": 4.0,
        "duration": 6.0,
    },
    "tunnel": {
        "scene": "prisms",
        **COMMON,
        "prism": "bk7",
        "gap": 150,
        "angle": 45.0,
        **GUIDE,
        "core_width": 260,
        "guide_gap": 150,
    },
    "chip": {
        "scene": "electron",
        "insulator": "sio2",
        "thickness": 1.2,
        "voltage": 1.0,
        "energy": 0.3,
        "packet": 3.0,
        "scale": "log",
        "gate": 50,
        "depth": 100,
        "pace": "100",
        "seed": 1,
    },
    "layers": {**COMMON, "incident": "air", "films": "", "exit": "bk7", "angle": 45.0},
}
LOOK: dict[str, object] = {
    "show": "field",
    "palette": "blue-amber",
    "gain": 1.0,
    "outline": True,
    "moving": True,
    "speed": 1.0,
}

WAYS = {"polarisation": ("s", "p"), "quality": tuple(QUALITIES)}
GUIDES = {"core": CORES, "cladding": CLEAR}
KINDS = ("convex", "concave", "half", "prism", "plate")
INSULATORS = tuple(insulator["key"] for insulator in engine.insulators())
PACES = ("1", "10", "100", "1000", "1000000", "1000000000")
CHOICES: dict[str, dict[str, tuple[str, ...]]] = {
    "bench": {
        "view": ("rays", "waves", "both"),
        "light": ("white", "single"),
        "lamp": ("parallel", "point"),
        **WAYS,
        "piece_kind": KINDS,
        "piece_material": GLASSES,
    },
    "chip": {
        "scene": ("electron", "leakage"),
        "insulator": INSULATORS,
        "scale": ("log", "linear"),
        "pace": PACES,
    },
    "waves": {
        "scene": ("slits", "grating", "lens", "guide", "cylinder", "pulse"),
        **WAYS,
        **GUIDES,
        "ridges": GLASSES,
        "glass": GLASSES,
        "rod": tuple(key for key in ALL if key != "air"),
        "block": GLASSES,
    },
    "tunnel": {"scene": ("prisms", "guides"), **WAYS, **GUIDES, "prism": GLASSES},
    "layers": {**WAYS, "incident": CLEAR, "exit": ALL},
    "look": {"show": ("field", "intensity", "decibels"), "palette": tuple(PALETTES)},
}

COLOURS = (engine.SHORTEST_NM, engine.LONGEST_NM)
PIECE_RANGES = {
    "x": (0, engine.BENCH_LENGTH),
    "y": (-engine.BENCH_HALF, engine.BENCH_HALF),
    "height": (2, 18),
    "form": (0.3, 90),
    "tilt": (-180, 180),
}
RANGES: dict[str, dict[str, tuple[float, float]]] = {
    "bench": {"wavelength": COLOURS, "beam": (1, 16), "angle": (-30, 30), "rays": (1, 41)},
    "chip": {
        "thickness": (0.3, 20),
        "voltage": (0, 3),
        "energy": (0.1, 5),
        "packet": (1.5, 6),
        "gate": (5, 500),
        "depth": (5, 2000),
        "seed": (1, 9999),
    },
    "waves": {
        "wavelength": COLOURS,
        "count": (1, 6),
        "width": (100, 4000),
        "spacing": (200, 8000),
        "period": (300, 6000),
        "depth": (0, 2000),
        "curvature": (2, 40),
        "aperture": (2, 12),
        "core_width": (80, 3000),
        "order": (0, 20),
        "radius": (30, 3000),
        "length": (1, 10),
        "duration": (4, 30),
    },
    "tunnel": {
        "wavelength": COLOURS,
        "gap": (0, 3000),
        "angle": (0, engine.STEEPEST_BEAM),
        "core_width": (80, 3000),
        "guide_gap": (20, 3000),
    },
    "layers": {"wavelength": COLOURS, "angle": (0, engine.STEEPEST_BEAM)},
    "look": {"gain": (0.25, 16), "speed": (0.1, 4)},
}

NUMBERS = {
    "bench": {"beam": "beam", "angle": "angle"},
    "slits": {"count": "count", "width": "width", "spacing": "spacing"},
    "grating": {"period": "period", "depth": "depth"},
    "lens": {"curvature": "curvature", "aperture": "aperture"},
    "guide": {"core_width": "core_width", "order": "order"},
    "cylinder": {"radius": "radius"},
    "pulse": {"length": "length", "duration": "duration"},
    "prisms": {"angle": "angle"},
    "guides": {"core_width": "core_width", "gap": "guide_gap"},
    "layers": {"angle": "angle"},
}
WORDS = {
    "bench": {"lamp": "lamp"},
    "slits": {},
    "grating": {"material": "ridges"},
    "lens": {"material": "glass"},
    "guide": {"core": "core", "cladding": "cladding"},
    "cylinder": {"material": "rod"},
    "pulse": {"material": "block"},
    "prisms": {"incident": "prism", "exit": "prism"},
    "guides": {"core": "core", "cladding": "cladding"},
    "layers": {"incident": "incident", "exit": "exit"},
}

Films = list[tuple[str, float]]
Pieces = list[tuple[str, str, float, float, float, float, float]]
SHAPES = (0.4, 4.0)


@dataclass(frozen=True)
class View:
    mode: str
    values: dict
    look: dict = field(default_factory=lambda: dict(LOOK))
    shape: float | None = None

    @property
    def scene(self) -> str:
        return self.values.get("scene", self.mode)

    @property
    def films(self) -> Films:
        if self.scene == "prisms":
            return [("air", float(self.values["gap"]))]
        return parse_films(self.values["films"]) if self.scene == "layers" else []

    @property
    def pieces(self) -> Pieces:
        return parse_pieces(self.values["pieces"])

    def ends(self) -> tuple[str, str]:
        words = WORDS[self.scene]
        if "incident" not in words:
            raise BadParameter("this view has no stack of films")
        return self.values[words["incident"]], self.values[words["exit"]]

    def request(self) -> tuple[str, dict[str, float], dict[str, str], Films | Pieces]:
        if self.mode == "chip":
            raise BadParameter("this view has no light in it")
        numbers = {name: float(self.values[key]) for name, key in NUMBERS[self.scene].items()}
        numbers |= {"wavelength": float(self.values["wavelength"]), "points": QUALITIES[self.values["quality"]]}
        words = {name: self.values[key] for name, key in WORDS[self.scene].items()}
        return (
            self.scene,
            numbers,
            words | {"polarisation": self.values["polarisation"]},
            (self.pieces if self.mode == "bench" else self.films),
        )

    def task(self, sketch: bool = False) -> engine.Task:
        return engine.Task(self.shape, sketch)

    def solve(self, task: engine.Task | None = None) -> engine.Solution:
        scene, *rest = self.request()
        task = task or self.task()
        return task.solve_bench(*rest) if scene == "bench" else task.solve(scene, *rest)

    def rays(self) -> dict:
        if self.mode != "bench":
            raise BadParameter("this view has no bench")
        _, *rest = self.request()
        values = self.values
        return engine.trace_bench(*rest, values["light"] == "white", values["reflections"], values["rays"])

    def barrier(self) -> tuple[str, float, float]:
        if self.mode != "chip":
            raise BadParameter("this view has no chip")
        return self.values["insulator"], float(self.values["thickness"]), float(self.values["voltage"])

    def leakage(self) -> dict:
        return engine.leakage(*self.barrier(), float(self.values["gate"]), float(self.values["depth"]))

    def electron(self) -> tuple[dict, bytes]:
        return engine.electron(*self.barrier(), float(self.values["energy"]), float(self.values["packet"]))

    def link(self) -> str:
        changed = {"mode": self.mode}
        for current, usual in ((self.values, DEFAULTS[self.mode]), (self.look, LOOK)):
            changed |= {key: as_text(value) for key, value in current.items() if value != usual[key]}
        return urlencode(changed)


def whole_numbers() -> dict[str, list[str]]:
    groups = {**DEFAULTS, "view": LOOK}
    return {
        group: [key for key, value in values.items() if isinstance(value, int) and not isinstance(value, bool)]
        for group, values in groups.items()
    }


def as_text(value: object) -> str:
    return str(value).lower() if isinstance(value, bool) else str(value)


def parse_films(raw: str) -> Films:
    films = []
    for chunk in filter(None, raw.split(";")):
        name, _, thickness = chunk.partition(":")
        option(name, "the material of a film", ALL)
        films.append((name, float(number(thickness, "the thickness of a film", 1, 5000))))
    if len(films) > engine.MOST_FILMS:
        raise BadParameter(f"a stack can hold at most {engine.MOST_FILMS} films")
    return films


def parse_pieces(raw: str) -> Pieces:
    pieces = []
    for chunk in filter(None, raw.split(";")):
        parts = chunk.split(":")
        if len(parts) != 7:
            raise BadParameter("a piece needs a shape, a material and five numbers")
        option(parts[0], "the shape of a piece", KINDS)
        option(parts[1], "the material of a piece", GLASSES)
        numbers = [
            float(number(text, name, *PIECE_RANGES[name])) for name, text in zip(PIECE_RANGES, parts[2:], strict=True)
        ]
        pieces.append((parts[0], parts[1], *numbers))
    if len(pieces) > engine.MOST_PIECES:
        raise BadParameter(f"the bench can hold at most {engine.MOST_PIECES} pieces")
    return pieces


def parse_value(group: str, key: str, raw: str, usual: object) -> object:
    if key in CHOICES[group]:
        return option(raw, key, CHOICES[group][key])
    if isinstance(usual, bool):
        return flag(raw, key)
    if isinstance(usual, int | float):
        return number(raw, key, *RANGES[group][key], whole=isinstance(usual, int))
    (parse_pieces if key == "pieces" else parse_films)(raw)
    return raw


def read_group(params: Mapping[str, str], group: str, usual: dict) -> dict:
    return {
        key: parse_value(group, key, params[key], value) if key in params else value for key, value in usual.items()
    }


def parse_view(params: Mapping[str, str]) -> View:
    mode = option(params.get("mode", "bench"), "mode", tuple(DEFAULTS))
    shape = number(params["shape"], "shape", *SHAPES) if "shape" in params else None
    return View(mode, read_group(params, mode, DEFAULTS[mode]), read_group(params, "look", LOOK), shape)
