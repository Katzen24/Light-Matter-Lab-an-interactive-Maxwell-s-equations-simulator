from __future__ import annotations

import math


class BadParameter(ValueError):
    pass


def number(raw: str, name: str, low: float, high: float, whole: bool = False) -> float | int:
    try:
        value = int(raw) if whole else float(raw)
    except ValueError:
        raise BadParameter(f"{name} must be a {'whole number' if whole else 'number'}") from None
    if not math.isfinite(value) or not low <= value <= high:
        raise BadParameter(f"{name} must lie between {low} and {high}")
    return value


def option(raw: str, name: str, allowed: tuple[str, ...]) -> str:
    if raw not in allowed:
        raise BadParameter(f"{name} must be one of {', '.join(allowed)}")
    return raw


def flag(raw: str, name: str) -> bool:
    return option(raw, name, ("true", "false")) == "true"
