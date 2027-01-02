import { fromServer } from "./i18n.js";

const query = (values) => new URLSearchParams(values).toString();
const page = Math.random().toString(36).slice(2, 12);
const KINDS = { f32: [Float32Array, 4], u32: [Uint32Array, 4], u8: [Uint8Array, 1] };
const FOLLOW = 140;
let ticket = 0;

async function request(path, values, signal, options = {}) {
  const response = await fetch(values ? `${path}?${query(values)}` : path, { signal, ...options });
  if (!response.ok) {
    const problem = await response.json().catch(() => ({}));
    const error = new Error(problem.error ? fromServer(problem.error) : `HTTP ${response.status}`);
    error.outdated = response.status === 409;
    throw error;
  }
  return response;
}

export async function getJson(path, values, signal) {
  return (await request(path, values, signal)).json();
}

export async function getBlob(path, values) {
  return (await request(path, values)).blob();
}

export async function postBlob(path, body) {
  const options = { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) };
  return (await request(path, null, undefined, options)).blob();
}

export async function getBuffers(path, values, slot, signal) {
  ticket += 1;
  const data = await (await request(path, { ...values, page: `${page}-${slot}`, ticket }, signal)).arrayBuffer();
  const size = new DataView(data).getUint32(0, true);
  const meta = JSON.parse(new TextDecoder().decode(new Uint8Array(data, 4, size)));
  const arrays = {};
  let offset = 4 + size;
  for (const [name, type, length] of meta.layout) {
    const [Kind, bytes] = KINDS[type];
    arrays[name] = new Kind(data, offset, length);
    offset += bytes * length;
  }
  return { meta, arrays };
}

export function followField(slot, report) {
  const watch = async () => {
    const found = await getJson("api/progress", { page: `${page}-${slot}-field` }).catch(() => null);
    if (found?.running) report(found);
  };
  const timer = setInterval(watch, FOLLOW);
  return () => clearInterval(timer);
}

export function stopField(slot) {
  ticket += 1;
  return request(`api/stop?${query({ page: `${page}-${slot}-field`, ticket })}`, null, undefined, { method: "POST" }).catch(() => null);
}

export function latestOnly() {
  let controller = null;
  return async (work) => {
    controller?.abort();
    const mine = new AbortController();
    controller = mine;
    try {
      const result = await work(mine.signal);
      return mine.signal.aborted ? null : result;
    } catch (error) {
      if (mine.signal.aborted || error.outdated) return null;
      throw error;
    }
  };
}
