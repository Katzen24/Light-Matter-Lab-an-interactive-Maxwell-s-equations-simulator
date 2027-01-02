import { element } from "./format.js";
import { t } from "./i18n.js";

const COLOURS = ["#ff4d4d", "#ff9a3d", "#ffe14d", "#57e06b", "#3fc4ff", "#5b7bff", "#a35bff"];
const LAMP = [24, 41];
const ENTER = [50, 31];
const LEAVE = [70, 29];
const WALL = 146;
const EASE = 0.3;
const FRAME = 50;
const GOODBYE = 420;
const clamp = (value) => Math.min(1, Math.max(0, value));
const between = ([x0, y0], [x1, y1], share) => [x0 + (x1 - x0) * share, y0 + (y1 - y0) * share];

function drawing(tag, attributes, parent) {
  const node = document.createElementNS("http://www.w3.org/2000/svg", tag);
  for (const [name, value] of Object.entries(attributes)) node.setAttribute(name, value);
  parent?.append(node);
  return node;
}

export class Loader {
  constructor() {
    this.box = element("div", undefined, "loader");
    this.box.setAttribute("role", "progressbar");
    this.box.setAttribute("aria-label", t("Solving Maxwell's equations"));
    this.box.setAttribute("aria-valuemin", 0);
    this.box.setAttribute("aria-valuemax", 100);
    this.box.hidden = true;
    this.paint();
    this.note = element("span", undefined, "loader-note");
    this.share = element("b");
    const line = element("div", undefined, "loader-line");
    line.append(element("span", t("Computing the light")), this.share);
    this.box.append(line, this.note);
    this.running = false;
  }

  paint() {
    const svg = drawing("svg", { viewBox: "0 0 150 58", "aria-hidden": "true" });
    const sun = drawing("g", { transform: "translate(15 45)" }, svg);
    const rays = drawing("g", { class: "loader-rays" }, sun);
    for (let n = 0; n < 8; n += 1) drawing("line", { x1: 0, y1: -9, x2: 0, y2: -12.5, transform: `rotate(${45 * n})` }, rays);
    drawing("circle", { r: 7, fill: "#ffd766" }, sun);
    this.beam = drawing("line", { x1: LAMP[0], y1: LAMP[1], x2: LAMP[0], y2: LAMP[1], stroke: "#fffbe8", "stroke-width": 2.4, "stroke-linecap": "round" }, svg);
    this.fan = COLOURS.map((colour, n) => ({
      inside: drawing("line", { stroke: colour, "stroke-width": 1, opacity: 0.8 }, svg),
      outside: drawing("polygon", { fill: colour, opacity: 0.92 }, svg),
      end: [WALL, 25 + 4.4 * n],
      exit: [LEAVE[0], LEAVE[1] - 3 + 1.1 * n],
    }));
    drawing("polygon", { points: "60,8 82,48 38,48", fill: "rgba(150,190,240,.2)", stroke: "#b9d2f3", "stroke-width": 1.3, "stroke-linejoin": "round" }, svg);
    this.box.append(svg);
  }

  start() {
    clearTimeout(this.leaving);
    Object.assign(this, { running: true, target: 0, shown: 0 });
    this.note.textContent = t("Preparing the scene");
    this.box.hidden = false;
    this.show();
    setTimeout(() => this.move(), FRAME);
  }

  report({ share, step, expected }) {
    if (!this.running) return;
    this.target = Math.max(this.target, share);
    if (step) this.note.textContent = t("step {step} of about {expected}", { step: step.toLocaleString("en-US"), expected: expected.toLocaleString("en-US") });
  }

  finish(done) {
    this.running = false;
    if (!done) {
      this.box.hidden = true;
      return;
    }
    this.shown = 1;
    this.show();
    this.leaving = setTimeout(() => (this.box.hidden = true), GOODBYE);
  }

  move() {
    if (!this.running) return;
    this.shown += (this.target - this.shown) * EASE;
    this.show();
    setTimeout(() => this.move(), FRAME);
  }

  show() {
    const { shown } = this;
    const percent = Math.floor(100 * shown + 1e-6);
    this.share.textContent = `${percent} %`;
    this.box.setAttribute("aria-valuenow", percent);
    this.box.style.setProperty("--share", shown);
    const [x, y] = between(LAMP, ENTER, clamp(shown / 0.2));
    this.beam.setAttribute("x2", x);
    this.beam.setAttribute("y2", y);
    this.fan.forEach(({ inside, outside, end, exit }, n) => {
      const across = clamp((shown - 0.2) / 0.1);
      const [u, v] = between(ENTER, exit, across);
      for (const [name, value] of Object.entries({ x1: ENTER[0], y1: ENTER[1], x2: u, y2: v })) inside.setAttribute(name, value);
      inside.style.display = across > 0 ? "" : "none";
      const first = 0.3 + 0.05 * n;
      const out = clamp((shown - first) / (0.7 - 0.05 * (COLOURS.length - 1)));
      const [p, q] = between(exit, end, out);
      const wide = 0.5 + 2.4 * out;
      outside.setAttribute("points", `${exit[0]},${exit[1] - 0.5} ${p},${q - wide} ${p},${q + wide} ${exit[0]},${exit[1] + 0.5}`);
      outside.style.display = out > 0 ? "" : "none";
    });
  }
}
