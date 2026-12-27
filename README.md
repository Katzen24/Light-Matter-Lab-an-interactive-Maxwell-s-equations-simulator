# light-matter-lab

An interactive page that solves Maxwell's equations and shows what light does when it meets matter. Light crosses slits, bends in glass, focuses behind a lens, travels in a guide and tunnels through a gap that no ray can cross. You change the material, the size or the colour, and the page computes the wave again and compares it with the known theory.

The engine is written in Rust. It holds a finite-difference time-domain solver (FDTD, on Yee's grid) and, separately, the exact solutions used to check it. Flask loads the engine as a Python module and serves the page. The browser draws with WebGL 2 and KaTeX. Everything the page needs is in the repo, so it works without an internet connection.

## The data

The only outside data are the refractive indices of thirteen materials, taken from the published papers or catalogues in the table below. The coefficients were read from [refractiveindex.info](https://refractiveindex.info), whose database is in the public domain (CC0). The page shows the source beside every result. There is nothing to download.

| Material | Source | Range |
|---|---|---|
| Air | Taken as vacuum, n = 1 | |
| Water | Daimon and Masumura, 2007 | 182 to 1,129 nm |
| Magnesium fluoride | Dodge, 1984, ordinary ray | 200 to 7,000 nm |
| Fused silica | Malitson, 1965 | 210 to 3,710 nm |
| BK7 and SF11 glass | SCHOTT catalogue, N-BK7 and N-SF11 | 300 or 370 to 2,500 nm |
| Sapphire | Malitson and Dodge, 1972, ordinary ray | 200 to 5,000 nm |
| Silicon nitride | Luke et al., 2015 | 310 to 5,504 nm |
| Diamond | Peter, 1923 | 226 to 760 nm |
| Titanium dioxide | Devore, 1951, rutile, ordinary ray | 430 to 1,530 nm |
| Silicon | Green, 2008 | 350 to 1,450 nm |
| Silver and gold | Johnson and Christy, 1972 | 368 to 1,937 nm |
| Aluminium | Rakic, 1995 | 365 to 1,771 nm |

A wavelength outside a range is refused with a message. A short pulse is the exception: the edges of its spectrum use the same published formula even where they pass the measured range.

![Light tunnelling through a 150 nm gap between two pieces of glass](docs/img/01-tunnelling.png)

## Why this project

- What does light do at a surface where, according to ray optics, it cannot get out?
- Can one solver with no special cases reproduce Snell, Fresnel, diffraction, guided modes and tunnelling?
- How large is the error of a grid simulation, and can the page show it instead of hiding it?

Nothing in the picture is drawn from a formula. The solver only knows Maxwell's equations and the index of each material. The formulas run separately, and the page puts both numbers side by side.

## Results

The 25 checks below run in the Rust tests and behind the **Accuracy** button. They are tests against known solutions, not a proof that every scene is right.

| Check | Error | Accepted |
|---|---|---|
| Reflected plus transmitted light is 1, mirror of 8 films, 0° to 84° | 1.6e-15 | 1e-12 |
| Films method against the closed formula for tunnelling, 60 gaps | 3.8e-15 | 1e-10 |
| Index of BK7, SF11 and silica at 587.6 nm against the catalogue | 3.8e-6 | 1e-5 |
| Bessel functions, Wronskian identity | 1.1e-15 | 1e-9 |
| Wave speed on the grid against its own dispersion formula | 4.5e-6 | 1e-5 |
| Light returned by the absorbing border, straight on | 4.6e-11 | 1e-6 |
| Light returned by the absorbing border, beam at 45° | 8.3e-8 | 1e-4 |
| Growth per step at 0.999 of the Courant limit | 1.4e-4 | 1e-3 |
| Growth per step at 1.01 of the limit, against theory | 5.3e-3 | 1e-2 |
| Glass, straight on, against Fresnel | 3.3e-4 | 1e-3 |
| Halving the cell divides the error by 4, distance to order 2 | 1.4e-2 | 1e-1 |
| Glass at 45°, both polarisations, against Fresnel | 3.0e-3 | 5e-3 |
| Energy: 1 minus reflected minus transmitted | 9.2e-6 | 1e-3 |
| Light through gaps of 40 to 800 nm against the exact beam | 8.4e-3 | 1e-2 |
| Decay rate between 600 and 800 nm, relative | 1.3e-2 | 3e-2 |
| Exact decay tends to twice the evanescent constant, relative | 3.1e-11 | 1e-6 |
| Anti-reflection film on glass, grid against films method | 8.8e-5 | 1e-3 |
| Mirror of 8 films, grid against films method | 7.1e-4 | 5e-3 |
| Gold film of 50 nm, grid against films method | 4.0e-4 | 5e-3 |
| Mode index of a nitride guide, relative | 3.8e-3 | 1e-2 |
| Distance for light to change guide, relative | 1.3e-2 | 4e-2 |
| Whole picture around a silica rod against the exact series | 4.1e-2 | 1e-1 |
| Whole picture around a gold rod, s-polarised | 3.6e-3 | 2e-2 |
| Light absorbed by that gold rod, relative | 3.0e-3 | 2e-2 |
| Delay of a 6 fs pulse in SF11 against its dispersion, relative | 2.7e-2 | 5e-2 |

Time to solve a scene with the normal grid, on a 4-core 2.3 GHz Xeon:

| Scene | Cells | Steps | Time |
|---|---|---|---|
| Two slits | 460 × 397 | 1,200 | 0.7 s |
| Glass rod | 397 × 369 | 2,240 | 1.0 s |
| Gap in glass | 426 × 751 | 2,220 | 1.4 s |
| Lens | 741 × 489 | 2,352 | 1.8 s |
| Gold rod | 505 × 1,131 | 3,276 | 3.0 s |
| Two light guides | 1,948 × 199 | 7,920 | 6.9 s |

The solver updates between 280 and 630 million cells per second on that machine.

### What stood out

- **The tunnelling numbers agree.** For a 150 nm gap at 45°, the exact answer for this beam is 52.4% and the simulation gives 52.4%. The simple formula for an endless plane wave gives 52.6%.
- **A narrow beam is not a plane wave.** At the plasmon angle of gold the plane-wave formula says that 0.65% of the light returns. The beam in the picture returns 61.6%, because it contains many directions and the dip is very narrow. The exact calculation for the same beam gives 61.7%. That is why the page has a third column.
- **Textbook formulas have limits, and the simulation shows them.** The lens maker's formula puts the focus of the example lens at 5.55 µm. The simulated focus is at 4.16 µm, between the formula and the focus of the edge rays (2.38 µm).
- **Curved metal is the hard case.** Averaging the material inside a cell works for glass. On a gold rod with the field in the plane it created false absorption, so the engine uses whole cells and a finer grid there. The absorbed share is still off: 5.9% against an exact 5.4%.

## What the page does

- **Explains what you see**, in plain words, with the formula and the numbers already in place.
- **Compares theory and simulation** in every scene, and lists the grid, the time step and the expected speed error.
- **Starts from 18 examples** in three groups: waves, tunnelling and layers.
- **Turns the light on.** The wave enters an empty scene and settles.
- **Teaches in six steps** with the Learn button, from two slits to a surface plasmon.
- **Compares two views** side by side.
- **Exports** a PNG, the results as CSV and every point of the plots as CSV.
- **Shares** any view as a link or QR code, and adapts to a phone.
- **Speaks English and Spanish.** A test fails if any text of the page has no translation.

## Screenshots

| | |
|---|---|
| ![Two slits](docs/img/02-slits.png) Two slits. The dashed line is the textbook formula. | ![A lens focusing light](docs/img/03-lens.png) A lens 6 µm wide, seen by brightness. |
| ![A glass rod](docs/img/04-glass-rod.png) A glass rod. This case has an exact solution for the whole picture. | ![Two light guides](docs/img/05-guides.png) Light moves to the next guide and comes back. |
| ![Gold film with a surface plasmon](docs/img/06-plasmon.png) A 50 nm gold film at the plasmon angle. | ![A short pulse in glass](docs/img/07-pulse.png) A 6 fs pulse. The lower half falls behind inside the glass. |
| ![Two gaps side by side](docs/img/08-compare.png) Gaps of 50 and 400 nm side by side. | ![Learn mode](docs/img/09-learn.png) The first step of the Learn mode. |
| ![Accuracy report](docs/img/10-accuracy.png) The accuracy report, measured by the running server. | ![Share dialog](docs/img/11-share.png) A shared view with its QR code. |

The same page in Spanish:

![A diffraction grating with the page in Spanish](docs/img/13-spanish.png)

At the width of a phone the picture stays on top, and the rest moves into tabs:

![Three views at phone width](docs/img/12-phone.png)

<details>
<summary>Test run</summary>

![Rust and Python tests](docs/img/14-tests.png)

</details>

## Architecture

```mermaid
flowchart LR
    B[Browser<br>WebGL 2, KaTeX] -- HTTP --> F[Flask<br>checks parameters,<br>keeps recent solutions]
    F -- Python call --> P[PyO3 module]
    P --> S[Scenes]
    S --> G[FDTD solver<br>Yee grid, CPML border]
    S --> E[Exact solutions<br>films, cylinder, modes]
    M[Published indices] --> G
    M --> E
    G --> C[Theory next to simulation]
    E --> C
    C -- binary arrays --> B
```

```
.
├── engine/                      the Rust crate
│   ├── src/fdtd/solver.rs       field updates for both polarisations
│   ├── src/fdtd/media.rs        dispersive materials on the grid
│   ├── src/fdtd/pml.rs          absorbing border
│   ├── src/fdtd/source.rs       one-way beam source
│   ├── src/materials.rs         refractive indices and their sources
│   ├── src/films.rs             Fresnel and stacks of films
│   ├── src/beam.rs              a beam as a sum of plane waves
│   ├── src/bessel.rs            Bessel functions of complex argument
│   ├── src/cylinder.rs          exact scattering by a rod
│   ├── src/modes.rs             modes of one and two guides
│   ├── src/geometry.rs          shapes and partly filled cells
│   ├── src/measure.rs           energy flow and directions
│   ├── src/scenes.rs            the nine scenes
│   ├── src/validation.rs        the 25 checks
│   ├── src/python.rs            Python bindings
│   ├── examples/checks.rs       prints the 25 checks
│   └── tests/                   Rust tests and 40-digit reference values
├── web/                         Flask app, page, JavaScript modules, translations
├── scripts/                     start scripts, reference values, example pictures
├── tests/                       Python tests
├── Dockerfile
└── docker-compose.yml
```

## Quick start

With Docker, the same command works in PowerShell and bash:

```
docker compose up --build
```

Open http://localhost:8000. The first build compiles the engine and takes a few minutes.

Without Docker you need Python 3.11 or newer and [Rust](https://rustup.rs) 1.85 or newer. On Windows, Rust also needs the Visual Studio C++ build tools.

PowerShell:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\run_local.ps1
```

macOS or Linux:

```bash
./scripts/run_local.sh
```

## Useful commands

| What | Command |
|---|---|
| Start in the background | `docker compose up --build -d` |
| Stop | `docker compose down` |
| Python tests in Docker | `docker compose --profile test run --build --rm test` |
| Rust tests | `cargo test --release --manifest-path engine/Cargo.toml` |
| Print the 25 checks | `cargo run --release --manifest-path engine/Cargo.toml --example checks` |
| Python tests, after a local start | `.venv/bin/pytest` or `.venv\Scripts\pytest` |
| Regenerate the reference values | `.venv/bin/python scripts/make_reference_values.py` |
| Redraw the example pictures | `.venv/bin/python scripts/make_thumbnails.py` |

## The physics and the method

### Maxwell's equations on a grid

When nothing changes out of the picture, Maxwell's equations split into two independent sets. With the electric field out of the picture (s):

$$\varepsilon\,\partial_t E_z = \partial_x H_y - \partial_y H_x, \qquad \mu_0\,\partial_t H_x = -\partial_y E_z, \qquad \mu_0\,\partial_t H_y = \partial_x E_z$$

The other set (p) has the magnetic field out of the picture. Yee's method stores the electric and magnetic fields half a cell and half a step apart and advances them in turn. It is stable only when the step respects the Courant limit:

$$c\,\Delta t \le \frac{1}{\sqrt{1/\Delta x^2 + 1/\Delta y^2}}$$

A test runs the solver just below and just above that limit and compares the growth with theory.

### Materials

At one wavelength, an absorbing material becomes a Drude oscillator adjusted so that the index on the grid is exactly the published one, including the effect of the finite time step. Pulses contain many colours, so there each resonance of the published dispersion formula becomes an oscillator driven by the field:

$$\ddot P + \Gamma\dot P + \omega_0^2 P = \varepsilon_0\,\Delta\varepsilon\,\omega_0^2 E$$

Only the clear materials with such a formula can be used with pulses.

### Exact solutions

- **Films.** Fresnel's coefficients at each face, combined by a recursion that does not overflow in thick or metallic layers. A test compares it with the usual matrix method.
- **Tunnelling.** With $\kappa = \frac{2\pi}{\lambda}\sqrt{n^2\sin^2\theta - 1}$, a gap $g$ and s-polarised light:

$$T = \left[1 + \left(\frac{k_x^2+\kappa^2}{2k_x\kappa}\right)^2 \sinh^2(\kappa g)\right]^{-1}$$

- **Beams.** The beam is a sum of plane waves. Each one gets its exact answer, and the sum is measured in the same window as the simulation.
- **Rods.** The series of Bessel and Hankel functions for a cylinder, the 2D relative of Mie's solution.
- **Guides.** The mode equation of a slab, solved by bisection. For two guides, the even and odd modes give the distance $L = \lambda / 2(n_\text{even} - n_\text{odd})$.

### References

- K. S. Yee, IEEE Trans. Antennas Propag. 14, 302 (1966): the grid.
- J. A. Roden and S. D. Gedney, Microw. Opt. Technol. Lett. 27, 334 (2000): the absorbing border.
- A. Taflove and S. C. Hagness, *Computational Electrodynamics*, 3rd ed.: numerical dispersion, sources and dispersive media.
- L. G. Parratt, Phys. Rev. 95, 359 (1954): the recursion for films.
- C. F. Bohren and D. R. Huffman, *Absorption and Scattering of Light by Small Particles*: scattering by a cylinder.

## Design decisions

- **Two dimensions.** A 3D grid with the same detail would need hundreds of times more work. In 2D a scene takes seconds and the known exact solutions still apply.
- **The exact column uses the same beam.** Comparing a narrow beam with a plane-wave formula would blame the solver for a difference that is real physics.
- **A work limit.** Heavy scenes get a coarser grid so that they finish in seconds. The panel always shows the cells per wave that were used.
- **One simulation at a time.** Each run already uses every core. When you move a slider, requests that became old are dropped before they start.
- **No `unsafe` code** in the engine. The compiler rejects it.

## Limitations

What is not modelled:

- **Quantum light.** No single photons, no emission by atoms, no quantum electrodynamics. Optical tunnelling is a classical wave effect with the same mathematics as the quantum one. The page does not simulate electrons.
- **Band structure.** The index of a solid is a published measurement, not something computed from its electrons.
- **Nonlinear optics.** Materials answer in proportion to the field.
- **Heat, motion, magnetic materials and crystals whose index depends on direction.** For those crystals the ordinary ray is used.
- **The third dimension.** A lens is a cylindrical lens and a rod is a long wire.
- **Metal pieces of a few nanometres**, where bulk data stop being valid.

Errors of the method:

- Light travels slightly slower on the grid. The error falls with the square of the cell, and the page shows it for each scene.
- Curved metal with the field in the plane has the largest error in the absorbed light, as described above.
- Close to the limit angle, part of the light runs along the surface and the whole picture differs from the exact one by 10% to 13%, also with a finer grid. The reflected and transmitted shares stay within 0.4 points. The absorbing border, which works worse for light nearly parallel to it, is the likely cause, but I have not isolated it.
- Large glass rods trap light for a long time. If a scene has not settled when the time limit arrives, the page says so.

What was tested: the Rust and Python tests, the Docker image on Linux, and the page in headless Chrome at desktop and phone width. The Windows start script and a real phone have not been tested.

## Environment variables

Copy `.env.example` to `.env` to change them. All are optional.

| Variable | Default | Meaning |
|---|---|---|
| `PORT` | `8000` | Port of the page |
| `THREADS` | `8` | Requests handled at the same time |
| `BIND_ADDRESS` | `0.0.0.0` | Address the Docker port is published on. `127.0.0.1` closes it to other devices |
| `HOST` | `0.0.0.0` | The same, outside Docker |
| `PUBLIC_URL` | empty | Address written in shared links. When it is empty the page looks for it |
| `COMPUTER_NAME` | empty | Name used to find the address of the computer from Docker |

The page is open to your local network by default and has no password. Visitors can look and compute, nothing else.

## Troubleshooting

- **Port 8000 is in use.** Another project may be running there. Put `PORT=8080` in `.env` and start again.
- **The picture is black or a message mentions WebGL 2.** Turn on hardware acceleration in the browser settings.
- **A phone does not open the link.** Both devices need the same Wi-Fi, not a guest network. In Windows, allow Docker or Python on private networks. If the link has the wrong address, open **The phone does not open it** in the Share window and write the IPv4 address of the computer.
- **"The published data of ... cover ..."** That material has no measurements at that wavelength. Choose another wavelength or material.
- **A scene takes too long.** Choose the **Fast** grid.
- **`cargo` is missing.** Install Rust from https://rustup.rs and open a new terminal.
