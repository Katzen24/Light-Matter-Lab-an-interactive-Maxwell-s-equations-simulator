from __future__ import annotations

import math
import struct

import light_engine as engine
import pytest

SLITS = {"count": 2.0, "width": 400.0, "spacing": 1200.0, "wavelength": 633.0, "points": 14.0}


def rows(solution: engine.Solution) -> dict:
    return {(row["key"], row["order"]): row for row in solution.rows()}


def test_index_of_bk7_at_the_helium_line() -> None:
    n, k = engine.index("bk7", 587.6)
    assert n == pytest.approx(1.5168, abs=1e-5)
    assert k == pytest.approx(0, abs=1e-6)


def test_every_material_has_a_source_and_a_range() -> None:
    for material in engine.materials():
        assert material["source"]
        low, high = material["range"]
        assert low < high


def test_bare_glass_returns_what_fresnel_says() -> None:
    facts = engine.stack_facts("air", [], "bk7", 633.0, 0.0)
    n = engine.index("bk7", 633.0)[0]
    assert facts["s"][0] == pytest.approx(((n - 1) / (n + 1)) ** 2, rel=1e-12)
    assert facts["s"][0] == pytest.approx(facts["p"][0], rel=1e-12)


def test_brewster_and_limit_angles() -> None:
    n = engine.index("bk7", 633.0)[0]
    outside = engine.stack_facts("air", [], "bk7", 633.0, 20.0)
    inside = engine.stack_facts("bk7", [], "air", 633.0, 20.0)
    assert outside["brewster"] == pytest.approx(math.degrees(math.atan(n)))
    assert outside["critical"] is None
    assert inside["critical"] == pytest.approx(math.degrees(math.asin(1 / n)))


def test_tunnelling_matches_the_closed_formula() -> None:
    n = engine.index("bk7", 633.0)[0]
    angle, gap = math.radians(45), 300.0
    across = 2 * math.pi / 633 * n * math.cos(angle)
    decay = 2 * math.pi / 633 * math.sqrt((n * math.sin(angle)) ** 2 - 1)
    ratio = (across**2 + decay**2) / (2 * across * decay)
    expected = 1 / (1 + (ratio * math.sinh(decay * gap)) ** 2)
    facts = engine.stack_facts("bk7", [("air", gap)], "bk7", 633.0, 45.0)
    assert facts["s"][1] == pytest.approx(expected, rel=1e-10)


def test_a_clear_stack_keeps_all_the_light() -> None:
    films = [("titania", 61.0), ("silica", 108.0)] * 5
    curves = engine.stack_curves("angle", "air", films, "bk7", 633.0, 0.0)
    for way in "sp":
        assert all(abs(r + t - 1) < 1e-12 for r, t in zip(curves[f"r{way}"], curves[f"t{way}"], strict=True))


def test_two_slits_send_light_along_the_axis_and_the_first_direction() -> None:
    found = rows(engine.solve("slits", SLITS, {"polarisation": "s"}, []))
    assert found["bright", 0]["simulated"] == pytest.approx(0, abs=0.3)
    first = found["bright", 1]
    assert first["ideal"] == pytest.approx(math.degrees(math.asin(633 / 1200)))
    assert first["simulated"] == pytest.approx(first["ideal"], abs=2.5)


@pytest.mark.parametrize("polarisation", ["s", "p"])
def test_the_simulated_beam_agrees_with_the_exact_one(polarisation: str) -> None:
    numbers = {"angle": 45.0, "wavelength": 633.0, "points": 16.0}
    words = {"incident": "bk7", "exit": "bk7", "polarisation": polarisation}
    found = rows(engine.solve("prisms", numbers, words, [("air", 200.0)]))
    for key in ("reflected", "transmitted"):
        assert found[key, None]["simulated"] == pytest.approx(found[key, None]["exact"], abs=0.01)
    total = sum(found[key, None]["simulated"] for key in ("reflected", "transmitted"))
    assert total == pytest.approx(1, abs=2e-3)


def test_field_arrays_have_the_announced_size_and_finite_values() -> None:
    meta, raw = engine.solve("slits", SLITS, {"polarisation": "p"}, []).field()
    pixels = meta["width"] * meta["height"]
    assert [entry[2] for entry in meta["layout"]] == [pixels] * len(meta["layout"])
    values = struct.unpack_from(f"<{pixels}f", raw)
    assert all(map(math.isfinite, values))
    assert max(map(abs, values)) > 0.1


def test_impossible_requests_explain_themselves() -> None:
    with pytest.raises(ValueError, match="unknown material"):
        engine.index("cheese", 500.0)
    with pytest.raises(ValueError, match="published data"):
        engine.index("diamond", 1000.0)
    with pytest.raises(ValueError, match="cannot be the medium"):
        engine.stack_facts("gold", [], "air", 633.0, 0.0)
