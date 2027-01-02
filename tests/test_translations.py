from __future__ import annotations

import ast
import re
from html.parser import HTMLParser
from pathlib import Path

import light_engine as engine
import pytest

from web.app import create_app
from web.examples import example_list
from web.translations import translations
from web.views import materials

SCRIPTS = Path(__file__).resolve().parents[1] / "web" / "static" / "js"
LITERAL = r'"(?:[^"\\]|\\.)*"'
SAME_IN_SPANISH = {"EN", "ES", "English", "Español", "PNG"}
REFUSED = [
    "mode=waves&scene=guide&core=silica&cladding=nitride",
    "mode=waves&scene=guide&order=9",
    "mode=waves&scene=lens&glass=diamond&wavelength=1000",
    "mode=bench&pieces=convex:bk7:0.5:0:12:20:0",
    "mode=bench&pieces=" + ";".join(["plate:bk7:5:0:8:1:0"] * 9),
]


class Words(HTMLParser):
    def __init__(self) -> None:
        super().__init__()
        self.found: set[str] = set()
        self.skipping = 0

    def handle_starttag(self, tag: str, attributes: list) -> None:
        self.skipping += tag in ("script", "style", "pre", "code")
        self.found |= {value for name, value in attributes if name in ("aria-label", "title", "alt") and value}

    def handle_endtag(self, tag: str) -> None:
        self.skipping -= tag in ("script", "style", "pre", "code")

    def handle_data(self, data: str) -> None:
        if not self.skipping:
            self.found.add(" ".join(data.split()))


def script_phrases() -> set[str]:
    found = set()
    for path in SCRIPTS.glob("*.js"):
        text = path.read_text(encoding="utf-8")
        found |= {ast.literal_eval(match) for match in re.findall(rf"\bt\(\s*({LITERAL})", text)}
        for pair in re.findall(rf"\btn\([^\"]*?({LITERAL}),\s*({LITERAL})", text):
            found |= {ast.literal_eval(match) for match in pair}
        if path.name == "lessons.js":
            data = text[: text.index("export class")]
            found |= {ast.literal_eval(match) for match in re.findall(rf"title: ({LITERAL})", data)}
            found |= {ast.literal_eval(match) for match in re.findall(rf"^\s+({LITERAL}),$", data, re.M)}
            found |= {ast.literal_eval(match) for match in re.findall(rf"\[({LITERAL}), \"mode", data)}
    return found


def page_phrases() -> set[str]:
    words = Words()
    words.feed(create_app().test_client().get("/").text)
    return {text for text in words.found if re.search(r"[A-Za-z]{2}", text)} | {"Light Matter Lab"}


def data_phrases() -> set[str]:
    examples = {text for example in example_list() for text in (example["title"], example["note"])}
    named = {text for material in materials() for text in (material["name"], material["source"])}
    checks = {text for check in engine.validate() for text in (check["group"], check["name"])}
    walls = {insulator["name"] for insulator in engine.insulators()}
    return examples | named | checks | walls


@pytest.mark.parametrize("source", [script_phrases, page_phrases, data_phrases])
def test_every_phrase_has_a_spanish_version(source) -> None:
    missing = source() - translations()["es"]["phrases"].keys() - SAME_IN_SPANISH
    assert not missing, sorted(missing)


@pytest.mark.parametrize("link", REFUSED)
def test_what_the_engine_refuses_is_explained_in_spanish(link: str) -> None:
    response = create_app().test_client().get(f"/api/field?{link}")
    assert response.status_code == 400
    spanish = translations()["es"]
    rules = [re.compile(pattern) for pattern, _ in spanish["patterns"]]
    text = response.json["error"]
    assert text in spanish["phrases"] or any(rule.fullmatch(text) for rule in rules), text


def test_translations_keep_placeholders_and_formulas() -> None:
    for english, spanish in translations()["es"]["phrases"].items():
        assert set(re.findall(r"\{\w+\}", english)) == set(re.findall(r"\{\w+\}", spanish)), english
        assert sorted(re.findall(r"\$[^$]+\$", english)) == sorted(re.findall(r"\$[^$]+\$", spanish)), english
