from __future__ import annotations

from urllib.parse import parse_qsl

import pytest

from web.examples import EXAMPLES
from web.params import BadParameter
from web.views import CHOICES, DEFAULTS, LOOK, NUMBERS, RANGES, WORDS, parse_view


def view(link: str):
    return parse_view(dict(parse_qsl(link)))


def test_an_empty_link_opens_the_default_scene() -> None:
    assert view("").values == DEFAULTS["waves"]
    assert view("").look == LOOK
    assert view("").link() == "mode=waves"


@pytest.mark.parametrize("link", [example[3] for example in EXAMPLES])
def test_every_example_survives_the_round_trip(link: str) -> None:
    opened = view(link)
    assert view(opened.link()) == opened
    assert opened.request()[0] == opened.scene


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
    ],
)
def test_wrong_values_are_refused(link: str) -> None:
    with pytest.raises(BadParameter):
        view(link)


def test_films_reach_the_engine_in_order() -> None:
    assert view("mode=layers&films=titania:61;silica:108.5").films == [("titania", 61.0), ("silica", 108.5)]
    assert view("mode=tunnel&gap=90").films == [("air", 90.0)]
    assert view("mode=waves").films == []


def test_every_number_has_a_range_and_every_word_a_list() -> None:
    for mode, values in DEFAULTS.items():
        for key, value in values.items():
            if key != "films":
                assert key in (CHOICES if isinstance(value, str) else RANGES)[mode], (mode, key)
    known = {key for values in DEFAULTS.values() for key in values}
    for table in (NUMBERS, WORDS):
        assert {key for names in table.values() for key in names.values()} <= known
