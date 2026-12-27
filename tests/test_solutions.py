from __future__ import annotations

import threading
import time

import pytest

from web import solutions
from web.views import parse_view


class FakeEngine:
    def __init__(self) -> None:
        self.calls = []
        self.release = threading.Event()
        self.release.set()

    def solve(self, *request: object) -> str:
        self.calls.append(request)
        self.release.wait(5)
        return f"solution {len(self.calls)}"


@pytest.fixture
def engine(monkeypatch: pytest.MonkeyPatch) -> FakeEngine:
    fake = FakeEngine()
    monkeypatch.setattr(solutions, "engine", fake)
    return fake


def slits(spacing: int):
    return parse_view({"spacing": str(spacing)})


def test_the_same_view_is_solved_once(engine: FakeEngine) -> None:
    store = solutions.Solutions()
    assert store.get(slits(1000)) is store.get(slits(1000))
    assert len(engine.calls) == 1


def test_the_look_does_not_solve_again(engine: FakeEngine) -> None:
    store = solutions.Solutions()
    store.get(parse_view({"gain": "2"}))
    store.get(parse_view({"gain": "3", "show": "intensity"}))
    assert len(engine.calls) == 1


def test_the_oldest_solution_is_dropped(engine: FakeEngine) -> None:
    store = solutions.Solutions(kept=2)
    for spacing in (1000, 1100, 1200, 1000):
        store.get(slits(spacing))
    assert len(engine.calls) == 4


def test_a_waiting_request_gives_way_to_a_newer_one(engine: FakeEngine) -> None:
    store = solutions.Solutions()
    engine.release.clear()
    outcome = {}

    def ask(spacing: int, ticket: int) -> None:
        try:
            outcome[ticket] = store.get(slits(spacing), "page", ticket)
        except solutions.Outdated:
            outcome[ticket] = "outdated"

    workers = []
    for ticket, spacing in enumerate((1000, 1100, 1200), start=1):
        workers.append(threading.Thread(target=ask, args=(spacing, ticket)))
        workers[-1].start()
        time.sleep(0.05)
    engine.release.set()
    for worker in workers:
        worker.join()
    assert outcome[2] == "outdated"
    assert outcome[1] == "solution 1"
    assert outcome[3] == "solution 2"
