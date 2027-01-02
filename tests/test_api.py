from __future__ import annotations

import csv
import io
import json
import re
import struct

import pytest
from flask.testing import FlaskClient

from web.app import create_app
from web.examples import EXAMPLES

QUICK = "mode=tunnel&quality=fast"
SIZES = {"f32": 4, "u32": 4, "u8": 1}


@pytest.fixture(scope="module")
def client() -> FlaskClient:
    return create_app().test_client()


def unpack(body: bytes) -> dict:
    size = struct.unpack_from("<I", body)[0]
    meta = json.loads(body[4 : 4 + size])
    assert len(body) == 4 + size + sum(SIZES[kind] * length for _, kind, length in meta["layout"])
    return meta


def test_the_page_needs_nothing_from_outside(client: FlaskClient) -> None:
    page = client.get("/").text
    markup = re.sub(r'<script type="application/json".*?</script>', "", page, flags=re.S)
    assert "Light Matter Lab" in markup
    assert "https://" not in markup
    for path in re.findall(r'(?:src|href)="(/static/[^"]+)"', markup):
        assert client.get(path).status_code == 200, path


def test_every_example_has_its_picture(client: FlaskClient) -> None:
    for key, *_ in EXAMPLES:
        assert client.get(f"/static/examples/{key}.png").status_code == 200, key


def test_field_and_movie_are_complete(client: FlaskClient) -> None:
    field = unpack(client.get(f"/api/field?{QUICK}").data)
    assert {row["key"] for row in field["rows"]} >= {"reflected", "transmitted"}
    movie = unpack(client.get(f"/api/movie?{QUICK}").data)
    assert len(movie["times"]) > 10
    assert movie["times"] == sorted(movie["times"])


def test_results_agree_between_json_and_csv(client: FlaskClient) -> None:
    rows = client.get(f"/api/results?{QUICK}").json["rows"]
    response = client.get(f"/api/results.csv?{QUICK}")
    assert "attachment" in response.headers["Content-Disposition"]
    table = {line[0]: line for line in csv.reader(io.StringIO(response.text)) if line}
    for row in rows:
        assert float(table[row["key"]][4]) == pytest.approx(row["simulated"])
    assert table["view"][1] == QUICK


def test_curves_file_has_one_table_per_plot(client: FlaskClient) -> None:
    text = client.get(f"/api/curves.csv?{QUICK}").text
    assert text.startswith("gap_nm,reflected_s,transmitted_s,reflected_p,transmitted_p\n")
    assert "\nangle_deg,reflected_s" in text


def test_two_lenses_focus_sooner_than_one(client: FlaskClient) -> None:
    one = "mode=bench&light=single&angle=0&beam=4&pieces=convex:bk7:8:0:12:22:0"
    first, second = (
        client.get(f"/api/rays?{link}").json["readings"][0] for link in (one, f"{one};convex:bk7:15:0:12:22:0")
    )
    assert second["focus"] < first["focus"]
    assert second["focus"] == pytest.approx(second["paraxial"], abs=0.6)


def test_a_prism_bends_blue_more_than_red(client: FlaskClient) -> None:
    readings = client.get("/api/rays?mode=bench").json["readings"]
    assert readings[0]["wavelength"] < readings[-1]["wavelength"]
    assert readings[0]["direction"] < readings[-1]["direction"] - 3
    assert all(reading["focus"] is None for reading in readings)


def test_a_thinner_oxide_leaks_ten_times_more_every_fifth_of_a_nanometre(client: FlaskClient) -> None:
    thick, thin = (client.get(f"/api/leakage?mode=chip&thickness={nm}").json["density"] for nm in (1.4, 1.2))
    assert 6 < thin / thick < 14


def test_the_electron_is_never_lost(client: FlaskClient) -> None:
    meta = unpack(client.get("/api/electron?mode=chip&thickness=0.8").data)
    assert meta["total"] == pytest.approx(1, abs=1e-6)
    assert meta["crossed"] == pytest.approx(meta["expected"], rel=0.03)


