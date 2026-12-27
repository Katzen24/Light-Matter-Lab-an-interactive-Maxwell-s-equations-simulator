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
        self._computing = Lock()
        self._guard = Lock()

    def _remembered(self, key: str) -> engine.Solution | None:
        with self._guard:
            if key in self._found:
                self._found.move_to_end(key)
            return self._found.get(key)

    def _register(self, page: str, ticket: int) -> None:
        with self._guard:
            self._tickets[page] = max(ticket, self._tickets.get(page, 0))
            self._tickets.move_to_end(page)
            while len(self._tickets) > 200:
                self._tickets.popitem(last=False)

    def get(self, view: View, page: str = "", ticket: int = 0) -> engine.Solution:
        request = view.request()
        key = repr(request)
        if page:
            self._register(page, ticket)
        found = self._remembered(key)
        if found:
            return found
        with self._computing:
            found = self._remembered(key)
            if found:
                return found
            if page and self._tickets.get(page, ticket) > ticket:
                raise Outdated
            solution = engine.solve(*request)
            with self._guard:
                self._found[key] = solution
                while len(self._found) > self._kept:
                    self._found.popitem(last=False)
            return solution
