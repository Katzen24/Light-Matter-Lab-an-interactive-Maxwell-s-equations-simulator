# light-matter-lab

An interactive page about light and tunnelling, computed from published equations. Place lenses and prisms on a bench and see where each ray goes. Then make the insulator of a transistor thinner, one atom at a time, and watch the electrons leak through it. That leak is the reason chips changed their materials in 2007.

The engine is written in Rust. It traces rays, solves Maxwell's equations on a grid (FDTD) and solves Schrödinger's equation for the electrons. Flask loads the engine as a Python module and serves the page. The browser draws with WebGL 2 and a 2D canvas, and KaTeX sets the formulas. Everything the page needs is in the repo, so it works without an internet connection.

> **This is version 3, an update of the light-matter-lab already published in this repository.** It is about speed and screen space. The list below says what changed.

## What is new in this update

| Area | Before | Now |
|---|---|---|
| Speed | The wave view of the default bench took 9.5 s on the test machine, and the page stayed black meanwhile | 2.2 s on the same machine, for a slightly larger picture |
| Start | Every tab began to compute as soon as it opened | The page shows the scene and waits. Nothing is solved until you press **Play** |
| Waiting | No sign of life | A small prism opens its colours as the solver advances. The percentage comes from the steps already done, and **Stop** cancels the run |
| Old requests | A request already running had to finish | A newer one stops it at once |
| Screen | Fixed windows, with empty bands around waves and tunnelling | The simulated window takes the shape of the screen. Light guides, which are long and thin, are drawn taller and the page says how much |
| Chip leakage | The readings covered part of the picture | They have their own strip below it |
| Two focuses | Two marks with no explanation | A card names the focus of each colour and says why they differ |
| Lessons | A card on top of the picture | A column next to it |
| Language | Followed the browser, with the setting inside the menu | Starts in English, with an EN and ES switch always in view |
| Checks | 41 Rust and 120 Python tests | 41 Rust and 131 Python tests, and the same 33 accuracy checks |

## Problems fixed in this update

