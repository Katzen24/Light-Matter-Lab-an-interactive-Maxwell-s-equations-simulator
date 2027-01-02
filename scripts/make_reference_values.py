from __future__ import annotations

import json
from pathlib import Path

from mpmath import airyai, airybi, besselj, bessely, cbrt, diff, hankel1, lu_solve, matrix, mp, mpc, mpf, sqrt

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


def slanted_barrier(height, mass, thickness, voltage, energy):
    scale, silicon = mpf("0.0380998212"), mpf("0.26")
    slope = -voltage / thickness
    stretch = cbrt(mass * slope / scale)
    offset = (height - energy) / slope

    def pair_at(x):
        z = stretch * (x + offset)
        values = (airyai(z), airybi(z))
        slopes = (stretch * airyai(z, derivative=1) / mass, stretch * airybi(z, derivative=1) / mass)
        return values, slopes

    first = sqrt(silicon * energy / scale)
    last = sqrt(silicon * (energy + voltage) / scale)
    (a0, b0), (da0, db0) = pair_at(mpf(0))
    (a1, b1), (da1, db1) = pair_at(thickness)
    left, right = mpc(0, first / silicon), mpc(0, last / silicon)
    system = matrix([[-1, a0, b0, 0], [left, da0, db0, 0], [0, a1, b1, -1], [0, da1, db1, -right]])
    answer = lu_solve(system, matrix([1, left, 0, 0]))
    return abs(answer[3]) ** 2 * last / first


def barrier_values() -> list[dict]:
    cases = [
        ("3.2", "0.5", "1.2", "1", "0.1"),
        ("3.2", "0.5", "2", "0.5", "0.3"),
        ("3.2", "0.5", "4", "2.5", "0.2"),
        ("1.5", "0.11", "5.128", "1.1", "0.05"),
        ("2.8", "0.35", "2.3", "3", "1"),
    ]
    names = ("height", "mass", "thickness", "voltage", "energy")
    return [
        dict(zip(names, map(float, case), strict=True)) | {"crossing": float(slanted_barrier(*map(mpf, case)))}
        for case in cases
    ]


def main() -> None:
    values = {
        "bessel": bessel_values(),
        "second_kind": second_kind_values(),
        "cylinder": cylinder_values(),
        "barrier": barrier_values(),
    }
    TARGET.write_text(json.dumps(values, indent=1) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
