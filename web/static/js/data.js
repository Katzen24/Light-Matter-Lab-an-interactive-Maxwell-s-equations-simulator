import { getBuffers, getJson } from "./api.js";
import { benchTitle } from "./bench.js";
import { materials } from "./boot.js";
import { chipTitle } from "./chip.js";
import { fixed, percent } from "./format.js";
import { t } from "./i18n.js";
import { COLOURS } from "./plots.js";
import { own, readFilms, sceneOf, viewParams } from "./state.js";

const physics = (state) => viewParams(state, { look: false });
export const hasStack = (state) => ["prisms", "layers"].includes(sceneOf(state));
export const isPulse = (state) => sceneOf(state) === "pulse";
export const nameOf = (key) => materials.get(key).name;
const upper = (text) => text.charAt(0).toUpperCase() + text.slice(1);

export function inText(key) {
  const name = nameOf(key);
  return /^.[A-Z0-9]/.test(name) ? name : name.charAt(0).toLowerCase() + name.slice(1);
}

export const loadStack = (state, signal) => (hasStack(state) ? getJson("api/stack", physics(state), signal) : Promise.resolve(null));
export const loadSketch = (state, shape, slot, signal) => getBuffers("api/sketch", { ...physics(state), shape }, `${slot}-sketch`, signal);
export const loadField = (state, shape, slot, signal) => getBuffers("api/field", { ...physics(state), shape }, `${slot}-field`, signal);
export const loadMovie = (state, shape, slot, signal) => getBuffers("api/movie", { ...physics(state), shape }, `${slot}-movie`, signal);
export const isStrip = (state) => ["guide", "guides"].includes(sceneOf(state));

export function colourName(nm) {
  if (nm < 450) return t("violet");
  if (nm < 495) return t("blue");
  if (nm < 570) return t("green");
  if (nm < 590) return t("yellow");
  if (nm < 620) return t("orange");
  if (nm <= 750) return t("red");
  return t("infrared, invisible");
}

export function viewTitle(state) {
  if (state.mode === "bench") return benchTitle(state);
  if (state.mode === "chip") return chipTitle(state);
  const values = own(state);
  const nm = values.wavelength;
  switch (sceneOf(state)) {
    case "slits":
      return values.count === 1 ? t("One slit, {nm} nm", { nm }) : t("{n} slits, {nm} nm", { n: values.count, nm });
    case "grating":
      return t("Grating with a period of {period} nm", { period: values.period });
    case "lens":
      return t("Lens: {name}, {size} µm", { name: inText(values.glass), size: values.aperture });
    case "guide":
      return t("Light guide, mode {order}", { order: values.order });
    case "cylinder":
      return t("Rod: {name}, {size} nm", { name: inText(values.rod), size: 2 * values.radius });
    case "pulse":
      return t("Flash of {fs} fs, {name} below", { fs: values.duration, name: inText(values.block) });
    case "prisms":
      return t("Gap of {gap} nm at {angle}°", { gap: values.gap, angle: values.angle });
    case "guides":
      return t("Two guides {gap} nm apart", { gap: values.guide_gap });
    default: {
      const count = readFilms(values.films).length;
      const ends = { from: inText(values.incident), to: inText(values.exit) };
      if (count === 0) return upper(t("{from} to {to}", ends));
      return count === 1 ? t("One film, {from} to {to}", ends) : t("{n} films, {from} to {to}", { n: count, ...ends });
    }
  }
}

const degrees = (value) => `${fixed(value, 2)}°`;
const micron = (value) => `${fixed(value, 2)} µm`;
const nano = (value) => `${fixed(value, 0)} nm`;
const index = (value) => fixed(value, 4);
const plain = (value) => fixed(value, 2);