@pytest.mark.parametrize("link", ["mode=bench", "mode=chip", "mode=chip&scene=leakage"])
def test_the_new_views_have_their_tables(client: FlaskClient, link: str) -> None:
    for name in ("results", "curves"):
        response = client.get(f"/api/{name}.csv?{link}")
        assert response.status_code == 200, response.text
        assert len(list(csv.reader(io.StringIO(response.text)))) > 5


DOT = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg=="
PIXEL = f"data:image/png;base64,{DOT}"


def test_the_report_is_a_pdf(client: FlaskClient) -> None:
    sections = [{"title": "Results", "rows": [["Leakage", "10⁻³ A/cm² <b>"], ["Insulator", "SiO₂"]], "notes": ["µm"]}]
    response = client.post("/api/report.pdf", json={"title": "Fuga", "picture": PIXEL, "sections": sections})
    assert response.status_code == 200, response.text
    assert response.data.startswith(b"%PDF")


@pytest.mark.parametrize(
    "body",
    [
        {"title": "x", "picture": "data:image/png;base64,AAAA", "sections": []},
        {"title": "x", "picture": PIXEL, "sections": "all"},
        {"title": "x", "picture": PIXEL, "sections": [{"title": "a"}] * 60},
        [],
    ],
)
def test_a_report_with_the_wrong_shape_is_refused(client: FlaskClient, body: object) -> None:
    assert client.post("/api/report.pdf", json=body).status_code == 400


def test_stack_answers_without_running_the_grid(client: FlaskClient) -> None:
    answer = client.get("/api/stack?mode=layers&films=mgf2:115&exit=sf11&angle=0").json
    assert answer["facts"]["s"][0] < 0.002
    assert set(answer["curves"]) == {"wavelength", "angle"}


@pytest.mark.parametrize(
    "path",
    [
        "/api/field?mode=waves&wavelength=1",
        "/api/field?mode=waves&ticket=-1",
        "/api/field?mode=waves&scene=guide&core=silica&cladding=nitride",
        "/api/stack?mode=waves",
        "/api/rays?mode=waves",
        "/api/field?mode=chip",
        "/api/electron?mode=bench",
        "/api/rays?mode=bench&pieces=plate:bk7:0:0:8:1:0",
        "/api/index/cheese",
        "/api/index/bk7?wavelength=x",
        "/api/qr.svg?text=javascript:alert(1)",
    ],
)
def test_wrong_requests_get_a_reason(client: FlaskClient, path: str) -> None:
    response = client.get(path)
    assert response.status_code == 400
    assert response.json["error"]


def test_index_of_a_material(client: FlaskClient) -> None:
    assert client.get("/api/index/silica?wavelength=587.6").json["n"] == pytest.approx(1.4585, abs=1e-4)


def test_share_code_and_instance(client: FlaskClient) -> None:
    assert client.get("/api/qr.svg?text=http://192.168.1.20:8000/").mimetype == "image/svg+xml"
    response = client.get("/api/instance")
    assert response.headers["Access-Control-Allow-Origin"] == "*"
    assert response.json["id"] in client.get("/").text


def test_health(client: FlaskClient) -> None:
    assert client.get("/healthz").json == {"status": "ok"}


def test_a_sketch_arrives_before_anything_is_computed(client: FlaskClient) -> None:
    meta = unpack(client.get("/api/sketch?mode=waves&shape=2").data)
    assert meta["width"] / meta["height"] == pytest.approx(2, rel=0.03)
    assert client.get("/api/progress?page=someone").json["running"] is False


def test_stop_is_accepted_and_older_requests_are_refused(client: FlaskClient) -> None:
    assert client.post("/api/stop?page=stopper&ticket=9").json == {"status": "ok"}
    assert client.get(f"/api/field?{QUICK}&gap=155&page=stopper&ticket=8").status_code == 409


def test_a_window_of_an_impossible_shape_is_refused(client: FlaskClient) -> None:
    assert client.get("/api/sketch?mode=waves&shape=40").status_code == 400
