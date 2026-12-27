import { materials, palettes } from "./boot.js";

const VERTEX = `#version 300 es
in vec2 corner;
out vec2 place;
void main() {
  place = 0.5 * corner + 0.5;
  gl_Position = vec4(corner, 0.0, 1.0);
}`;

const FRAGMENT = `#version 300 es
precision highp float;
precision highp usampler2D;
in vec2 place;
out vec4 colour;
uniform sampler2D field;
uniform sampler2D frame;
uniform usampler2D material;
uniform vec4 tint[32];
uniform vec3 above;
uniform vec3 below;
uniform vec2 turn;
uniform float gain;
uniform int show;
uniform bool playing;
uniform bool outline;

const vec3 GROUND = vec3(0.027, 0.039, 0.067);

vec3 warm(float share) {
  vec3 low = vec3(0.45, 0.13, 0.09);
  vec3 middle = vec3(0.95, 0.52, 0.16);
  vec3 high = vec3(1.0, 0.95, 0.8);
  if (share < 0.4) return low * (share / 0.4);
  if (share < 0.75) return mix(low, middle, (share - 0.4) / 0.35);
  return mix(middle, high, (share - 0.75) / 0.25);
}

void main() {
  ivec2 size = textureSize(material, 0);
  ivec2 cell = clamp(ivec2(place * vec2(size)), ivec2(0), size - 1);
  uint here = texelFetch(material, cell, 0).r;
  vec4 body = tint[here];
  vec3 base = mix(GROUND, body.rgb, body.a);
  if (outline) {
    ivec2 last = size - 1;
    bool edge = texelFetch(material, min(cell + ivec2(1, 0), last), 0).r != here
      || texelFetch(material, min(cell + ivec2(0, 1), last), 0).r != here;
    if (edge) base = mix(base, vec3(0.72, 0.8, 0.92), 0.55);
  }
  float value;
  float bright;
  if (playing) {
    value = (texture(frame, place).r * 255.0 - 127.5) / 127.0 * gain;
    bright = value * value;
  } else {
    vec2 wave = texture(field, place).rg;
    value = dot(wave, turn) * gain;
    bright = dot(wave, wave) * gain * gain;
  }
  vec3 light;
  float cover;
  if (show == 0 || playing) {
    float strength = min(1.0, abs(value));
    light = value > 0.0 ? above : below;
    cover = pow(strength, 0.8);
    light = mix(light, vec3(1.0), 0.35 * smoothstep(0.75, 1.0, strength));
  } else {
    float share = show == 1 ? min(1.0, bright) : clamp(1.0 + log(max(bright, 1e-12)) / log(10.0) / 5.0, 0.0, 1.0);
    light = warm(share);
    cover = smoothstep(0.0, 0.25, share);
  }
  colour = vec4(mix(base, light, cover), 1.0);
}`;

const rgb = (hex) => [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16) / 255);

function compile(gl, type, source) {
  const shader = gl.createShader(type);
  gl.shaderSource(shader, source);
  gl.compileShader(shader);
  if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(shader));
  return shader;
}

export function bodyTint(key, index) {
  const body = materials.get(key);
  if (body?.ideal) return [0.62, 0.66, 0.72, 0.62];
  if (key === "gold") return [0.85, 0.66, 0.2, 0.42];
  if (body?.metal) return [0.68, 0.72, 0.78, 0.42];
  return [0.45, 0.62, 0.85, Math.min(0.34, 0.2 * Math.max(0, index - 1))];
}

export class Screen {
  constructor(canvas) {
    this.canvas = canvas;
    const gl = canvas.getContext("webgl2", { antialias: false, alpha: false });
    if (!gl) throw new Error("WebGL 2");
    this.gl = gl;
    const program = gl.createProgram();
    gl.attachShader(program, compile(gl, gl.VERTEX_SHADER, VERTEX));
    gl.attachShader(program, compile(gl, gl.FRAGMENT_SHADER, FRAGMENT));
    gl.linkProgram(program);
    gl.useProgram(program);
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
    gl.enableVertexAttribArray(gl.getAttribLocation(program, "corner"));
    gl.vertexAttribPointer(gl.getAttribLocation(program, "corner"), 2, gl.FLOAT, false, 0, 0);
    this.place = (name) => gl.getUniformLocation(program, name);
    ["field", "frame", "material"].forEach((name, unit) => gl.uniform1i(this.place(name), unit));
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
    this.textures = [gl.LINEAR, gl.LINEAR, gl.NEAREST].map((filter, unit) => {
      const texture = gl.createTexture();
      gl.activeTexture(gl.TEXTURE0 + unit);
      gl.bindTexture(gl.TEXTURE_2D, texture);
      for (const side of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D, side, filter);
      for (const side of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, side, gl.CLAMP_TO_EDGE);
      return texture;
    });
    gl.activeTexture(gl.TEXTURE1);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.R8, 1, 1, 0, gl.RED, gl.UNSIGNED_BYTE, new Uint8Array([127]));
  }

  setField({ meta, arrays }) {
    const { gl } = this;
    const { width, height } = meta;
    const pairs = new Float32Array(2 * width * height);
    for (let n = 0; n < width * height; n += 1) {
      pairs[2 * n] = arrays.re[n];
      pairs[2 * n + 1] = arrays.im[n];
    }
    gl.activeTexture(gl.TEXTURE0);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RG16F, width, height, 0, gl.RG, gl.FLOAT, pairs);
    gl.activeTexture(gl.TEXTURE2);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.R8UI, width, height, 0, gl.RED_INTEGER, gl.UNSIGNED_BYTE, Uint8Array.from(arrays.material));
    meta.materials.forEach(([key, index], at) => gl.uniform4fv(this.place(`tint[${at}]`), bodyTint(key, index)));
    this.size = [width, height];
  }

  setFrame({ meta, arrays }, at) {
    const { gl } = this;
    const { width, height } = meta;
    const part = arrays.frames.subarray(at * width * height, (at + 1) * width * height);
    gl.activeTexture(gl.TEXTURE1);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.R8, width, height, 0, gl.RED, gl.UNSIGNED_BYTE, part);
  }

  draw({ phase, gain, show, palette, outline, playing }, pixels = null) {
    const { gl, canvas } = this;
    const [width, height] = pixels ?? [canvas.clientWidth, canvas.clientHeight].map((v) => Math.max(1, Math.round(v * Math.min(2, devicePixelRatio))));
    if (canvas.width !== width || canvas.height !== height) Object.assign(canvas, { width, height });
    gl.viewport(0, 0, width, height);
    const [above, below] = palettes[palette].map(rgb);
    gl.uniform3fv(this.place("above"), above);
    gl.uniform3fv(this.place("below"), below);
    gl.uniform2f(this.place("turn"), Math.cos(phase), Math.sin(phase));
    gl.uniform1f(this.place("gain"), gain);
    gl.uniform1i(this.place("show"), ["field", "intensity", "decibels"].indexOf(show));
    gl.uniform1i(this.place("playing"), playing ? 1 : 0);
    gl.uniform1i(this.place("outline"), outline ? 1 : 0);
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
  }
}
