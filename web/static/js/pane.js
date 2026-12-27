import { latestOnly } from "./api.js";
import { calm, palettes } from "./boot.js";
import { charts, isPulse, loadField, loadMovie, loadStack, slowdown, viewTitle } from "./data.js";
import { button, element, fixed } from "./format.js";
import { t } from "./i18n.js";
import { chartFrame, lineChart } from "./plots.js";
import { Screen } from "./screen.js";
import { own, physicsKey } from "./state.js";

const PERIOD = 1700;
const FRAME = 45;

export class Pane {
  constructor(viewports, plots, slot, { onActivate, onChange, onPick }) {
    Object.assign(this, { slot, onChange, onPick });
    this.runField = latestOnly();
    this.runStack = latestOnly();
    this.runMovie = latestOnly();
    this.box = element("div", undefined, "viewport");
    this.canvas = element("canvas");
    this.canvas.setAttribute("aria-label", t("Picture of the wave"));
    this.head = element("div", undefined, "view-title");
    this.legend = element("div", undefined, "legend");
    this.scale = element("div", undefined, "scale");
    this.caption = element("p", undefined, "caption");
    this.problem = element("div", undefined, "problem");
    this.problem.setAttribute("role", "alert");
    this.problem.hidden = true;
    this.working = element("div", undefined, "working");
    this.working.setAttribute("role", "status");
    this.working.append(element("span"), t("Solving Maxwell's equations"));
    this.probe = element("div", undefined, "probe");
    this.probe.hidden = true;
    this.replay = button(t("Turn the light on"), () => this.playMovie(), "replay");
    const foot = element("div", undefined, "view-foot");
    foot.append(this.legend, this.scale, this.caption);
    this.view = element("div", undefined, "view");
    this.view.append(this.canvas, this.head, this.replay, this.working, foot, this.probe, this.problem);
    this.box.append(this.view);
    viewports.append(this.box);
    this.plots = element("div", undefined, "plot-row");
    plots.append(this.plots);
    this.box.addEventListener("pointerdown", () => onActivate(this));
    this.canvas.addEventListener("pointermove", (event) => this.showProbe(event));
    this.canvas.addEventListener("pointerleave", () => (this.probe.hidden = true));
    this.phase = 0;
    this.last = performance.now();
    this.playing = null;
    new ResizeObserver(() => this.fit()).observe(this.view);
    new ResizeObserver(() => this.drawCharts()).observe(this.plots);
    try {
      this.screen = new Screen(this.canvas);
    } catch {
      this.fail(t("This browser cannot draw the picture: it has no WebGL 2. Turn on hardware acceleration in its settings."));
    }
    requestAnimationFrame((now) => this.tick(now));
  }

  fail(message) {
    this.problem.textContent = message;
    this.problem.hidden = false;
  }

  async loadStack(state) {
    try {
      const wanted = structuredClone(state);
      const stack = await this.runStack((signal) => loadStack(wanted, signal));
      this.stack = stack;
      this.drawCharts();
      this.onChange(this);
    } catch {
      this.stack = null;
    }
  }

  async load(state) {
    this.state = state;
    const key = physicsKey(state);
    this.present(state);
    if (key === this.key) return this.finish();
    this.box.dataset.busy = "true";
    this.playing = null;
    const wanted = structuredClone(state);
    this.loadStack(wanted);
    try {
      const field = await this.runField((signal) => loadField(wanted, this.slot, signal));
      if (!field) return undefined;
      this.field = field;
      this.key = key;
      this.movie = null;
      this.problem.hidden = Boolean(this.screen);
      this.screen?.setField(field);
      this.fit();
    } catch (error) {
      this.field = null;
      this.key = null;
      this.fail(error.message);
    }
    this.finish();
    if (this.field && isPulse(wanted)) await this.playMovie(calm);
    return undefined;
  }

  finish() {
    this.box.dataset.busy = "false";
    this.present(this.state);
    this.drawCharts();
    this.onChange(this);
  }

