import { followField, latestOnly, stopField } from "./api.js";
import { Bench, wavelengthColour } from "./bench.js";
import { calm, palettes } from "./boot.js";
import { Chip } from "./chip.js";
import { benchCharts, charts, isPulse, isStrip, loadField, loadMovie, loadSketch, loadStack, slowdown, viewTitle } from "./data.js";
import { button, element, fixed } from "./format.js";
import { t } from "./i18n.js";
import { Loader } from "./loader.js";
import { chartFrame, lineChart } from "./plots.js";
import { Screen } from "./screen.js";
import { own, physicsKey, showsWaves } from "./state.js";

const PERIOD = 1700;
const FRAME = 45;
const SHAPES = [0.4, 4];
const MOST_CROPPED = 0.4;
const REDRAW = 250;
const LINGER = 400;

export class Pane {
  constructor(viewports, plots, slot, { onActivate, onChange, onPick, onPieces, onPlay, onSelect }) {
    Object.assign(this, { slot, onChange, onPick, live: false, computing: false, awake: 0 });
    this.runField = latestOnly();
    this.runStack = latestOnly();
    this.runSketch = latestOnly();
    this.runMovie = latestOnly();
    this.box = element("div", undefined, "viewport");
    this.canvas = element("canvas");
    this.canvas.setAttribute("aria-label", t("Picture of the wave"));
    this.overlay = element("canvas", undefined, "overlay");
    this.overlay.tabIndex = 0;
    this.overlay.setAttribute("aria-label", t("The simulation"));
    this.head = element("div", undefined, "view-title");
    this.legend = element("div", undefined, "legend");
    this.scale = element("div", undefined, "scale");
    this.caption = element("p", undefined, "caption");
    this.problem = element("div", undefined, "problem");
    this.problem.setAttribute("role", "alert");
    this.problem.hidden = true;
    this.loader = new Loader();
    this.play = button(undefined, onPlay, "start");
    this.play.append(element("i"), element("span", t("Play")));
    this.probe = element("div", undefined, "probe");
    this.probe.hidden = true;
    this.replay = button(t("Turn the light on"), () => this.playMovie(), "replay");
    const foot = element("div", undefined, "view-foot");
    foot.append(this.legend, this.scale, this.caption);
    this.view = element("div", undefined, "view");
    this.view.append(this.canvas, this.overlay, this.head, this.replay, this.loader.box, this.play, foot, this.probe, this.problem);
    this.box.append(this.view);
    viewports.append(this.box);
    this.plots = element("div", undefined, "plot-row");
    plots.append(this.plots);
    this.box.addEventListener("pointerdown", () => onActivate(this));
    this.canvas.addEventListener("pointermove", (event) => this.showProbe(event));
    this.canvas.addEventListener("pointerleave", () => (this.probe.hidden = true));
    this.bench = new Bench(this, { onPieces, onSelect });
    this.chip = new Chip(this, { onPick: (value) => this.onPick(this, "equivalent", value) });
    this.listen();
    this.phase = 0;
    this.clock = 0;
    this.last = performance.now();
    this.playing = null;
    new ResizeObserver(() => this.resize()).observe(this.view);
    new ResizeObserver(() => this.drawCharts()).observe(this.plots);
    try {
      this.screen = new Screen(this.canvas);
    } catch {
      this.fail(t("This browser cannot draw the picture: it has no WebGL 2. Turn on hardware acceleration in its settings."));
    }
    requestAnimationFrame((now) => this.tick(now));
  }

  get special() {
    return { bench: this.bench, chip: this.chip }[this.state?.mode] ?? null;
  }

  get fresh() {
    return Boolean(this.field) && this.key === physicsKey(this.state);
  }

  get idle() {
    return !this.computing && (!this.live || (showsWaves(this.state) && !this.fresh));
  }

  get ready() {
    return Boolean(this.state) && this.live && !this.computing && !this.idle && (!this.special || Boolean(this.special.data));
  }

