from __future__ import annotations

from urllib.parse import parse_qsl

import pytest

from web.examples import EXAMPLES
from web.params import BadParameter
from web.views import CHOICES, DEFAULTS, LOOK, NUMBERS, RANGES, WORDS, parse_view


def view(link: str):
    return parse_view(dict(parse_qsl(link)))


def test_an_empty_link_opens_the_default_scene() -> None:
    assert view("").values == DEFAULTS["bench"]
    assert view("").look == LOOK
    assert view("").link() == "mode=bench"


@pytest.mark.parametrize("link", [example[3] for example in EXAMPLES])
def test_every_example_survives_the_round_trip(link: str) -> None:
    opened = view(link)
    assert view(opened.link()) == opened
    assert opened.mode == "chip" or opened.request()[0] == opened.scene


def test_a_link_only_keeps_what_changed() -> None:
    assert (
        view("mode=tunnel&gap=150&angle=50&palette=teal-orange").link() == "mode=tunnel&angle=50.0&palette=teal-orange"
    )


@pytest.mark.parametrize(
    "link",
    [
        "mode=nothing",
        "mode=waves&scene=prisms",
        "mode=waves&wavelength=50",
        "mode=waves&wavelength=nan",
        "mode=waves&count=2.5",
        "mode=waves&glass=gold",
        "mode=tunnel&angle=89",
        "mode=layers&films=cheese:10",
        "mode=layers&films=gold",
        "mode=layers&films=gold:-3",
        "mode=layers&films=" + ";".join(["silica:10"] * 41),
        "mode=waves&moving=perhaps",
        "mode=bench&pieces=mirror:bk7:5:0:8:20:0",
        "mode=bench&pieces=convex:gold:5:0:8:20:0",
        "mode=bench&pieces=convex:bk7:5:0:8:20",
        "mode=bench&pieces=convex:bk7:5:0:8:20:999",
        "mode=bench&pieces=" + ";".join(["plate:bk7:5:0:8:1:0"] * 9),
        "mode=chip&insulator=cheese",
        "mode=chip&thickness=0",
        "mode=chip&voltage=9",
        "mode=chip&scene=nothing",
    ],
)
def test_wrong_values_are_refused(link: str) -> None:
    with pytest.raises(BadParameter):
        view(link)


def test_films_reach_the_engine_in_order() -> None:
    assert view("mode=layers&films=titania:61;silica:108.5").films == [("titania", 61.0), ("silica", 108.5)]
    assert view("mode=tunnel&gap=90").films == [("air", 90.0)]
    assert view("mode=waves").films == []


def test_pieces_reach_the_engine_in_order() -> None:
    opened = view("mode=bench&pieces=convex:bk7:8:0:12:20:0;prism:sf11:18:-1.5:9:46:10")
    assert opened.pieces == [("convex", "bk7", 8, 0, 12, 20, 0), ("prism", "sf11", 18, -1.5, 9, 46, 10)]
    assert parse_view({"mode": "bench", "pieces": ""}).pieces == []


@pytest.mark.parametrize(
    ("link", "wrong"), [("mode=waves", ("rays", "leakage")), ("mode=chip", ("solve", "rays")), ("", ("electron",))]
)
def test_a_view_refuses_what_it_does_not_have(link: str, wrong: tuple) -> None:
    for name in wrong:
        with pytest.raises(BadParameter):
            getattr(view(link), name)()


def test_every_number_has_a_range_and_every_word_a_list() -> None:
    for mode, values in DEFAULTS.items():
        for key, value in values.items():
            if key not in ("films", "pieces") and not isinstance(value, bool):
                assert key in (CHOICES if isinstance(value, str) else RANGES)[mode], (mode, key)
    known = {key for values in DEFAULTS.values() for key in values}
    for table in (NUMBERS, WORDS):
        assert {key for names in table.values() for key in names.values()} <= known
