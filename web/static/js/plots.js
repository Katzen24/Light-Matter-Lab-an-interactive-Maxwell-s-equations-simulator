import { element } from "./format.js";

const SVG = "http://www.w3.org/2000/svg";
const GRID = "#26324a";
const AXIS = "#62718a";
const INK = "#e8edf5";
export const COLOURS = { blue: "#338ced", orange: "#e76624", green: "#00a888", grey: "#a3b0c5" };

function node(name, attributes, parent) {
  const made = document.createElementNS(SVG, name);
  for (const [key, value] of Object.entries(attributes)) made.setAttribute(key, value);
  parent?.append(made);
  return made;
}

function ticks(low, high, count) {
  const rough = (high - low) / count;
  const power = 10 ** Math.floor(Math.log10(rough));
  const step = [1, 2, 5, 10].map((m) => m * power).find((s) => s >= rough * 0.999);
  const found = [];
  for (let n = Math.ceil(low / step - 1e-9); n * step <= high + 1e-9 * step; n += 1) found.push(Number((n * step).toPrecision(12)));
  return found;
}

const label = (value) => (Math.abs(value) >= 1e4 ? value.toExponential(0) : `${value}`).replace("-", "−");

const LETTER = 5.3;

function wrapped(text, most) {
  const lines = [""];
  for (const word of text.split(" ")) {
    const line = `${lines.at(-1)} ${word}`.trim();
    if (line.length > most && lines.at(-1)) lines.push(word);
    else lines[lines.length - 1] = line;
  }
  return lines;
}