  shape() {
    const { clientWidth, clientHeight } = this.view;
    if (!clientWidth || !clientHeight) return 2;
    const wide = this.state.mode === "bench" ? this.bench.widthShown(clientWidth, clientHeight) : clientWidth / clientHeight;
    return Math.round(20 * Math.min(SHAPES[1], Math.max(SHAPES[0], wide))) / 20;
  }

  resize() {
    this.fit();
    this.draw();
    clearTimeout(this.resizing);
    this.resizing = setTimeout(() => {
      if (this.state && this.idle && this.needsSketch() && this.sketchShape !== this.shape()) this.loadSketch(this.state);
    }, REDRAW);
  }

  listen() {
    const place = (event) => {
      const frame = this.overlay.getBoundingClientRect();
      return [event.clientX - frame.left, event.clientY - frame.top];
    };
    const { overlay, bench } = this;
    overlay.addEventListener("pointerdown", (event) => {
      if (this.state.mode === "bench" && bench.down(...place(event))) overlay.setPointerCapture(event.pointerId);
    });
    overlay.addEventListener("pointermove", (event) => {
      this.wake();
      if (this.state.mode === "bench") overlay.style.cursor = bench.move(...place(event));
      this.showProbe(event);
    });
    overlay.addEventListener("pointerleave", () => (this.probe.hidden = true));
    for (const name of ["pointerup", "pointercancel"]) overlay.addEventListener(name, () => bench.up());
    overlay.addEventListener("keydown", (event) => {
      if (this.state.mode === "bench" && bench.key(event)) event.preventDefault();
    });
  }

  needsSketch() {
    return showsWaves(this.state) && this.state.mode !== "bench";
  }

  async open(state) {
    this.live = false;
    this.halt();
    this.restart();
    await this.preview(state);
  }

  async change(state) {
    this.state = state;
    if (this.computing && this.asked !== physicsKey(state)) this.halt();
    this.present(state);
    this.loadStack(state);
    if (this.idle && this.needsSketch()) await this.loadSketch(state);
    this.onChange(this);
  }

  async preview(state) {
    this.state = state;
    this.present(state);
    this.loadStack(state);
    const work = [this.quick(state)];
    if (this.idle && this.needsSketch()) work.push(this.loadSketch(state));
    await Promise.all(work);
    this.onChange(this);
  }

  async loadSketch(state) {
    const wanted = structuredClone(state);
    const key = physicsKey(wanted);
    const shape = this.shape();
    this.sketchShape = shape;
    try {
      const sketch = await this.runSketch((signal) => loadSketch(wanted, shape, this.slot, signal));
      if (!sketch || this.computing || this.fresh || key !== physicsKey(this.state)) return;
      this.forget();
      this.drawn = sketch;
      this.drawnFor = key;
      this.screen?.setField(sketch);
      this.problem.hidden = Boolean(this.screen);
      this.fit();
    } catch (error) {
      if (key === physicsKey(this.state)) this.fail(error.message);
    }
  }

  forget() {
    Object.assign(this, { field: null, key: null, movie: null, playing: null });
  }

  async quick(state) {
    this.state = state;
    const tool = this.special;
    if (!tool) return;
    this.wake();
    if (tool === this.chip && !this.live) await tool.sketch(state);
    else await tool.load(state);
    if (this.special !== tool) return;
    if (tool.problem) this.fail(tool.problem);
    else if (this.screen || !showsWaves(this.state)) this.problem.hidden = true;
    this.wake();
    this.describeLight();
    this.drawCharts();
    this.onChange(this);
  }

