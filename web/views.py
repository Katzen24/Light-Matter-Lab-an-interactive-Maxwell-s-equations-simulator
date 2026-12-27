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

DEFAULTS: dict[str, dict] = {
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
    "layers": {**COMMON, "incident": "air", "films": "", "exit": "bk7", "angle": 45.0},
}
LOOK: dict[str, object] = {"show": "field", "palette": "blue-amber", "gain": 1.0, "outline": True, "moving": True}

WAYS = {"polarisation": ("s", "p"), "quality": tuple(QUALITIES)}
GUIDES = {"core": CORES, "cladding": CLEAR}
CHOICES: dict[str, dict[str, tuple[str, ...]]] = {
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
RANGES: dict[str, dict[str, tuple[float, float]]] = {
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
    "look": {"gain": (0.25, 16)},
}

NUMBERS = {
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


@dataclass(frozen=True)
class View:
    mode: str
    values: dict
    look: dict = field(default_factory=lambda: dict(LOOK))

    @property
    def scene(self) -> str:
        return self.values.get("scene", "layers")

    @property
    def films(self) -> Films:
        if self.scene == "prisms":
            return [("air", float(self.values["gap"]))]
        return parse_films(self.values["films"]) if self.scene == "layers" else []

    def ends(self) -> tuple[str, str]:
        words = WORDS[self.scene]
        if "incident" not in words:
            raise BadParameter("this view has no stack of films")
        return self.values[words["incident"]], self.values[words["exit"]]

    def request(self) -> tuple[str, dict[str, float], dict[str, str], Films]:
        numbers = {name: float(self.values[key]) for name, key in NUMBERS[self.scene].items()}
        numbers |= {"wavelength": float(self.values["wavelength"]), "points": QUALITIES[self.values["quality"]]}
        words = {name: self.values[key] for name, key in WORDS[self.scene].items()}
        return self.scene, numbers, words | {"polarisation": self.values["polarisation"]}, self.films

    def link(self) -> str:
        changed = {"mode": self.mode}
        for current, usual in ((self.values, DEFAULTS[self.mode]), (self.look, LOOK)):
            changed |= {key: as_text(value) for key, value in current.items() if value != usual[key]}
        return urlencode(changed)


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


def parse_value(group: str, key: str, raw: str, usual: object) -> object:
    if key in CHOICES[group]:
        return option(raw, key, CHOICES[group][key])
    if isinstance(usual, bool):
        return flag(raw, key)
    if isinstance(usual, int | float):
        return number(raw, key, *RANGES[group][key], whole=isinstance(usual, int))
    parse_films(raw)
    return raw


def read_group(params: Mapping[str, str], group: str, usual: dict) -> dict:
    return {
        key: parse_value(group, key, params[key], value) if key in params else value for key, value in usual.items()
    }


def parse_view(params: Mapping[str, str]) -> View:
    mode = option(params.get("mode", "waves"), "mode", tuple(DEFAULTS))
    return View(mode, read_group(params, mode, DEFAULTS[mode]), read_group(params, "look", LOOK))