- **Black screen in Lenses.** The wave view stayed black while the solver worked, 9.5 s for the default bench. The waves now appear after 2.2 s on the same machine, and the page shows that it is working until then.
- **Computing before being asked.** Every tab started its simulation as soon as it opened. Now nothing is solved until you press **Play**, and the same button stops the run.
- **Slow engine.** Each step read the whole grid from main memory. The solver now works in tiles that fit in the cache and uses the widest SIMD instructions of the processor. Two light guides went from 5.8 s to 1.2 s. The [time table](#time) has the other scenes.
- **Loading with no visible progress.** A loading bar with a prism follows the steps the solver has really done.
- **Panels covering the simulation.** The chip readings moved to a strip below the picture, and the lessons to a column beside it.
- **Wasted screen space.** The simulation takes the shape of the window in all five modes, and the light guides are drawn taller.
- **Language.** An EN and ES switch is always in view, with Spanish texts written by hand. The repository itself is all in English.

<details>
<summary>What the second version added to the first</summary>

| Area | First version | Second version |
|---|---|---|
| Lenses | One lens, fixed in its place | Up to eight pieces: convex, concave and flat lenses, prisms and plates. Add, drag, turn, resize and delete them, each with its own glass |
| Rays | Not available | Rays traced with Snell and Fresnel, a wave view of the same bench, and both on top of each other |
| Colour | One wavelength at a time | White light as nine colours, each with the published index of the glass |
| Chip leakage | Not available | One electron meeting the oxide, or a whole transistor losing electrons, with leakage against thickness and five real chip generations |
| Screen | Picture next to a column of text | The simulation fills the page, the side menu folds away and the explanations have their own page |
| Controls | A switch to move the wave | Pause, restart, speed, and a seed that repeats the same random crossings |
| Export | PNG and CSV | Also a PDF report with the picture, every parameter, the results and the sources |
| Share | A QR code even when the address was not known | The QR code appears only after the address has answered. Until then the page gives the local link |
| Examples and lessons | 18 examples, 6 lessons | 30 examples, 8 lessons |
| Checks | 25 accuracy checks, 27 Rust and 77 Python tests | 33 accuracy checks, 41 Rust and 120 Python tests |

</details>

Links saved with earlier versions still open if they name their view, as the shared ones do.

## The data

The outside data are the refractive indices of thirteen materials, the properties of four insulators, five chip generations and two measured leakages. All of them are small tables inside the engine, and the page shows the source of each one. There is nothing to download.

### Refractive indices

The coefficients were read from [refractiveindex.info](https://refractiveindex.info), whose database is in the public domain (CC0).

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

### Insulators and chips

| Insulator | Permittivity | Barrier | Electron mass | Source |
|---|---|---|---|---|
| Silicon dioxide, SiO₂ | 3.9 | 3.2 eV | 0.50 | [Gehring and Selberherr, 2004](https://www.iue.tuwien.ac.at/pdf/ib_2005/JB2005_Gehring_1.pdf) |
| Silicon nitride, Si₃N₄ | 7 | 2.4 eV | 0.40 | [Salmani-Jelodar et al., 2015](https://arxiv.org/abs/1502.06178) |
| Aluminium oxide, Al₂O₃ | 9 | 2.8 eV | 0.35 | the same |
| Hafnium oxide, HfO₂ | 20 | 1.5 eV | 0.11 | the same |

| Chip | Year | Insulator | Voltage | Gate length | Source |
|---|---|---|---|---|---|
| 180 nm | 1999 | 2.0 nm of SiO₂ | 1.6 V | 130 nm | [WikiChip](https://en.wikichip.org/wiki/intel/process) |
| 130 nm | 2001 | 1.5 nm of SiO₂ | 1.4 V | 60 nm | [Thompson et al., 2002](https://www.intel.com/content/dam/www/public/us/en/documents/research/2002-vol06-iss-2-intel-technology-journal.pdf) |
| 90 nm | 2003 | 1.2 nm of SiO₂ | 1.2 V | 50 nm | [Thompson et al., IEDM 2002](http://ieeexplore.ieee.org/document/1175779/) |
| 65 nm | 2005 | 1.2 nm of SiO₂ | 1.2 V | 35 nm | [WikiChip](https://en.wikichip.org/wiki/intel/process) |
| 45 nm | 2007 | Hafnium oxide that works like 1.0 nm of SiO₂ | 1.1 V | 35 nm | [Mistry et al., 2007](https://doi.org/10.1109/IEDM.2007.4418914) |

Four values are my own choices, not measurements: the highest filled electron level sits 0.1 eV above the band edge, the electron mass in the silicon is 0.26, the temperature is 300 K, and the voltage is the one across the insulator. For the 45 nm chip the hafnium thickness, 5.13 nm, comes from the published equivalent thickness and the permittivity in the table.

![A white beam crosses a lens and a prism, which opens its colours](docs/img/01-lenses-and-prism.png)

## Why this project

- Why did chips stop getting thinner insulators, and how much does one atom matter?
- When are rays enough to describe a lens, and when is the wave needed?
- What does light do at a surface where, according to ray optics, it cannot get out?
- Can one solver with no special cases reproduce Snell, Fresnel, diffraction, guided modes and tunnelling?
- How large is the error of a grid simulation, and can the page show it instead of hiding it?

In the wave views nothing is drawn from a formula. The solver only knows Maxwell's equations and the index of each material. The formulas run separately, and the page puts both numbers side by side.

## Results

The 33 checks below run in the Rust tests and behind the **Accuracy** button. They are tests against known solutions, not a proof that every scene is right.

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
| Thin beam through two lenses against the lens formulas | 1.2e-3 | 5e-3 |
| Turn of a prism against Snell, degrees | 2.1e-14 | 1e-6 |
| Light through a plate against the sum of its echoes | 7.8e-4 | 5e-3 |
| Flat barrier against the closed formula, relative | 1.2e-14 | 1e-8 |
| Electrons that cross plus electrons that bounce is 1 | 9.8e-11 | 1e-9 |
| Moving electron against the exact crossing, relative | 1.1e-2 | 2e-2 |
| Thickness that divides the leakage by ten, against the published 0.2 nm | 6.5e-3 | 2e-2 |
| Leakage against two published measurements, powers of ten | 0.42 | 0.5 |

### The leakage of real chips

![A 90 nm transistor losing electrons through 1.2 nm of oxide, next to the leakage by thickness](docs/img/02-chip-leakage.png)

| Chip | Insulator | Leakage in this model |
|---|---|---|
| 180 nm | 2.0 nm of SiO₂ | 0.061 A/cm² |
| 130 nm | 1.5 nm of SiO₂ | 10.7 A/cm² |
| 90 nm and 65 nm | 1.2 nm of SiO₂ | 239 A/cm² |
| 45 nm | 5.13 nm of HfO₂ | 18 A/cm² |

These currents are computed, not measured. Two published measurements test the model, and nothing was adjusted to match them:

| Oxide and voltage | Published | This model |
|---|---|---|
| 1.2 nm, 1 V | [100 A/cm²](https://www.electrochem.org/dl/interface/sum/sum05/IF08-05_Pg30-34.pdf) | 181 A/cm² |
| 1.5 nm, 1.2 V | [about 20 A/cm²](https://www.eecg.utoronto.ca/~najm/papers/isqed03-rafik.pdf) | 7.6 A/cm² |

The model is within a factor of three. The published voltage is the one on the gate and here it is the one across the oxide, so a gap of that size is expected.

### Time

The rays take about 10 ms, the leakage 25 ms and a moving electron 0.2 s. Time to solve a wave scene with the normal grid and a window 1.75 times as wide as high, on a 4-core 2.3 GHz Xeon:

| Scene | Second version | Now | Cells now | Steps now |
|---|---|---|---|---|
| Lens and prism on the bench | 9.5 s | 2.2 s | 1,279 × 745 | 6,120 |
| Colour filter | 9.7 s | 2.4 s | 987 × 895 | 8,640 |
| Two light guides | 5.8 s | 1.2 s | 1,948 × 199 | 7,200 |
| Gold rod | 3.0 s | 1.6 s | 1,103 × 999 | 3,808 |
| Lens | 1.6 s | 0.32 s | 741 × 489 | 2,352 |
| Gap in glass | 1.4 s | 0.67 s | 578 × 1,003 | 2,940 |
| Glass rod | 1.0 s | 0.25 s | 397 × 369 | 2,240 |
| Two slits | 0.61 s | 0.15 s | 460 × 397 | 1,200 |

The gold rod and the gap in glass now simulate a larger area, so they gain less. The solver updates between 1,300 and 3,600 million cells per second there; the second version reached between 320 and 750 million. With only two of the four cores the bench took 13.1 s before and 2.1 s after, measured before the window grew by 3%. Times vary by up to a third from one run to the next.

Docker on Linux added between 4% and 10% to two of these scenes. Docker on Windows was not measured.

Where the time went:

- **Memory, not arithmetic.** Each step read the whole grid from main memory, so extra cores waited for data. Now each core advances a tile that fits in its cache by 20 steps before moving on.
- **Double precision.** The scenes now use 32-bit numbers. Half the memory moves and twice as many cells fit in each instruction. Outside the bench, the largest relative change in the results was 2 in 10,000. On the bench, which also has a finer grid now and stops a little earlier, the focus moved by 0.4%. The checks that need more digits still use 64 bits.
- **Old instructions.** The compiler targeted every 64-bit processor ever sold. The engine now asks the processor what it supports and uses the widest instructions available.
- **Cells still in the dark.** At the start the light has not reached most of the grid. Those cells are skipped.

### What stood out

- **Two tenths of a nanometre decide.** In the model the leakage grows ten times for every 0.207 nm removed. The published slope is 0.2 nm, less than the width of one silicon atom (0.26 nm).
- **A better insulator beats a thinner one.** At 1.1 V, 5.13 nm of hafnium oxide control the channel like 1.0 nm of SiO₂ and leak about 120 times less.
- **Rays and waves need not agree.** On a bench 36 µm long, rays miss the echoes between flat faces and give the focus no width. The page shows both views and explains the difference.
- **The tunnelling numbers agree.** For a 150 nm gap at 45°, the exact answer for this beam is 52.4% and the simulation gives 52.4%. The simple formula for an endless plane wave gives 52.6%.
- **A narrow beam is not a plane wave.** At the plasmon angle of gold the plane-wave formula says that 0.65% of the light returns. The beam in the picture returns 61.6%, because it contains many directions and the dip is very narrow. The exact calculation for the same beam gives 61.7%. That is why the page has a third column.
- **Textbook formulas have limits, and the simulation shows them.** The lens maker's formula puts the focus of the example lens at 5.55 µm. The simulated focus is at 4.16 µm, between the formula and the focus of the edge rays (2.38 µm).
- **Curved metal is the hard case.** Averaging the material inside a cell works for glass. On a gold rod with the field in the plane it created false absorption, so the engine uses whole cells and a finer grid there. The absorbed share is still off: 5.9% against an exact 5.4%.

## What the page does

- **Waits for you.** Each tab opens at rest. Press Play to compute and Stop to cancel. After a change, the wave views wait for Play again; rays and chips follow at once.
- **Lenses.** Build a bench with your own pieces. Drag them, or select one and use the arrow keys.
- **Chip leakage.** Follow one electron as a wave, or thousands of them in a transistor drawn to scale. Pick a real chip or set the thickness, voltage and material.
- **Waves, light tunnelling and layers.** The scenes of the first version: slits, gratings, guides, rods, pulses, gaps in glass and thin films.
- **Explains what you see** on the Information page, with the formula, the numbers and the sources.
- **Starts from 30 examples** and teaches in eight steps with the Learn button.
- **Compares two views** side by side.
- **Exports** a PNG, a PDF report, the results as CSV and every point of the plots as CSV.
- **Shares** any view as a link, with a QR code when the address of the computer is known.
- **Speaks English and Spanish.** The switch is at the top right, and the Spanish texts are written by hand instead of translated by the browser. A test fails if any text of the page has no translation.

## Screenshots

All of them are new in this update.

The wave of the whole bench, and the loading bar while it is computed:

| | |
|---|---|
| ![The wave crosses a lens and a prism](docs/img/17-lens-waves.png) | ![A prism opens its colours as the solver advances](docs/img/16-loading.png) |

| | |
|---|---|
| ![One electron meeting 0.8 nm of oxide](docs/img/03-one-electron.png) One electron meets 0.8 nm of oxide. One in 2,550 gets through. | ![Two lenses with the menu folded](docs/img/04-two-lenses-menu-folded.png) Two lenses, with the menu folded. |
| ![Rays over the wave of the same lens](docs/img/05-rays-over-waves.png) The same lens with rays and with Maxwell's equations. | ![A concave and a convex lens widen a beam](docs/img/06-beam-expander.png) A concave and a convex lens make a beam wider. |
| ![The information page](docs/img/07-information.png) The Information page of a 90 nm chip. | ![Two chips side by side](docs/img/08-compare-chips.png) The chips of 1999 and 2003 side by side. |
| ![The lesson about chips](docs/img/09-learn.png) The lesson about the leak inside a chip. | ![Accuracy report](docs/img/10-accuracy.png) The accuracy report, measured by the running server. |
| ![The PDF report](docs/img/13-pdf-report.png) The PDF report. | ![Two light guides](docs/img/14-light-guides.png) Light moves to the next guide and comes back. |

The same page in Spanish, with the hafnium oxide of 2007:

![Leakage of a 45 nm chip with the page in Spanish](docs/img/12-spanish.png)

At the width of a phone:

![Three views at phone width](docs/img/11-phone.png)

<details>
<summary>Test run</summary>

![Rust and Python tests](docs/img/15-tests.png)

</details>

## Architecture

```mermaid
flowchart LR
    B[Browser<br>WebGL 2, KaTeX] -- HTTP --> F[Flask<br>checks parameters,<br>keeps recent solutions]
    P -. progress .-> F
    F -- Python call --> P[PyO3 module]
    P --> R[Ray tracer<br>Snell, Fresnel]
    P --> Q[Electrons<br>Schrödinger, Tsu-Esaki]
    P --> S[Scenes]
    S --> G[FDTD solver<br>Yee grid in tiles, CPML border]
    S --> E[Exact solutions<br>films, cylinder, modes]
    M[Published indices] --> G
    M --> E
    D[Published insulators<br>and chips] --> Q
    M --> R
    R --> C
    Q --> C
    G --> C[Theory next to simulation]
    E --> C
    C -- binary arrays --> B
```

```
.
├── engine/                      the Rust crate
│   ├── src/fdtd/solver.rs       the simulation: fields, probes, when to stop
│   ├── src/fdtd/tiles.rs        field updates, tile by tile
│   ├── src/fdtd/number.rs       32-bit and 64-bit numbers
│   ├── src/fdtd/media.rs        dispersive materials on the grid
│   ├── src/fdtd/pml.rs          absorbing border
│   ├── src/fdtd/source.rs       one-way beam source
│   ├── src/materials.rs         refractive indices and their sources
│   ├── src/films.rs             Fresnel and stacks of films
│   ├── src/beam.rs              a beam as a sum of plane waves
│   ├── src/bessel.rs            Bessel functions of complex argument
│   ├── src/cylinder.rs          exact scattering by a rod
│   ├── src/modes.rs             modes of one and two guides
│   ├── src/optics.rs            pieces of the bench and ray tracing
│   ├── src/barrier.rs           tunnelling current, insulators and chips
│   ├── src/packet.rs            one moving electron
│   ├── src/geometry.rs          shapes and partly filled cells
│   ├── src/measure.rs           energy flow and directions
│   ├── src/scenes.rs            the wave scenes
│   ├── src/job.rs               progress, stop and estimate of the steps left
│   ├── src/validation.rs        the 33 checks
│   ├── src/python.rs            Python bindings
│   ├── examples/checks.rs       prints the 33 checks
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
| Print the 33 checks | `cargo run --release --manifest-path engine/Cargo.toml --example checks` |
| Python tests, after a local start | `.venv/bin/pytest` or `.venv\Scripts\pytest` |
| Regenerate the reference values | `.venv/bin/python scripts/make_reference_values.py` |
| Redraw the example pictures | `.venv/bin/python scripts/make_thumbnails.py` |

## The physics and the method

### Rays and lenses

Each ray goes straight until it meets a face. There it bends by Snell's law and keeps the share that Fresnel's equations let through:

$$n_1\sin\theta_1 = n_2\sin\theta_2$$

The index of each colour comes from the published formula of the glass, so blue bends more than red without any extra rule. For lenses in line and rays close to the axis, the page also gives the focus from the matrices of paraxial optics.

### Electrons through an insulator

Inside the insulator the wave of an electron fades instead of moving. For a barrier of height $\phi$ and thickness $d$, the chance of crossing falls roughly as

$$T \propto e^{-2\kappa d}, \qquad \kappa = \frac{\sqrt{2m(\phi - E)}}{\hbar}$$

The engine does not use that shortcut for its results. It cuts the slanted barrier into thin slices and joins them exactly, and the shortcut (WKB) appears only for comparison. The current is Tsu and Esaki's sum over all the energies the electrons have at 300 K:

$$J = \frac{4\pi q\,m_D\,k_BT}{h^3}\int T(E)\,\ln\frac{1+e^{(E_F-E)/k_BT}}{1+e^{(E_F-qV-E)/k_BT}}\,dE$$

The moving electron solves Schrödinger's equation in time across the layer, with the mass of each material:

$$i\hbar\,\partial_t\psi = -\frac{\hbar^2}{2}\,\partial_x\!\left(\frac{1}{m}\,\partial_x\psi\right) + U(x)\,\psi$$

It advances with Crank and Nicolson's method, which keeps the total chance equal to 1. Up and down in the picture the wave spreads as that of a free electron, with its exact formula.

In the transistor view the number of electrons and the rate of crossings are computed. The place where each one appears is random, and the seed repeats it.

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

- R. Tsu and L. Esaki, Appl. Phys. Lett. 22, 562 (1973): the tunnelling current.
- A. Gehring and S. Selberherr, review of tunnelling models for the Minimos-NT simulator (2004): the current and the values for SiO₂.
- J. Crank and P. Nicolson, Proc. Camb. Phil. Soc. 43, 50 (1947): the time step of the electron.
- K. S. Yee, IEEE Trans. Antennas Propag. 14, 302 (1966): the grid.
- J. A. Roden and S. D. Gedney, Microw. Opt. Technol. Lett. 27, 334 (2000): the absorbing border.
- A. Taflove and S. C. Hagness, *Computational Electrodynamics*, 3rd ed.: numerical dispersion, sources and dispersive media.
- L. G. Parratt, Phys. Rev. 95, 359 (1954): the recursion for films.
- C. F. Bohren and D. R. Huffman, *Absorption and Scattering of Light by Small Particles*: scattering by a cylinder.

## Design decisions

- **Rays by default, waves one click away.** Rays answer at once while a piece moves. The wave of the whole bench takes seconds.
- **Nothing is computed until Play.** A wave scene uses every core of the computer, so the visitor decides when.
- **An honest progress bar.** The number of steps is not known in advance, because the run ends when the field settles. The engine watches how fast the change falls and estimates the rest. The bar never goes back.
- **Still Rust.** The limit was the memory, and C++ would have met the same one. The tiles and the 32-bit numbers are what made the difference.
- **The bench settles at 0.4% instead of 0.1%.** Echoes between flat faces fade slowly and hardly change the picture.
- **The electron keeps faint parts visible.** With real brightness, a chance of one in a million would be black. The page says so and has a switch for the true brightness.
- **Two dimensions.** A 3D grid with the same detail would need hundreds of times more work. In 2D a scene takes seconds and the known exact solutions still apply.
- **The exact column uses the same beam.** Comparing a narrow beam with a plane-wave formula would blame the solver for a difference that is real physics.
- **A work limit.** Heavy scenes get a coarser grid so that they finish in seconds. The panel always shows the cells per wave that were used.
- **One simulation at a time.** Each run already uses every core. A newer request from the same page stops the one in progress.
- **No `unsafe` code** in the engine. The compiler rejects it.

## Limitations

What is not modelled:

- **A complete transistor.** Only the leak through the gate insulator is here. Source to drain leakage, heat and circuits are not.
- **Imperfect insulators.** The layer is perfect and even. There are no defects, no silicon dioxide under the hafnium and no separate energy levels in the channel, and all of these exist in real chips.
- **Quantum light.** No single photons, no emission by atoms, no quantum electrodynamics. Tunnelling of light is a classical wave effect with the same mathematics as that of electrons.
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

What was tested: the Rust and Python tests, the Docker image on Linux, and the page in headless Chrome at desktop and phone width. The Windows start script, a real phone and the GitHub Actions file have not been tested. This is a teaching model, not a tool to design lenses or chips.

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
- **The Share window has no QR code.** The page could not confirm the address of the computer. Write its IPv4 address once and the code appears.
- **"A piece covers the lamp".** Move the first piece to the right.
- **A scene takes too long.** Choose the **Fast** grid. On a laptop, plug it in: battery saving slows the processor. In Docker Desktop, check that the container may use all the cores.
- **The page is slow even when nothing is computed.** The browser may be drawing without the graphics card. Turn on hardware acceleration in its settings.
- **`cargo` is missing.** Install Rust from https://rustup.rs and open a new terminal.