  restart() {
    this.clock = 0;
    this.phase = 0;
    this.chip.restart();
    if (this.playing) this.playing = { ...this.playing, started: 0, at: -1 };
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

  halt() {
    if (!this.computing) return;
    this.computing = false;
    this.loader.finish(false);
    stopField(this.slot);
  }

  async start() {
    this.live = true;
    const { state } = this;
    this.restart();
    if (!showsWaves(state)) {
      await this.quick(state);
      return this.finish();
    }
    if (state.mode === "bench") this.quick(state);
    return this.fresh ? this.finish() : this.compute(state);
  }

  async compute(state) {
    const wanted = structuredClone(state);
    const key = physicsKey(wanted);
    const shape = this.shape();
    Object.assign(this, { computing: true, asked: key });
    this.forget();
    this.problem.hidden = Boolean(this.screen);
    this.loader.start();
    this.present(state);
    this.onChange(this);
    const unfollow = followField(this.slot, (found) => this.asked === key && this.loader.report(found));
    let failure = null;
    const field = await this.runField((signal) => loadField(wanted, shape, this.slot, signal))
      .catch((error) => {
        failure = error;
        return null;
      })
      .finally(unfollow);
    if (!this.computing || this.asked !== key) return undefined;
    this.computing = false;
    if (!field) {
      this.loader.finish(false);
      this.live = false;
      if (failure) this.fail(failure.message);
      return this.finish();
    }
    Object.assign(this, { field, key, drawn: field, drawnFor: key, solvedShape: shape });
    this.screen?.setField(field);
    this.fit();
    this.loader.finish(true);
    this.finish();
    if (isPulse(wanted)) await this.playMovie(calm);
    return undefined;
  }

  finish() {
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
      const movie = await this.runMovie((signal) => loadMovie(wanted, this.solvedShape, this.slot, signal)).catch(() => null);
      this.replay.disabled = false;
      if (!movie || key !== this.key) return;
      this.movie = movie;
    }
    this.playing = { started: this.clock, at: -1, loop: isPulse(wanted) };
    if (still) {
      this.playing.held = true;
      this.showFrame(Math.floor(this.movie.meta.times.length / 2));
    }
    this.describeLight();
  }

  tick(now) {
    const { moving = false, speed = 1 } = this.state?.view ?? {};
    const passed = moving && this.live && !this.idle ? Math.min(250, now - this.last) * speed : 0;
    this.last = now;
    this.clock += passed;
    this.phase += (2 * Math.PI * passed) / PERIOD;
    if (this.playing && this.movie && !this.playing.held) {
      const count = this.movie.meta.times.length;
      const at = Math.floor((this.clock - this.playing.started) / FRAME);
      if (at >= count + (this.playing.loop ? 12 : 0)) {
        this.playing = this.playing.loop ? { ...this.playing, started: this.clock, at: -1 } : null;
        this.describeLight();
      } else if (at !== this.playing.at && at < count) {
        this.showFrame(at);
      }
    }
    if (!document.hidden && !this.box.hidden && (passed > 0 || now < this.awake)) this.draw();
    requestAnimationFrame((next) => this.tick(next));
  }

  showFrame(at) {
    this.wake();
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
    if (!this.field) return { phase: 0, gain: 1, show: "field", palette: view.palette, outline: view.outline, playing: false };
    return {
      phase: this.phase,
      gain: this.playing ? view.gain : view.gain / this.brightest,
      show: view.show,
      palette: view.palette,
      outline: view.outline && this.state.mode !== "bench",
      playing: Boolean(this.playing && this.movie),
    };
  }

  draw() {
    if (!this.state) return;
    const waves = showsWaves(this.state);
    const tool = this.special;
    this.canvas.hidden = !waves || !this.drawn || this.drawnFor !== physicsKey(this.state) || (this.state.mode === "bench" && !this.fresh);
    this.overlay.hidden = !tool;
    if (!this.canvas.hidden && this.screen) this.screen.draw(this.look());
    if (tool) this.paint(tool);
  }