const ROWS = {
  reflected: [() => t("Bounces back"), percent],
  transmitted: [(state) => (sceneOf(state) === "prisms" ? t("Crosses the gap") : t("Goes through")), percent],
  absorbed: [(state) => (sceneOf(state) === "cylinder" ? t("Absorbed by the rod") : t("Absorbed or carried aside")), percent],
  picture: [() => t("Difference over the whole picture"), percent],
  through: [() => t("Gets through"), percent],
  bright: [(_, order) => t("Bright direction {order}", { order }), degrees],
  dark: [() => t("First dark direction"), degrees],
  share: [(_, order) => t("Light in direction {order}", { order }), percent],
  focus: [() => t("Focus, from the lens"), micron],
  edge_ray: [() => t("Focus of the edge rays"), micron],
  spot: [() => t("Width of the spot"), nano],
  gain: [() => t("Brightness at the focus"), (value) => `× ${plain(value)}`],
  mode_index: [() => t("Effective index"), index],
  inside: [() => t("Light inside the core"), percent],
  tail: [() => t("Reach of the tail outside"), nano],
  modes: [() => t("Modes this guide holds"), (value) => fixed(value, 0)],
  even: [() => t("Index of the even mode"), index],
  odd: [() => t("Index of the odd mode"), index],
  hop: [() => t("Distance to change guide"), micron],
  scattering: [() => t("Scattering efficiency"), plain],
  absorption: [() => t("Absorption efficiency"), (value) => fixed(Math.max(0, value), 3)],
  bench_focus: [() => t("Focus, from the lamp"), micron],
  direction: [() => t("Direction at the end"), degrees],
  leaves: [() => t("Leaves by the right"), percent],
  delay: [() => t("Delay"), (value) => `${plain(value)} fs`],
  group_index: [() => t("Group index"), index],
  phase_index: [() => t("Refractive index"), index],
};

export function describeRow(state, row) {
  const [label, show] = ROWS[row.key];
  const text = (value) => (value === null ? "" : show(value));
  return { label: label(state, row.order), ideal: text(row.ideal), exact: row.key === "picture" ? "" : text(row.exact), simulated: text(row.simulated) };
}

const find = (field, key) => field?.meta.rows.find((row) => row.key === key)?.simulated ?? NaN;

function stackCharts(state, stack, field) {
  const values = own(state);
  const [mine, other] = values.polarisation === "s" ? ["s", "p"] : ["p", "s"];
  const prisms = sceneOf(state) === "prisms";
  const lines = (curve) => {
    const absorbed = curve[`r${mine}`].map((r, n) => Math.max(0, 1 - r - curve[`t${mine}`][n]));
    const series = [
      { name: t("Bounces back"), x: curve.x, y: curve[`r${mine}`], colour: COLOURS.blue },
      { name: t("Goes through"), x: curve.x, y: curve[`t${mine}`], colour: COLOURS.orange },
    ];
    if (Math.max(...absorbed) > 1e-3) series.push({ name: t("Absorbed"), x: curve.x, y: absorbed, colour: COLOURS.green });
    return series;
  };
  const seen = (at) => [
    { x: at, y: find(field, "reflected"), colour: COLOURS.blue },
    { x: at, y: find(field, "transmitted"), colour: COLOURS.orange },
  ];
  const wide = (curve) => ({ low: curve.x[0], high: curve.x[curve.x.length - 1] });
  const byAngle = {
    title: t("Depending on the angle"),
    xLabel: t("angle, degrees"),
    series: lines(stack.curves.angle),
    low: 0,
    high: 90,
    top: 1,
    percent: true,
    marker: values.angle,
    dots: seen(values.angle),
    pick: "angle",
  };
  if (prisms) {
    const { gap } = stack.curves;
    const ways = { s: t("Electric field out of the picture (s)"), p: t("Electric field in the picture (p)") };
    const series = [
      { name: ways[mine], x: gap.x, y: gap[`t${mine}`], colour: COLOURS.orange },
      { name: ways[other], x: gap.x, y: gap[`t${other}`], colour: COLOURS.grey, dash: true },
    ];
    const dots = [{ x: values.gap, y: find(field, "transmitted"), colour: COLOURS.orange }];
    return [
      { title: t("Light that crosses, by gap"), xLabel: t("gap, nm"), series, ...wide(gap), log: true, floor: 1e-6, top: 1, marker: values.gap, dots, pick: "gap" },
      byAngle,
    ];
  }
  const { wavelength } = stack.curves;
  return [
    {
      title: t("Depending on the colour"),
      xLabel: t("wavelength, nm"),
      series: lines(wavelength),
      ...wide(wavelength),
      top: 1,
      percent: true,
      marker: values.wavelength,
      dots: seen(values.wavelength),
      pick: "wavelength",
    },
    byAngle,
  ];
}

