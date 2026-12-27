from __future__ import annotations

import io
import json
import logging
import secrets
import struct
from functools import lru_cache
from urllib.parse import urlparse

import light_engine as engine
import segno
from flask import Flask, Response, jsonify, render_template, request

from web import params, tables, views
from web.config import Settings, load_settings
from web.examples import example_list
from web.network import shareable_hosts
from web.solutions import Outdated, Solutions
from web.translations import translations

Payload = tuple[dict, bytes]


@lru_cache(maxsize=1)
def validation_report() -> list[dict]:
    return engine.validate()


def binary(payload: Payload) -> Response:
    meta, buffers = payload
    header = json.dumps(meta).encode()
    header += b" " * (-len(header) % 4)
    body = struct.pack("<I", len(header)) + header + buffers
    return Response(body, mimetype="application/octet-stream")


def attachment(text: str, name: str) -> Response:
    headers = {"Content-Disposition": f'attachment; filename="{name}"'}
    return Response(text, mimetype="text/csv", headers=headers)


def create_app(settings: Settings | None = None) -> Flask:
    app = Flask(__name__)
    solutions = Solutions()
    settings = settings or load_settings()
    instance = secrets.token_hex(8)
    app.json.sort_keys = False

    def solved() -> tuple[views.View, engine.Solution]:
        view = views.parse_view(request.args)
        ticket = params.number(request.args.get("ticket", "0"), "ticket", 0, 2**53, whole=True)
        return view, solutions.get(view, request.args.get("page", "")[:64], int(ticket))

    @app.errorhandler(ValueError)
    def bad_request(error: ValueError) -> tuple[Response, int]:
        return jsonify(error=str(error)), 400

    @app.errorhandler(Outdated)
    def outdated(_: Outdated) -> tuple[Response, int]:
        return jsonify(error="a newer request replaced this one"), 409

    @app.after_request
    def add_headers(response: Response) -> Response:
        response.headers["Cache-Control"] = "no-cache"
        response.headers["X-Content-Type-Options"] = "nosniff"
        return response

    @app.get("/")
    def index() -> str:
        boot = {
            "defaults": {**views.DEFAULTS, "view": views.LOOK},
            "choices": views.CHOICES,
            "ranges": views.RANGES,
            "palettes": views.PALETTES,
            "materials": views.materials(),
            "mostFilms": engine.MOST_FILMS,
            "examples": example_list(),
            "publicUrl": settings.public_url,
            "instance": instance,
            "translations": translations(),
        }
        return render_template("index.html", boot=boot)

    @app.get("/healthz")
    def health() -> Response:
        return jsonify(status="ok")

    @app.get("/api/instance")
    def instance_id() -> Response:
        response = jsonify(id=instance)
        response.headers["Access-Control-Allow-Origin"] = "*"
        return response

    @app.get("/api/addresses")
    def addresses() -> Response:
        return jsonify(hosts=shareable_hosts(settings.computer_name, settings.in_container))

    @app.get("/api/materials")
    def materials() -> Response:
        return jsonify(views.materials())

    @app.get("/api/index/<material>")
    def refractive_index(material: str) -> Response:
        wavelength = params.number(request.args.get("wavelength", "633"), "wavelength", *views.COLOURS)
        n, k = engine.index(material, wavelength)
        return jsonify(material=material, wavelength=wavelength, n=n, k=k)

    @app.get("/api/validation")
    def validation() -> Response:
        return jsonify(validation_report())

    @app.get("/api/stack")
    def stack() -> Response:
        view = views.parse_view(request.args)
        return jsonify(facts=engine.stack_facts(*tables.stack(view)), curves=tables.stack_curves(view))

    @app.get("/api/field")
    def field() -> Response:
        return binary(solved()[1].field())

    @app.get("/api/movie")
    def movie() -> Response:
        return binary(solved()[1].movie())

    @app.get("/api/results")
    def results() -> Response:
        _, solution = solved()
        return jsonify(rows=solution.rows(), grid=solution.report())

    @app.get("/api/results.csv")
    def results_file() -> Response:
        view, solution = solved()
        return attachment(tables.results_csv(view, solution), f"{view.scene}-results.csv")

    @app.get("/api/curves.csv")
    def curves_file() -> Response:
        view, solution = solved()
        return attachment(tables.curves_csv(view, solution), f"{view.scene}-curves.csv")

    @app.get("/api/qr.svg")
    def qr_code() -> Response:
        text = request.args.get("text", "")
        if urlparse(text).scheme not in ("http", "https") or len(text) > 1200:
            raise params.BadParameter("text must be a web address of at most 1200 characters")
        image = io.BytesIO()
        segno.make(text, error="l", micro=False).save(
            image, kind="svg", scale=4, border=3, light="#fff", dark="#10151e"
        )
        return Response(image.getvalue(), mimetype="image/svg+xml")

    return app


def main() -> None:
    from waitress import serve

    logging.basicConfig(level=logging.INFO, format="%(asctime)s %(levelname)s %(message)s")
    logging.getLogger("waitress.queue").setLevel(logging.ERROR)
    settings = load_settings()
    logging.info("open http://localhost:%d", settings.port)
    serve(create_app(settings), host=settings.host, port=settings.port, threads=settings.threads)


if __name__ == "__main__":
    main()