  paint(tool) {
    const { clientWidth: width, clientHeight: height } = this.view;
    if (!width || !height) return;
    const zoom = this.zoom ?? Math.min(2, devicePixelRatio);
    const size = [Math.round(width * zoom), Math.round(height * zoom)];
    if (this.overlay.width !== size[0] || this.overlay.height !== size[1]) Object.assign(this.overlay, { width: size[0], height: size[1] });
    const pen = this.overlay.getContext("2d");
    pen.setTransform(zoom, 0, 0, zoom, 0, 0);
    pen.clearRect(0, 0, width, height);
    tool.draw(pen, width, height, this.clock);
  }

  fitBench() {
    const { width, height, spacing, x0, y0 } = this.field.meta;
    const { scale, left, middle } = this.bench.layout(this.view.clientWidth, this.view.clientHeight);
    const edge = [left + (x0 - spacing / 2) * scale, middle - (y0 + (height - 0.5) * spacing) * scale];
    Object.assign(this.canvas.style, { left: `${edge[0]}px`, top: `${edge[1]}px`, transform: "none", width: `${width * spacing * scale}px`, height: `${height * spacing * scale}px` });
  }

  ruler(scale) {
    const length = [0.1, 0.2, 0.5, 1, 2, 5, 10].filter((size) => size * scale <= 130).pop() ?? 0.1;
    const bar = element("b");
    bar.style.width = `${length * scale}px`;
    this.scale.replaceChildren(bar, length < 1 ? `${1000 * length} nm` : `${length} µm`);
  }

  fit() {
    if (this.state?.mode === "chip") return this.scale.replaceChildren();
    if (this.state?.mode === "bench") {
      if (this.fresh) this.fitBench();
      this.ruler(this.bench.layout(this.view.clientWidth, this.view.clientHeight).scale);
      return undefined;
    }
    if (!this.drawn) return undefined;
    Object.assign(this.canvas.style, { left: "", top: "", transform: "" });
    const { width, height, spacing } = this.drawn.meta;
    const { clientWidth, clientHeight } = this.view;
    const across = clientWidth / width;
    const up = clientHeight / height;
    if (isStrip(this.state)) return this.stretch(across, up);
    const cropped = 1 - Math.min(across, up) / Math.max(across, up);
    const scale = cropped <= MOST_CROPPED ? Math.max(across, up) : Math.min(across, up);
    this.canvas.style.width = `${Math.ceil(width * scale)}px`;
    this.canvas.style.height = `${Math.ceil(height * scale)}px`;
    this.ruler(scale / spacing);
    this.draw();
    return undefined;
  }

  stretch(across, up) {
    const { width, height, spacing } = this.drawn.meta;
    this.canvas.style.width = `${Math.ceil(width * across)}px`;
    this.canvas.style.height = `${Math.ceil(height * up)}px`;
    this.ruler(across / spacing);
    const times = up / across;
    if (Math.abs(times - 1) > 0.05) this.scale.append(element("small", t("height drawn × {times}", { times: fixed(times, 1) })));
    this.draw();
    return undefined;
  }

  wake() {
    this.awake = performance.now() + LINGER;
  }

  present(state) {
    this.wake();
    this.state = state;
    this.head.textContent = viewTitle(state);
    this.fit();
    this.replay.hidden = !showsWaves(state) || !this.ready || (isPulse(state) && !calm);
    this.play.hidden = !this.idle;
    this.replay.textContent = isPulse(state) ? t("Play the flash") : t("Turn the light on");
    this.describeLight();
  }

  describeLight() {
    if (!this.state) return;
    this.chip.side.hidden = this.state.mode !== "chip" || this.chip.kind !== "leakage";
    this.chip.reading.hidden = this.state.mode !== "chip";
    if (this.idle || this.computing) return this.describeWaiting();
    if (this.state.mode === "chip") return this.describeChip();
    if (!showsWaves(this.state)) return this.describeRays();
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
    if (this.playing) return undefined;
    const still = view.show !== "field" || !view.moving;
    this.caption.textContent = still ? t("The colours show the wave. They are not the colour of the light.") : t("Slowed down {times} × 10¹⁴ times. The colours show the wave, not the colour of the light.", {
          times: slowdown(own(this.state).wavelength, PERIOD / 1000),
        });
    return undefined;
  }