function line(curves, key, name, colour, dash = false) {
  const [x, y] = curves[key];
  return { name, x, y, colour, dash };
}

export function benchCharts(rays, field) {
  const { sweep } = rays;
  const line_ = (key, name, colour) => {
    const known = sweep.filter((entry) => entry[key] !== null);
    return { name, x: known.map(({ wavelength }) => wavelength), y: known.map((entry) => entry[key]), colour };
  };
  const found = [];
  for (const [key, title, colour] of [["focus", t("Where each colour focuses, µm from the lamp"), COLOURS.blue], ["direction", t("Direction of each colour at the end, degrees"), COLOURS.orange]]) {
    const curve = line_(key, t("Rays"), colour);
    if (curve.y.length < 3) continue;
    const [least, most] = [Math.min(...curve.y), Math.max(...curve.y)];
    if (key === "direction" && most - least < 0.01) continue;
    const room = 0.12 * (most - least) + 1e-3;
    found.push({ title, xLabel: t("wavelength, nm"), series: [curve], low: curve.x[0], high: curve.x.at(-1), floor: least - room, top: most + room, tight: true });
  }
  if (field?.meta.curves.axis) {
    const [x, y] = field.meta.curves.axis;
    found.push({ title: t("Brightest point at each distance, waves"), xLabel: t("distance from the lamp, µm"), series: [{ name: t("Simulation"), x, y, colour: COLOURS.blue }], low: x[0], high: x.at(-1) });
  }
  return found;
}

export function charts(state, stack, field) {
  if (hasStack(state)) {
    const ready = stack?.curves[sceneOf(state) === "prisms" ? "gap" : "wavelength"];
    return ready ? stackCharts(state, stack, field) : [];
  }
  if (!field) return [];
  const { curves } = field.meta;
  const simulated = t("Simulation");
  const formula = t("Formula");
  const pair = () => [line(curves, "simulated", simulated, COLOURS.blue), line(curves, "formula", formula, COLOURS.orange, true)];
  const ends = (key) => ({ low: curves[key][0][0], high: curves[key][0].at(-1) });
  const angle = t("direction, degrees");
  switch (sceneOf(state)) {
    case "slits":
      return [{ title: t("Light sent in each direction"), xLabel: angle, series: pair(), low: -90, high: 90 }];
    case "grating":
      return [{ title: t("Light sent in each direction"), xLabel: angle, series: [line(curves, "simulated", simulated, COLOURS.blue)], low: -90, high: 90 }];
    case "lens":
      return [
        { title: t("Brightness along the axis"), xLabel: t("distance from the lens, µm"), series: [line(curves, "axis", simulated, COLOURS.blue)], ...ends("axis") },
        { title: t("Brightness across the focus"), xLabel: t("height, µm"), series: [line(curves, "across", simulated, COLOURS.blue)], ...ends("across") },
      ];
    case "guide":
      return [{ title: t("Brightness across the guide"), xLabel: t("height, µm"), series: pair(), ...ends("simulated") }];
    case "guides":
      return [
        {
          title: t("Share of the light in each guide"),
          xLabel: t("distance along the guides, µm"),
          series: [
            line(curves, "first", t("Lower guide"), COLOURS.blue),
            line(curves, "second", t("Upper guide"), COLOURS.orange),
            line(curves, "formula", t("Formula, upper guide"), COLOURS.grey, true),
          ],
          ...ends("first"),
          top: 1,
          percent: true,
        },
      ];
    case "cylinder":
      return [{ title: t("Brightness around the rod"), xLabel: t("direction around the rod, degrees"), series: pair(), low: -180, high: 180 }];
    default:
      return [
        {
          title: t("The two halves of the flash arriving"),
          xLabel: t("time, fs"),
          series: [line(curves, "free", t("Through air"), COLOURS.blue), line(curves, "slowed", t("Through the block"), COLOURS.orange)],
          ...ends("free"),
        },
      ];
  }
}

export const slowdown = (nm, seconds) => fixed((seconds * 299792458) / (nm * 1e-9) / 1e14, 1);