export function lineChart(host, { name, xLabel, yLabel, series, low, high, floor = 0, top, log = false, marker, dots = [], percent = false, tight = false, onPick }) {
  const width = Math.max(150, host.clientWidth);
  const height = Math.max(90, host.clientHeight);
  const lines = wrapped(xLabel, Math.floor((width - 54) / LETTER));
  const pad = { left: 44, right: 10, top: 10, bottom: 20 + 14 * lines.length };
  const right = width - pad.right;
  const base = height - pad.bottom;
  const all = series.flatMap(({ y }) => y);
  const ceiling = top ?? (Math.max(...all) * 1.05 || 1);
  const bottom = log || tight ? floor : Math.min(floor, ...all);
  const scale = (v) => (log ? Math.log10(Math.max(v, 1e-300)) : v);
  const [from, to] = [scale(bottom), scale(ceiling)];
  const across = (x) => pad.left + ((right - pad.left) * (x - low)) / (high - low);
  const up = (v) => base - ((base - pad.top) * (scale(v) - from)) / (to - from);
  const svg = node("svg", { width, height, viewBox: `0 0 ${width} ${height}`, role: "img", "aria-label": name });
  for (const value of ticks(low, high, Math.max(2, Math.floor((right - pad.left) / 62)))) {
    const x = across(value);
    node("line", { x1: x, x2: x, y1: pad.top, y2: base, stroke: GRID }, svg);
    node("text", { x, y: base + 14, "text-anchor": x > right - 14 ? "end" : "middle" }, svg).textContent = label(value);
  }
  const levels = log
    ? ticks(from, to, Math.min(to - from, Math.floor((base - pad.top) / 24))).filter(Number.isInteger).map((p) => [10 ** p, { 0: "1", 1: "10", "-1": "0.1" }[p] ?? null, p])
    : ticks(bottom, ceiling, Math.floor((base - pad.top) / 30)).map((v) => [v, percent ? `${label(Number((100 * v).toFixed(6)))} %` : label(v)]);
  for (const [value, text, power] of levels) {
    node("line", { x1: pad.left, x2: right, y1: up(value), y2: up(value), stroke: GRID }, svg);
    const mark = node("text", { x: pad.left - 5, y: up(value) + 4, "text-anchor": "end" }, svg);
    if (text) mark.textContent = text;
    else {
      mark.textContent = "10";
      node("tspan", { dy: -4, "font-size": 8.5 }, mark).textContent = `${power}`.replace("-", "−");
    }
  }
  node("line", { x1: pad.left, x2: right, y1: base, y2: base, stroke: AXIS }, svg);
  const middle = (pad.left + right) / 2;
  lines.forEach((line, n) => {
    node("text", { x: middle, y: height - 4 - 14 * (lines.length - 1 - n), "text-anchor": "middle" }, svg).textContent = line;
  });
  for (const { x, y, colour, dash } of series) {
    let pen = "M";
    const path = [];
    y.forEach((v, n) => {
      if (x[n] < low - 1e-9 || x[n] > high + 1e-9 || !Number.isFinite(v) || (log && v < bottom)) {
        pen = "M";
        return;
      }
      path.push(`${pen}${across(x[n]).toFixed(1)} ${up(v).toFixed(1)}`);
      pen = "L";
    });
    node("path", { d: path.join(""), fill: "none", stroke: colour, "stroke-width": dash ? 1.6 : 2.2, "stroke-linejoin": "round", ...(dash && { "stroke-dasharray": "5 4" }) }, svg);
  }
  if (marker !== undefined && marker >= low && marker <= high) {
    node("line", { x1: across(marker), x2: across(marker), y1: pad.top, y2: base, stroke: INK, "stroke-dasharray": "3 3" }, svg);
  }
  for (const { x, y, colour } of dots) {
    if (Number.isFinite(y) && (!log || y >= bottom)) node("circle", { cx: across(x), cy: up(y), r: 5, fill: colour, stroke: INK, "stroke-width": 1.8 }, svg);
  }
  for (const { x, y, label: mark, under } of dots) {
    if (mark && Number.isFinite(y) && y >= bottom) node("text", { x: across(x) + (under ? 0 : 9), y: up(y) + (under ? 18 : -5), "text-anchor": under ? "middle" : "start", fill: INK, class: "mark" }, svg).textContent = mark;
  }
  if (yLabel) node("text", { x: pad.left + 6, y: pad.top + 10 }, svg).textContent = yLabel;
  const cursor = node("line", { y1: pad.top, y2: base, stroke: INK, opacity: 0.7, visibility: "hidden" }, svg);
  const tip = element("div", undefined, "tip");
  tip.hidden = true;
  host.replaceChildren(svg, tip);
  const place = (event) => {
    const x = event.clientX - svg.getBoundingClientRect().left;
    return Math.min(high, Math.max(low, low + ((x - pad.left) * (high - low)) / (right - pad.left)));
  };
  svg.addEventListener("pointermove", (event) => {
    const value = place(event);
    const at = across(value);
    cursor.setAttribute("x1", at);
    cursor.setAttribute("x2", at);
    cursor.setAttribute("visibility", "visible");
    const rows = series.map(({ name: title, x, y, colour }) => {
      let n = x.findIndex((v) => v >= value);
      if (n < 0) n = x.length - 1;
      const row = element("div");
      const swatch = element("i");
      swatch.style.background = colour;
      row.append(swatch, `${title}: ${percent ? `${(100 * y[n]).toPrecision(3)} %` : y[n].toPrecision(3)}`);
      return row;
    });
    tip.replaceChildren(element("div", `${xLabel.split(",")[0]}: ${value.toPrecision(4)}`), ...rows);
    tip.hidden = false;
    tip.style.left = `${Math.min(at + 10, width - tip.offsetWidth - 4)}px`;
    if (at + 10 > width - tip.offsetWidth - 4) tip.style.left = `${Math.max(0, at - tip.offsetWidth - 10)}px`;
  });
  svg.addEventListener("pointerleave", () => {
    tip.hidden = true;
    cursor.setAttribute("visibility", "hidden");
  });
  if (onPick) {
    svg.classList.add("pickable");
    svg.addEventListener("click", (event) => onPick(place(event)));
  }
}

export function chartFrame(title, series) {
  const figure = element("figure");
  const caption = element("figcaption");
  const keys = element("span", undefined, "keys");
  for (const { name, colour, dash } of series) {
    const key = element("span");
    const line = element("i");
    line.style.borderTop = `${dash ? "2px dashed" : "3px solid"} ${colour}`;
    key.append(line, name);
    keys.append(key);
  }
  caption.append(element("b", title), keys);
  const chart = element("div", undefined, "chart");
  figure.append(caption, chart);
  return { figure, chart };
}
