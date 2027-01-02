from __future__ import annotations

import threading
import time

import light_engine
import pytest

from web import solutions
from web.views import parse_view


class FakeEngine:
    def __init__(self) -> None:
        self.calls = []
        self.release = threading.Event()
        self.release.set()


class FakeTask:
    def __init__(self, engine: FakeEngine) -> None:
        self.engine = engine
        self.stopped = threading.Event()

    def solve(self, *request: object) -> str:
        self.engine.calls.append(request)
        while not self.engine.release.wait(0.005):
            if self.stopped.is_set():
                raise light_engine.Stopped("stopped")
        return f"solution {len(self.engine.calls)}"

    def stop(self) -> None:
        self.stopped.set()

    def progress(self) -> tuple[float, int, int]:
        return 0.5, 100, 200


@pytest.fixture
def engine(monkeypatch: pytest.MonkeyPatch) -> FakeEngine:
    fake = FakeEngine()
    monkeypatch.setattr("light_engine.Task", lambda shape, sketch: FakeTask(fake))
    return fake


def slits(spacing: int):
    return parse_view({"mode": "waves", "spacing": str(spacing)})


def test_the_same_view_is_solved_once(engine: FakeEngine) -> None:
    store = solutions.Solutions()
    assert store.get(slits(1000)) is store.get(slits(1000))
    assert len(engine.calls) == 1


def test_the_look_does_not_solve_again(engine: FakeEngine) -> None:
    store = solutions.Solutions()
    store.get(parse_view({"mode": "waves", "gain": "2"}))
    store.get(parse_view({"mode": "waves", "gain": "3", "show": "intensity"}))
    assert len(engine.calls) == 1


def test_the_oldest_solution_is_dropped(engine: FakeEngine) -> None:
    store = solutions.Solutions(kept=2)
    for spacing in (1000, 1100, 1200, 1000):
        store.get(slits(spacing))
    assert len(engine.calls) == 4


def test_another_window_shape_is_another_solution(engine: FakeEngine) -> None:
    store = solutions.Solutions()
    for shape in ("1.5", "2", "1.5"):
        store.get(parse_view({"mode": "waves", "shape": shape}))
    assert len(engine.calls) == 2


def ask(store: solutions.Solutions, outcome: dict, spacing: int, ticket: int, page: str = "page") -> threading.Thread:
    def work() -> None:
        try:
            outcome[page, ticket] = store.get(slits(spacing), page, ticket)
        except solutions.Outdated:
            outcome[page, ticket] = "outdated"

    worker = threading.Thread(target=work)
    worker.start()
    time.sleep(0.05)
    return worker


def test_a_newer_request_stops_the_older_ones(engine: FakeEngine) -> None:
    store, outcome = solutions.Solutions(), {}
    engine.release.clear()
    workers = [ask(store, outcome, spacing, ticket) for ticket, spacing in enumerate((1000, 1100, 1200), start=1)]
    engine.release.set()
    for worker in workers:
        worker.join(5)
    assert outcome["page", 1] == outcome["page", 2] == "outdated"
    assert outcome["page", 3].startswith("solution")


def test_a_page_never_stops_the_work_of_another(engine: FakeEngine) -> None:
    store, outcome = solutions.Solutions(), {}
    engine.release.clear()
    workers = [ask(store, outcome, 1000, 1, "one"), ask(store, outcome, 1100, 2, "two")]
    engine.release.set()
    for worker in workers:
        worker.join(5)
    assert set(outcome.values()) == {"solution 1", "solution 2"}


def test_progress_is_reported_until_the_work_is_stopped(engine: FakeEngine) -> None:
    store, outcome = solutions.Solutions(), {}
    assert store.progress("page")["running"] is False
    engine.release.clear()
    worker = ask(store, outcome, 1000, 1)
    assert store.progress("page") == {"running": True, "share": 0.5, "step": 100, "expected": 200}
    store.stop("page", 2)
    worker.join(5)
    assert outcome["page", 1] == "outdated"
    assert store.progress("page")["running"] is False