  async playMovie(still = false) {
    if (!this.field) return;
    const wanted = structuredClone(this.state);
    const key = this.key;
    if (!this.movie) {
      this.replay.disabled = true;
      const movie = await this.runMovie((signal) => loadMovie(wanted, this.slot, signal)).catch(() => null);
      this.replay.disabled = false;
      if (!movie || key !== this.key) return;
      this.movie = movie;
    }
    this.playing = { started: performance.now(), at: -1, loop: isPulse(wanted) };
    if (still) {
      this.playing.held = true;
      this.showFrame(Math.floor(this.movie.meta.times.length / 2));
    }
    this.describeLight();
  }

  tick(now) {
    const passed = now - this.last;
    this.last = now;
    if (this.state?.view.moving) this.phase += (2 * Math.PI * passed) / PERIOD;
    if (this.playing && this.movie && !this.playing.held) {
      const count = this.movie.meta.times.length;
      const at = Math.floor((now - this.playing.started) / FRAME);
      if (at >= count + (this.playing.loop ? 12 : 0)) {
        this.playing = this.playing.loop ? { ...this.playing, started: now, at: -1 } : null;
        this.describeLight();
      } else if (at !== this.playing.at && at < count) {
        this.showFrame(at);
      }
    }
    if (!document.hidden && !this.box.hidden) this.draw();
    requestAnimationFrame((next) => this.tick(next));
  }

  showFrame(at) {
    this.playing.at = at;
    this.screen.setFrame(this.movie, at);
    this.caption.textContent = t("{fs} fs after turning the light on", { fs: fixed(this.movie.meta.times[at], 1) });
  }

  get brightest() {
    if (this.peakOf !== this.field) {
      this.peakOf = this.field;
      const { re, im } = this.field.arrays;
      const sizes = Float32Array.from(re, (value, n) => Math.hypot(value, im[n])).sort();
      this.peak = Math.max(sizes[Math.floor(0.998 * (sizes.length - 1))], 1e-6);
    }
    return this.peak;
  }

  look() {
    const { view } = this.state;
    return {
      phase: this.phase,
      gain: this.playing ? view.gain : view.gain / this.brightest,
      show: view.show,
      palette: view.palette,
      outline: view.outline,
      playing: Boolean(this.playing && this.movie),
    };
  }

  draw() {
    if (this.field && this.screen) this.screen.draw(this.look());
  }

  fit() {
    if (!this.field) return;
    const { width, height, spacing } = this.field.meta;
    const { clientWidth, clientHeight } = this.view;
    const scale = Math.min(clientWidth / width, clientHeight / height);
    this.canvas.style.width = `${Math.floor(width * scale)}px`;
    this.canvas.style.height = `${Math.floor(height * scale)}px`;
    const micron = scale / spacing;
    const length = [0.1, 0.2, 0.5, 1, 2, 5, 10].filter((size) => size * micron <= 130).pop() ?? 0.1;
    const bar = element("b");
    bar.style.width = `${length * micron}px`;
    this.scale.replaceChildren(bar, length < 1 ? `${1000 * length} nm` : `${length} µm`);
    this.draw();
  }

  present(state) {
    this.state = state;
    this.head.textContent = viewTitle(state);
    this.replay.hidden = !this.field || (isPulse(state) && !calm);
    this.replay.textContent = isPulse(state) ? t("Play the flash") : t("Turn the light on");
    this.describeLight();
  }

  describeLight() {
    if (!this.state) return;
    const { view } = this.state;
    const { polarisation } = own(this.state);
    const fieldName = polarisation === "s" ? t("Electric field, out of the picture") : t("Magnetic field, out of the picture");
    const swatch = (colour, text) => {
      const mark = element("i", undefined, "swatch");
      mark.style.background = colour;
      const item = element("span");
      item.append(mark, text);
      return item;
    };
    const moving = this.playing || view.show === "field";
    this.legend.replaceChildren(element("b", moving ? fieldName : t("Brightness, average over one oscillation")));
    if (moving) this.legend.append(swatch(palettes[view.palette][0], t("Positive")), swatch(palettes[view.palette][1], t("Negative")));
    else {
      this.legend.append(element("span", view.show === "decibels" ? t("one hundred-thousandth") : t("dark")));
      this.legend.append(element("i", undefined, "ramp"), element("span", t("brightest")));
    }
    if (this.playing) return;
    const still = view.show !== "field" || !view.moving;
    this.caption.textContent = still ? t("The colours show the wave. They are not the colour of the light.") : t("Slowed down {times} × 10¹⁴ times. The colours show the wave, not the colour of the light.", {
          times: slowdown(own(this.state).wavelength, PERIOD / 1000),
        });
  }

