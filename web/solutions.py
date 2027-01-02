from __future__ import annotations

from collections import OrderedDict
from threading import Lock

import light_engine as engine

from web.views import View

KEPT = 16


class Outdated(Exception):
    pass


class Solutions:
    def __init__(self, kept: int = KEPT) -> None:
        self._kept = kept
        self._found: OrderedDict[str, engine.Solution] = OrderedDict()
        self._tickets: OrderedDict[str, int] = OrderedDict()
        self._running: dict[str, engine.Task] = {}
        self._computing = Lock()
        self._guard = Lock()

    def _remembered(self, key: str) -> engine.Solution | None:
        with self._guard:
            if key in self._found:
                self._found.move_to_end(key)
            return self._found.get(key)

    def _register(self, page: str, ticket: int) -> None:
        with self._guard:
            if ticket > self._tickets.get(page, 0) and page in self._running:
                self._running[page].stop()
            self._tickets[page] = max(ticket, self._tickets.get(page, 0))
            self._tickets.move_to_end(page)
            while len(self._tickets) > 200:
                self._tickets.popitem(last=False)

    def stop(self, page: str, ticket: int) -> None:
        self._register(page, ticket)

    def progress(self, page: str) -> dict:
        with self._guard:
            task = self._running.get(page)
        share, step, expected = task.progress() if task else (0.0, 0, 0)
        return {"running": task is not None, "share": share, "step": step, "expected": expected}

    def _begin(self, view: View, page: str, ticket: int) -> engine.Task:
        with self._guard:
            if page and self._tickets.get(page, ticket) > ticket:
                raise Outdated
            task = view.task()
            if page:
                self._running[page] = task
            return task

    def get(self, view: View, page: str = "", ticket: int = 0) -> engine.Solution:
        key = repr((view.request(), view.shape))
        if page:
            self._register(page, ticket)
        found = self._remembered(key)
        if found:
            return found
        with self._computing:
            found = self._remembered(key)
            if found:
                return found
            task = self._begin(view, page, ticket)
            try:
                solution = view.solve(task)
            except engine.Stopped:
                raise Outdated from None
            finally:
                with self._guard:
                    self._running.pop(page, None)
            with self._guard:
                self._found[key] = solution
                while len(self._found) > self._kept:
                    self._found.popitem(last=False)
            return solution
