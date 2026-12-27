from __future__ import annotations

import json
from pathlib import Path

from mpmath import besselj, bessely, diff, hankel1, mp, mpc, mpf

mp.dps = 40
TARGET = Path(__file__).resolve().parents[1] / "engine" / "tests" / "reference_values.json"


def pair(value) -> list[float]:
    value = mpc(value)
    return [float(value.real), float(value.imag)]


def bessel_values() -> list[dict]:
    points = [mpc(0.5, 0), mpc(7.3, 0), mpc(2, 3), mpc(4, 25), mpc(30, 1), mpc(0.1, 4)]
    return [{"n": n, "z": pair(z), "j": pair(besselj(n, z))} for z in points for n in (0, 1, 5, 14)]


def second_kind_values() -> list[dict]:
    return [{"n": n, "x": x, "y": float(bessely(n, mpf(x)))} for x in (0.2, 3.8317, 17.5, 62.0) for n in (0, 1, 6, 20)]


def coefficient(n: int, size, epsilon, polarised_out: bool):
    index = mp.sqrt(epsilon)
    slope = index if polarised_out else index / epsilon
    inner = diff(lambda z: besselj(n, z), index * size) / besselj(n, index * size)
    top = slope * inner * besselj(n, size) - diff(lambda x: besselj(n, x), size)
    bottom = slope * inner * hankel1(n, size) - diff(lambda x: hankel1(n, x), size)
    return top / bottom


def cylinder_values() -> list[dict]:
    found = []
    for size, epsilon in [("0.8", (2.25, 0)), ("5", (2.25, 0)), ("2", (-11.6, 1.2)), ("3", (15.0, 0.15))]:
        for name in ("s", "p"):
            terms = [coefficient(n, mpf(size), mpc(*epsilon), name == "s") for n in range(24)]
            weights = [1] + [2] * 23
            scattering = 2 / mpf(size) * sum(w * abs(a) ** 2 for w, a in zip(weights, terms, strict=True))
            absorption = 2 / mpf(size) * sum(w * (a.real - abs(a) ** 2) for w, a in zip(weights, terms, strict=True))
            found.append(
                {
                    "size": float(size),
                    "permittivity": list(map(float, epsilon)),
                    "polarisation": name,
                    "scattering": float(scattering),
                    "absorption": float(absorption),
                }
            )
    return found


def main() -> None:
    values = {"bessel": bessel_values(), "second_kind": second_kind_values(), "cylinder": cylinder_values()}
    TARGET.write_text(json.dumps(values, indent=1) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