  showProbe(event) {
    if (!this.field || this.playing) return;
    const { width, height, x0, y0, spacing, materials: bodies } = this.field.meta;
    const frame = this.canvas.getBoundingClientRect();
    const i = Math.min(width - 1, Math.max(0, Math.floor(((event.clientX - frame.left) / frame.width) * width)));
    const j = Math.min(height - 1, Math.max(0, Math.floor((1 - (event.clientY - frame.top) / frame.height) * height)));
    const at = j * width + i;
    const { re, im, material } = this.field.arrays;
    const bright = re[at] ** 2 + im[at] ** 2;
    const [, n, k] = bodies[material[at]];
    const media = `n = ${fixed(n, 3)}${k > 1e-4 ? ` + ${fixed(k, 3)}i` : ""}`;
    this.probe.replaceChildren(
      element("div", `x ${fixed(x0 + i * spacing, 2)} µm, y ${fixed(y0 + j * spacing, 2)} µm`),
      element("div", isPulse(this.state) ? media : `${t("Brightness")}: ${bright.toPrecision(3)}, ${media}`),
    );
    this.probe.hidden = false;
    const host = this.view.getBoundingClientRect();
    const x = event.clientX - host.left;
    const y = event.clientY - host.top;
    this.probe.style.left = `${Math.min(x + 14, host.width - this.probe.offsetWidth - 4)}px`;
    this.probe.style.top = `${Math.max(4, y - this.probe.offsetHeight - 10)}px`;
  }

  drawCharts() {
    if (!this.state) return;
    const fresh = this.key === physicsKey(this.state) ? this.field : null;
    const wanted = charts(this.state, this.stack, fresh);
    if (!wanted.length && this.box.dataset.busy === "true") return;
    const frames = wanted.map((plan) => [plan, chartFrame(plan.title, plan.series)]);
    this.plots.replaceChildren(...frames.map(([, { figure }]) => figure));
    for (const [plan, { chart }] of frames) {
      const onPick = plan.pick && ((value) => this.onPick(this, plan.pick, value));
      lineChart(chart, { name: plan.title, ...plan, onPick });
    }
  }

  image() {
    const { width, height } = this.field.meta;
    const scale = Math.max(1, Math.floor(1800 / Math.max(width, height)));
    const size = [width * scale, height * scale];
    this.screen.draw(this.look(), size);
    const foot = 92;
    const page = element("canvas");
    page.width = size[0];
    page.height = size[1] + foot;
    const pen = page.getContext("2d");
    pen.fillStyle = "#0b0f18";
    pen.fillRect(0, 0, page.width, page.height);
    pen.drawImage(this.canvas, 0, 0);
    pen.fillStyle = "#e8edf5";
    pen.font = '600 30px "Segoe UI", Inter, "Liberation Sans", sans-serif';
    pen.fillText(viewTitle(this.state), 20, size[1] + 40);
    pen.font = '20px "Segoe UI", Inter, "Liberation Sans", sans-serif';
    pen.fillStyle = "#a3b0c5";
    pen.fillText(this.legend.querySelector("b").textContent, 20, size[1] + 72);
    const micron = scale / this.field.meta.spacing;
    pen.fillStyle = "#e8edf5";
    pen.fillRect(size[0] - 20 - micron, size[1] + 30, micron, 5);
    pen.textAlign = "right";
    pen.fillText("1 µm", size[0] - 20, size[1] + 64);
    this.draw();
    return page;
  }
}