  describeWaiting() {
    this.legend.replaceChildren();
    this.caption.textContent = this.computing ? "" : t("Nothing is running. Press Play to start.");
  }

  describeRays() {
    const { light, wavelength } = own(this.state);
    this.legend.replaceChildren(element("b", light === "white" ? t("White light, nine colours traced one by one") : t("One colour, {nm} nm", { nm: wavelength })));
    if (light === "white") {
      const ramp = element("i", undefined, "spectrum");
      const stops = Array.from({ length: 13 }, (_, n) => `rgb(${wavelengthColour(440 + 20 * n)})`);
      ramp.style.background = `linear-gradient(90deg, ${stops})`;
      this.legend.append(element("span", "440 nm"), ramp, element("span", "680 nm"));
    }
    this.caption.textContent = t("Drag a piece to move it and its round handle to turn it. The dots travel like light: slower inside glass.");
  }

  describeChip() {
    this.legend.replaceChildren();
    const leak = this.chip.kind === "leakage";
    this.caption.textContent = leak ? t("To scale. Blue dots wait in the channel, yellow ones have crossed. Their number and rhythm are computed; where each one appears is chance.") : "";
  }

  showProbe(event) {
    if (!this.fresh || this.playing || this.canvas.hidden || this.bench.drag) {
      this.probe.hidden = true;
      return;
    }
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

  plans(fresh) {
    if (this.state.mode === "chip") return this.chip.charts();
    if (this.state.mode === "bench") return this.bench.data ? benchCharts(this.bench.data, showsWaves(this.state) ? fresh : null) : [];
    return charts(this.state, this.stack, fresh);
  }

  drawCharts() {
    if (!this.state) return;
    const fresh = this.fresh ? this.field : null;
    const wanted = this.plans(fresh);
    if (!wanted.length && this.computing) return;
    const frames = wanted.map((plan) => [plan, chartFrame(plan.title, plan.series)]);
    this.plots.replaceChildren(...frames.map(([, { figure }]) => figure));
    for (const [plan, { chart }] of frames) {
      const onPick = plan.pick && ((value) => this.onPick(this, plan.pick, value));
      lineChart(chart, { name: plan.title, ...plan, onPick });
    }
  }

  snapshot() {
    const { clientWidth: width, clientHeight: height } = this.view;
    const zoom = Math.max(1, 1800 / width);
    const foot = 34;
    const page = element("canvas");
    Object.assign(page, { width: Math.round(width * zoom), height: Math.round((height + foot) * zoom) });
    const pen = page.getContext("2d");
    pen.setTransform(zoom, 0, 0, zoom, 0, 0);
    pen.fillStyle = "#070a11";
    pen.fillRect(0, 0, width, height + foot);
    if (!this.canvas.hidden) {
      const { offsetLeft, offsetTop, offsetWidth, offsetHeight } = this.canvas;
      this.screen.draw(this.look());
      pen.drawImage(this.canvas, offsetLeft, offsetTop, offsetWidth, offsetHeight);
    }
    Object.assign(this, { zoom, exporting: true });
    this.paint(this.special);
    pen.drawImage(this.overlay, 0, 0, width, height);
    Object.assign(this, { zoom: undefined, exporting: false });
    pen.fillStyle = "#e8edf5";
    pen.font = '600 15px "Segoe UI", Inter, "Liberation Sans", sans-serif';
    pen.fillText(viewTitle(this.state), 14, height + 22);
    if (this.state.mode === "bench") {
      const { scale } = this.bench.layout(width, height);
      pen.fillRect(width - 14 - 5 * scale, height + 9, 5 * scale, 3);
      pen.textAlign = "right";
      pen.font = '12px "Segoe UI", Inter, "Liberation Sans", sans-serif';
      pen.fillText("5 µm", width - 14, height + 26);
    }
    this.draw();
    return page;
  }

  image() {
    if (this.special) return this.snapshot();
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
