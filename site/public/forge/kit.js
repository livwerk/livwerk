export const size = 823979;
export const create = (function() {
"use strict";
class EngineError extends Error {
  constructor(code, message, command, err) {
    super(`${command}:${message}`);
    this.code = code;
    this.command = command;
    this.detail = message;
    this.err = err ?? null;
    this.ctx = err?.ctx;
    this.hint = err?.hint;
  }
}

const NEG0 = "\u0000-0\u0000";
const NEG0_TEXT = JSON.stringify(NEG0);
const keepNeg0 = (_, v) => (v === 0 && 1 / v < 0 ? NEG0 : v);
const hasNeg0 = (v) => {
  if (typeof v === "number") return v === 0 && 1 / v < 0;
  if (v === null || typeof v !== "object") return false;
  if (typeof v.toJSON === "function") return true;
  if (Array.isArray(v)) {
    for (let i = 0; i < v.length; i++) if (hasNeg0(v[i])) return true;
    return false;
  }
  for (const k in v) if (hasNeg0(v[k])) return true;
  return false;
};
const toArgs = (args) => {
  if (args === undefined) return "null";
  if (!hasNeg0(args)) return JSON.stringify(args);
  const s = JSON.stringify(args, keepNeg0);
  return s.includes(NEG0_TEXT) ? s.replaceAll(NEG0_TEXT, "-0.0") : s;
};

const MODES = ["ground", "air", "fly", "ride"];
const fin = (x) => (Number.isFinite(x) ? x : null);
const FAST = {
  "player.info": {
    paths: ["airtime", "intent.fly", "intent.jump", "intent.move", "intent.press", "intent.rise", "intent.sprint", "mode", "position", "pressed", "prev", "since", "speed", "velocity", "walk", "yaw"],
    build(a, w) {
      if (a[0] === 0) return null;
      if ((w.pressed && a[15] > 0) || (w["intent.press"] && a[22] > 0)) return undefined;
      const o = {};
      if (w.airtime) o.airtime = fin(a[10]);
      if (w.intent) {
        const i = (o.intent = {});
        if (w["intent.fly"]) i.fly = a[21];
        if (w["intent.jump"]) i.jump = a[20];
        if (w["intent.move"]) i.move = [fin(a[16]), fin(a[17])];
        if (w["intent.rise"]) i.rise = fin(a[19]);
        if (w["intent.sprint"]) i.sprint = a[18] === 1;
      }
      if (w.mode) o.mode = MODES[a[1]];
      if (w.position) o.position = [fin(a[6]), fin(a[7]), fin(a[8])];
      if (a[12] === 1 && w.prev) o.prev = MODES[a[14]];
      if (a[12] === 1 && w.since) o.since = fin(a[13]);
      if (w.speed) o.speed = fin(a[2]);
      if (w.velocity) o.velocity = [fin(a[3]), fin(a[4]), fin(a[5])];
      if (w.walk) o.walk = a[11] === 1;
      if (w.yaw) o.yaw = fin(a[9]);
      return o;
    },
  },
};

function makeScripts(native) {
  let prof = null;
  const tally = (map, key, ms, a = 0, b = 0) => {
    const e = map.get(key) ?? [0, 0, 0, 0];
    (e[0]++, (e[1] += ms), (e[2] += a), (e[3] += b));
    map.set(key, e);
  };
  const profile = (on) => {
    const out = prof && { calls: Object.fromEntries(prof.calls), runs: Object.fromEntries(prof.runs) };
    if (on === true) prof = { calls: new Map(), runs: new Map() };
    else if (on === false) prof = null;
    return out;
  };

  let fast = false;
  const pickFast = (on) => {
    const was = fast;
    if (typeof on === "boolean") fast = on;
    return was;
  };
  const fastMemo = new Map();
  const tryFast = (name, args, paths, t0) => {
    let m = fastMemo.get(name);
    if (!m) fastMemo.set(name, (m = { dead: false, wants: new Map() }));
    if (m.dead || args === null || typeof args !== "object" || args.character === undefined) return undefined;
    for (const k in args) if (k !== "character") return undefined;
    const key = paths.join(",");
    let w = m.wants.get(key);
    if (w === undefined) {
      const known = FAST[name].paths;
      w = paths.every((p) => known.includes(p)) ? Object.fromEntries(paths.flatMap((p) => [[p, true], [p.split(".")[0], true]])) : null;
      m.wants.set(key, w);
    }
    if (w === null) return undefined;
    const json = toArgs(args);
    let a;
    try {
      a = native.stepBulk(name, json, undefined);
    } catch (e) {
      if (!String(e?.message ?? e).includes("没有批量口")) throw e;
      m.dead = true;
      return undefined;
    }
    const got = a.length === 0 ? undefined : FAST[name].build(a, w);
    if (prof) tally(prof.calls, (got === undefined ? "slow:" : "fast:") + name, native.now() - t0, json.length, a.byteLength);
    return got;
  };

  let depth = 0;
  const guard = (what) => {
    if (depth > 0) throw new Error(`脚本系统里不能用 ${what}(引擎正在这一步中间):用系统函数拿到的 step.call`);
  };

  const systems = new Map();
  const commands = new Map();
  const sync = (what, r) => {
    if (r instanceof Promise) throw new Error(`${what} 返回了 Promise:脚本系统和脚本命令的函数要是同步的`);
    return r;
  };
  const raw = (name, json, paths, t0) => {
    const got = native.stepCall(name, json, paths);
    const res = JSON.parse(got);
    if (prof) tally(prof.calls, name, native.now() - t0, json.length, got.length);
    if (res.err) throw new EngineError(res.err.code, res.err.msg, name, res.err);
    return res.ok;
  };
  const memos = new WeakMap();
  const memoOf = (component) => {
    const rev = native.stepRev(component);
    if (rev === undefined) return null;
    const slot = native.stepLocal(component, false);
    let m = memos.get(slot);
    if (!m || m.rev !== rev) memos.set(slot, (m = { rev, all: null, sent: new Map() }));
    return m;
  };
  const step = {
    dt: 0,
    time: 0,
    argsText: null,
    call(name, args, text) {
      const t0 = prof ? native.now() : 0;
      const json = typeof text === "string" ? text : toArgs(args);
      const mine = commands.get(name);
      if (mine) {
        const outer = step.argsText;
        step.argsText = json;
        try {
          return sync(`脚本命令 ${name}`, mine(typeof text === "string" ? JSON.parse(text) : (args ?? null), step)) ?? null;
        } finally {
          step.argsText = outer;
        }
      }
      return raw(name, json, undefined, t0);
    },
    pick(name, args, paths) {
      if (commands.has(name)) return step.call(name, args);
      let t0 = prof ? native.now() : 0;
      if (fast && FAST[name]) {
        const got = tryFast(name, args, paths, t0);
        if (got !== undefined) return got;
        if (prof) t0 = native.now();
      }
      return raw(name, toArgs(args), paths.join(","), t0);
    },
    states(component) {
      const m = memoOf(component);
      if (m?.all) return m.all;
      const all = step.call("script.get", { component, all: true }).all ?? {};
      if (m) m.all = all;
      return all;
    },
    state: (component, entity = "world") => step.states(component)[entity] ?? null,
    save(component, set, opts) {
      const entity = opts?.entity ?? "world";
      const m = memoOf(component);
      const wrote = () => m && ([m.rev, m.all] = [native.stepRev(component), null]);
      if (set === null) {
        step.call("script.set", { component, entity, set: null });
        m?.sent.clear();
        wrote();
        return true;
      }
      const todo = [];
      const kinds = {};
      for (const k in set) {
        if (set[k] === undefined) continue;
        const text = toArgs(set[k]);
        const kind = opts?.num?.[k];
        const key = entity + "\u0000" + k;
        const was = m?.sent.get(key);
        if (was && was[0] === text && was[1] === kind) continue;
        todo.push([k, text, key, kind]);
        if (kind !== undefined) kinds[k] = kind;
      }
      if (todo.length === 0) return false;
      const fields = todo.map((t) => JSON.stringify(t[0]) + ":" + t[1]).join(",");
      const num = Object.keys(kinds).length > 0 ? ',"num":' + JSON.stringify(kinds) : "";
      try {
        step.call("script.set", null, '{"component":' + JSON.stringify(component) + ',"entity":' + JSON.stringify(entity) + ',"set":{' + fields + "}" + num + "}");
      } catch (e) {
        m?.sent.clear();
        throw e;
      }
      if (m) for (const t of todo) m.sent.set(t[2], [t[1], t[3]]);
      wrote();
      return true;
    },
    read(component, entity = "world") {
      return step.call("state.read", { component, entity });
    },
    get(name, args) {
      if (!prof) return native.stepBulk(String(name), toArgs(args), undefined);
      const [t0, json] = [native.now(), toArgs(args)];
      const got = native.stepBulk(String(name), json, undefined);
      tally(prof.calls, "get:" + name, native.now() - t0, json.length, got.byteLength);
      return got;
    },
    put(name, args, data) {
      if (data === undefined || data === null) throw new Error(`step.put(${name}, 参数, 数):要交数(类型化数组)`);
      if (!prof) return native.stepBulk(String(name), toArgs(args), data);
      const [t0, json] = [native.now(), toArgs(args)];
      const got = native.stepBulk(String(name), json, data);
      tally(prof.calls, "put:" + name, native.now() - t0, json.length + data.byteLength, got.byteLength);
      return got;
    },
    scratch: (component) => native.stepLocal(String(component), false),
    keep: (component) => native.stepLocal(String(component), true),
    fm: Object.fromEntries(native.mathNames().split(",").map((name, op) => [name, (x, y = 0) => native.stepMath(op, x, y)])),
  };
  const system = (spec, fn) => {
    guard("engine.system");
    if (typeof fn !== "function") throw new Error("engine.system(说明, 函数):第二个参数要是函数");
    native.systemAdd(String(spec.phase), spec.order | 0, String(spec.name), spec.replace === true);
    if (typeof spec.events === "string" && spec.events !== "" && typeof native.systemGate === "function") native.systemGate(String(spec.name), spec.events);
    systems.set(String(spec.name), fn);
  };
  const state = (spec, onLoad) => {
    guard("engine.state");
    const load = typeof onLoad === "function";
    native.stateAdd(JSON.stringify(load ? { ...spec, load: true } : spec));
    if (load) commands.set("load:" + String(spec.name), (_args, step) => onLoad(step));
  };
  const command = (spec, fn) => {
    guard("engine.command");
    if (typeof fn !== "function") throw new Error("engine.command(说明, 函数):第二个参数要是函数");
    native.commandAdd(JSON.stringify(spec));
    commands.set(String(spec.name), fn);
  };
  const runSystem = (name, dt, time) => {
    const fn = systems.get(name);
    if (!fn) throw new Error(`没有脚本系统 ${name}(热更新以后没有重新登记?)`);
    step.dt = dt;
    step.time = time;
    step.argsText = null;
    const t0 = prof ? native.now() : 0;
    depth++;
    try {
      sync(`脚本系统 ${name}`, fn(step));
    } finally {
      depth--;
    }
    if (prof) tally(prof.runs, name, native.now() - t0);
  };
  const runCommand = (name, argsJson, time) => {
    try {
      const fn = commands.get(name);
      if (!fn) throw new Error(`没有脚本命令 ${name}(热更新以后没有重新登记?)`);
      step.dt = 0;
      step.time = time;
      step.argsText = argsJson;
      depth++;
      try {
        return JSON.stringify({ ok: sync(`脚本命令 ${name}`, fn(JSON.parse(argsJson), step)) ?? null });
      } finally {
        depth--;
      }
    } catch (e) {
      const msg = e instanceof EngineError ? (e.command === name ? e.detail : e.message) : String(e?.message ?? e);
      return JSON.stringify({ err: { code: e?.code ?? "script_error", msg, ctx: e?.ctx ?? undefined, hint: typeof e?.hint === "string" ? e.hint : undefined } });
    }
  };

  const view = (spec, fn) => {
    guard("engine.view");
    if (typeof fn !== "function") throw new Error("engine.view(说明, 函数):第二个参数要是函数");
    native.viewAdd(JSON.stringify(spec));
    commands.set("view:" + String(spec.name), (args, step) => fn(step, args));
  };
  const clear = () => {
    systems.clear();
    commands.clear();
    native.systemsClear();
  };
  return { step, system, state, command, view, runSystem, runCommand, clear, profile, pickFast, guard };
}

return (native, standardMath = Math) => {
  const Math = Object.create(Object.getPrototypeOf(standardMath), Object.getOwnPropertyDescriptors(standardMath));
  const engine = {
    call(name, args) {
      if (name === "__vars" && native.vars) return native.vars;
      const reply = JSON.parse(native.call(name, toArgs(args)));
      if (reply.err) throw new EngineError(reply.err.code, reply.err.msg, name, reply.err);
      return reply.ok;
    },
  };
  const show = value => typeof value === "string" ? value : value instanceof Error ? value.stack || String(value) : JSON.stringify(value) ?? String(value);
  const log = prefix => (...args) => native.log(prefix + args.map(show).join(" "));
  const console = { log: log(""), info: log(""), debug: log(""), warn: log("[warning] "), error: log("[error] ") };
  const performance = { now: () => native.now(), heap: () => JSON.parse(native.heap()) };
  const API = Object.create(null);
  const K = { api: API };
  function dispatch(command, data) {
    const args = data ? JSON.parse(data) : [];
    switch (command) {
      case "names": return Object.getOwnPropertyNames(API).join(", ");
      case "has": return Object.hasOwn(API, args[0]) ? "1" : "";
      case "missed": return String(K.missed?.() ?? "");
      case "end": K.end(); break;
      case "lined": K.lined(); break;
      case "season": K.season(); break;
      case "extract": return JSON.stringify(K.extractCode(...args));
      case "preview": return JSON.stringify(K.preview(...args));
      case "lookUp": return JSON.stringify(K.lookUp(...args));
      default: throw new Error("Unknown model operation: " + command);
    }
    return "";
  }
  function finish() {
    const builtins = { Math, Date: K.Date, console, performance, queueMicrotask: fn => void Promise.resolve().then(fn) };
    const bindings = { api: API, part: K.part, asset: K.asset, factoryModel: K.factoryModel, entry: K.entry, solo: K.solo };
    return { dispatch, bindings, builtins, meta: K.meta, lend: K.lend, sites: K.sites, all: K.all, sketch: () => { K.shading = false; } };
  }
  initialize();
  return finish();
  function initialize() {
    "use strict";
(() => {
  const host = (name, args) => engine.call("__" + name, args);
  const f = new Float64Array(1), u = new Uint32Array(f.buffer);
  const high = (x) => {
    f[0] = x;
    return u[1];
  };
  const TO_INT = 6755399441055744, INV = 6.36619772367581382433e-01, P1 = 1.57079632673412561417e+00, P1T = 6.07710050650619224932e-11, P2 = 6.07710050630396597660e-11, P2T = 2.02226624879595063154e-21, P3 = 2.02226624871116645580e-21, P3T = 8.47842766036889956997e-32;
  let a = 0, b = 0;
  const medium = (x, ix) => {
    const n = x * INV + TO_INT - TO_INT, ex = ix >>> 20;
    let r = x - n * P1, w = n * P1T, y = r - w;
    if (ex - (high(y) >>> 20 & 0x7ff) > 16) {
      let t = r;
      w = n * P2;
      r = t - w;
      w = n * P2T - (t - r - w);
      y = r - w;
      if (ex - (high(y) >>> 20 & 0x7ff) > 49) {
        t = r;
        w = n * P3;
        r = t - w;
        w = n * P3T - (t - r - w);
        y = r - w;
      }
    }
    [a, b] = [y, r - y - w];
    return n | 0;
  };
  const less = (x, k) => {
    const z = x - k * P1, y = z - k * P1T;
    [a, b] = [y, z - y - k * P1T];
    return k;
  };
  const cut = (x, ix) => {
    const s = x < 0 ? -1 : 1;
    if (ix <= 0x400f6a7a) return (ix & 0xfffff) === 0x921fb ? medium(x, ix) : less(x, s * (ix <= 0x4002d97c ? 1 : 2));
    if (ix <= 0x401c463b) return ix === 0x4012d97c || ix === 0x401921fb ? medium(x, ix) : less(x, s * (ix <= 0x4015fdbc ? 3 : 4));
    return medium(x, ix);
  };
  const ks = (x, y, whole) => {
    const z = x * x, w = z * z, r = 8.33333333332248946124e-03 + z * (-1.98412698298579493134e-04 + z * 2.75573137070700676789e-06) + z * w * (-2.50507602534068634195e-08 + z * 1.58969099521155010221e-10), v = z * x;
    return whole ? x + v * (-1.66666666666666324348e-01 + z * r) : x - (z * (0.5 * y - v * r) - y - v * -1.66666666666666324348e-01);
  };
  const kc = (x, y) => {
    const z = x * x, w = z * z, r = z * (4.16666666666666019037e-02 + z * (-1.38888888888741095749e-03 + z * 2.48015872894767294178e-05)) + w * w * (-2.75573143513906633035e-07 + z * (2.08757232129817482790e-09 + z * -1.13596475577881948265e-11)), hz = 0.5 * z, q = 1 - hz;
    return q + (1 - q - hz + (z * r - x * y));
  };
  const far = (n, x) => {
    const r = host("math", [n, x, 0]);
    return r === null ? NaN : r;
  };
  const sin = (v) => {
    const x = Number(v), ix = high(x) & 0x7fffffff;
    if (ix <= 0x3fe921fb) return ix < 0x3e500000 ? x : ks(x, 0, true);
    if (!(ix < 0x413921fb)) return far(0, x);
    const n = cut(x, ix) & 3;
    return n === 0 ? ks(a, b) : n === 1 ? kc(a, b) : n === 2 ? -ks(a, b) : -kc(a, b);
  };
  const cos = (v) => {
    const x = Number(v), ix = high(x) & 0x7fffffff;
    if (ix <= 0x3fe921fb) return ix < 0x3e46a09e ? 1 : kc(x, 0);
    if (!(ix < 0x413921fb)) return far(1, x);
    const n = cut(x, ix) & 3;
    return n === 0 ? kc(a, b) : n === 1 ? -ks(a, b) : n === 2 ? -kc(a, b) : ks(a, b);
  };
  const Y = Math.imul(0x51ed, 0xd8163841) ^ Math.imul(0x2707, 0xcb1ab31f) ^ Math.imul(0x9e37, 0x9e3779b9);
  const rand = (v) => {
    const i = typeof v === "number" && Number.isFinite(v) ? Math.max(-2147483648, Math.min(2147483647, Math.trunc(v))) : 0;
    let h = Math.imul(i, 0x8da6b343) ^ Y;
    h ^= h >>> 16;
    h = Math.imul(h, 0x7feb352d);
    h ^= h >>> 15;
    h = Math.imul(h, 0x846ca68b);
    h ^= h >>> 16;
    return (h >>> 8) / 16777216;
  };
  K.fast = { sin, cos, rand };
})();
"use strict";
(() => {
  const host = (name, args) => engine.call("__" + name, args);
  const fm = {};
  host("math_names").forEach((n, i) => {
    fm[n] = (x, y = 0) => {
      const r = host("math", [i, x, y]);
      return r === null ? NaN : r;
    };
  });
  Object.assign(fm, { sin: K.fast.sin, cos: K.fast.cos, sqrt: Math.sqrt });
  for (const n of ["sin", "cos", "tan", "asin", "acos", "atan", "exp", "log", "tanh", "cbrt", "atan2", "pow"]) Math[n] = fm[n];
  Math.random = () => {
    throw new Error("Math.random is nondeterministic. Use rand(n) for repeatable values");
  };
  const NoDate = function () {
    throw new Error("Scripts cannot read the date or time because output must be deterministic. Measure elapsed time with performance.now()");
  };
  NoDate.now = NoDate;
  K.Date = NoDate;

  const RAD = Math.PI / 180;
  const show = (v) => {
    if (typeof v !== "number") return String(v);
    if (v === Math.floor(v) && Math.abs(v) < 1e15) return String(Math.trunc(v) + 0);
    if (Number.isNaN(v)) return "NaN";
    if (!Number.isFinite(v)) return v > 0 ? "inf" : "-inf";
    const m = /^(-?)(\d)(?:\.(\d+))?e([+-]\d+)$/.exec(String(v));
    if (!m) return String(v);
    const [, sign, d0, frac = "", e] = m;
    const digits = d0 + frac;
    const exp = Number(e);
    if (exp < 0) return sign + "0." + "0".repeat(-exp - 1) + digits;
    return sign + (digits.length > exp + 1 ? digits.slice(0, exp + 1) + "." + digits.slice(exp + 1) : digits.padEnd(exp + 1, "0"));
  };
  const num = (x) => {
    if (typeof x !== "number" || !Number.isFinite(x)) throw new Error("Non-finite result (division by zero or missing variable?): " + x);
    return x === 0 ? 0 : x;
  };
  const text = (v) => {
    if (typeof v === "string") return v;
    if (typeof v === "number") return show(v);
    throw new Error("Unknown variable. Use --var or call livwerk.def first");
  };
  Object.assign(API, {
    fm,
    show,
    num,
    text,
    flag: (x) => num(x) !== 0,
    sind: (x) => fm.sin(x * RAD),
    cosd: (x) => fm.cos(x * RAD),
    tand: (x) => fm.tan(x * RAD),
    asind: (x) => fm.asin(x) / RAD,
    acosd: (x) => fm.acos(x) / RAD,
    atand: (x) => fm.atan(x) / RAD,
    atan2d: (y, x) => fm.atan2(y, x) / RAD,
    mod: (a, b) => a - b * Math.floor(a / b),
    round: (x) => Math.floor(x + 0.5),
    clamp: (x, lo, hi) => Math.min(Math.max(x, lo), hi),
    lerp: (a, b, t) => a + (b - a) * t,
    rand: K.fast.rand,
  });

  const { $edits, ...cli } = host("vars");
  const FIXED = Symbol("fixed");
  const livwerk = {
    call(name, args) {
      const own = K.quiet ? name : "+" + name;
      try {
        return engine.call(own, K.before ? K.before(name, args) : args);
      } catch (e) {
        if (!(e instanceof EngineError)) throw e;
        const more = (e.hint ? "\n  Hint: " + e.hint : "") + (e.ctx ? "\n  Context: " + JSON.stringify(e.ctx) : "");
        throw new Error(name + " failed (" + e.code + "): " + e.detail + more, { cause: e });
      }
    },
    var(name, dflt) {
      K.readInput();
      K.asked.add(name);
      return Object.hasOwn(cli, name) ? cli[name] : dflt;
    },
    echo: (t) => void host("echo", typeof t === "string" ? t : JSON.stringify(t)),
    vars(o, base) {
      const $ = {};
      K.allVars = true;
      const fixed = new Set();
      for (const [k, v] of Object.entries(o === undefined ? cli : o)) {
        if (typeof v === "number") fixed.add(k);
        else if (typeof v !== "string") throw new Error("Parameter " + k + " must be a number or string");
      }
      Object.assign($, base ?? {}, o === undefined ? cli : o);
      Object.defineProperty($, FIXED, { value: fixed });
      return $;
    },
    def($, name, v) {
      if (!$[FIXED]?.has(name)) $[name] = num(v);
    },
    repeat($, name, n, body) {
      const had = Object.hasOwn($, name);
      const old = $[name];
      const count = Math.max(0, Math.trunc(num(n)));
      for (let i = 0; i < count; i++) {
        $[name] = i;
        body();
      }
      if (had) $[name] = old;
      else delete $[name];
    },
  };
  for (const name of host("commands")) {
    const path = name.split(".");
    if (path.length < 2 || Object.hasOwn(livwerk, path[0]) && typeof livwerk[path[0]] === "function") continue;
    let at = livwerk;
    for (const seg of path.slice(0, -1)) at = at[seg] ??= {};
    at[path[path.length - 1]] = (args) => livwerk.call(name, args);
  }
  API.livwerk = API.forge = livwerk;

  K.lend = () => {
    const seen = new Set();
    const walk = (o) => {
      if (o === null || typeof o !== "object" && typeof o !== "function" || seen.has(o)) return;
      seen.add(o);
      for (const k of Reflect.ownKeys(o)) {
        const d = Object.getOwnPropertyDescriptor(o, k);
        for (const x of [d.value, d.get, d.set]) walk(x);
      }
      walk(Object.getPrototypeOf(o));
    };
    const list = [Object, Function, Array, String, Number, Boolean, Symbol, BigInt, Promise, RegExp, Error, EvalError, RangeError, ReferenceError, SyntaxError, TypeError, URIError, AggregateError, Map, Set, WeakMap, WeakSet, WeakRef, ArrayBuffer, DataView, Float64Array, Float32Array, Int32Array, Uint32Array, Int16Array, Uint16Array, Int8Array, Uint8Array, Uint8ClampedArray, BigInt64Array, BigUint64Array, Math, JSON, Reflect, Proxy];
    for (const x of [...list, [][Symbol.iterator](), new Map().entries(), new Set().entries(), ""[Symbol.iterator](), "".matchAll(/x/g), (function* () {})(), (async function* () {})(), (async () => {})]) walk(x);
    const soft = (o, keys) => {
      for (const k of keys) {
        const d = Object.getOwnPropertyDescriptor(o, k);
        if (!d?.configurable || !("value" in d)) continue;
        const set = function (v) {
          if (this === o) throw new TypeError("Built-in " + String(k) + " cannot be modified");
          Object.defineProperty(this, k, { value: v, writable: true, enumerable: true, configurable: true });
        };
        Object.defineProperty(o, k, { get: () => d.value, set, enumerable: false, configurable: false });
      }
    };
    soft(Object.prototype, Reflect.ownKeys(Object.prototype));
    soft(Function.prototype, ["toString"]);
    for (const x of seen) if (typeof x === "function" && x.prototype instanceof Error || x === Error) soft(x.prototype, Reflect.ownKeys(x.prototype));
    for (const x of seen) Object.freeze(x);
    return { ...fm };
  };
})();
K.defs = {"along":{"at":1,"keys":{"avoid":[false,"*"],"clear":[false,"n"],"count":[false,"n"],"dense":[false,"n"],"edge":[false,{"o":[{"l":"top"},{"l":"bottom"},{"l":"left"},{"l":"right"},{"l":"front"},{"l":"back"}]}],"from":[false,"n"],"offset":[false,"n"],"path":[false,{"o":[{"l":"spiral"},{"l":"ring"},{"l":"edge"},{"a":{"t":["n","n","n"]}}]}],"spacing":[false,"n"],"start":[false,"n"],"to":[false,"n"],"turns":[false,"n"],"wave":[false,"n"],"waves":[false,"n"]},"own":[]},"around":{"at":0,"keys":{"count":[true,"n"],"from":[false,"n"],"radius":[false,{"o":["n","s"]}],"span":[false,"n"]},"own":["count","from","radius","span"]},"assemble":{"at":3,"keys":{"crease":[false,"n"],"float":[false,"b"],"grain":[false,{"o":[{"o":[{"l":"top"},{"l":"bottom"},{"l":"left"},{"l":"right"},{"l":"front"},{"l":"back"}]},{"t":["n","n","n"]},{"l":"along"}]}],"grow":[false,"*"],"key":[false,{"o":["s","n"]}],"mat":[false,"*"],"noise":[false,{"o":["n",{"m":{"amount":[true,"n"],"freq":[false,"n"],"octaves":[false,"n"],"seed":[false,"n"]}}]}],"round":[false,{"o":["n",{"l":false}]}],"segs":[false,"n"],"sym":[false,"*"],"tags":[false,{"o":["s",{"a":"s"}]}],"through":[false,"b"]},"own":[]},"ball":{"keys":{"crease":[false,"n"],"float":[false,"b"],"grain":[false,{"o":[{"o":[{"l":"top"},{"l":"bottom"},{"l":"left"},{"l":"right"},{"l":"front"},{"l":"back"}]},{"t":["n","n","n"]},{"l":"along"}]}],"grow":[false,"*"],"key":[false,{"o":["s","n"]}],"mat":[false,"*"],"noise":[false,{"o":["n",{"m":{"amount":[true,"n"],"freq":[false,"n"],"octaves":[false,"n"],"seed":[false,"n"]}}]}],"radius":[true,{"o":["n",{"t":["n","n","n"]}]}],"round":[false,{"o":["n",{"l":false}]}],"segs":[false,"n"],"sym":[false,"*"],"tags":[false,{"o":["s",{"a":"s"}]}],"through":[false,"b"]},"own":["radius"],"shape":true},"bark":{"at":0,"keys":{"color":[false,{"o":["%",{"t":["n","n","n"]}]}],"dark":[false,{"o":["%",{"t":["n","n","n"]}]}],"depth":[false,"n"],"flake":[false,"n"],"gap":[false,"n"],"green":[false,"n"],"grey":[false,"n"],"length":[false,"n"],"moss":[false,{"o":["%",{"t":["n","n","n"]}]}],"ridge":[false,"n"],"seed":[false,"n"]},"own":[]},"book":{"keys":{"band":[false,"*"],"bands":[false,"n"],"board":[false,"n"],"cover":[false,"*"],"crease":[false,"n"],"float":[false,"b"],"grain":[false,{"o":[{"o":[{"l":"top"},{"l":"bottom"},{"l":"left"},{"l":"right"},{"l":"front"},{"l":"back"}]},{"t":["n","n","n"]},{"l":"along"}]}],"grow":[false,"*"],"height":[false,"n"],"key":[false,{"o":["s","n"]}],"lift":[false,"n"],"mat":[false,"*"],"noise":[false,{"o":["n",{"m":{"amount":[true,"n"],"freq":[false,"n"],"octaves":[false,"n"],"seed":[false,"n"]}}]}],"pages":[false,"*"],"paper":[false,"n"],"print":[false,"fn"],"ribbon":[false,"*"],"round":[false,{"o":["n",{"l":false}]}],"seed":[false,"n"],"segs":[false,"n"],"sheets":[false,"n"],"square":[false,"n"],"sym":[false,"*"],"tags":[false,{"o":["s",{"a":"s"}]}],"through":[false,"b"],"width":[false,"n"]},"own":["width","height","sheets","paper","board","round","square","bands","lift","ribbon","seed","print","cover","pages","band"],"shape":true},"box":{"keys":{"crease":[false,"n"],"float":[false,"b"],"grain":[false,{"o":[{"o":[{"l":"top"},{"l":"bottom"},{"l":"left"},{"l":"right"},{"l":"front"},{"l":"back"}]},{"t":["n","n","n"]},{"l":"along"}]}],"grow":[false,"*"],"key":[false,{"o":["s","n"]}],"mat":[false,"*"],"noise":[false,{"o":["n",{"m":{"amount":[true,"n"],"freq":[false,"n"],"octaves":[false,"n"],"seed":[false,"n"]}}]}],"round":[false,{"o":["n",{"l":false}]}],"segs":[false,"n"],"size":[true,{"o":["n",{"t":["n","n","n"]}]}],"sym":[false,"*"],"tags":[false,{"o":["s",{"a":"s"}]}],"through":[false,"b"]},"own":["size"],"shape":true},"cast":{"at":0,"keys":{"cloud":[false,"n"],"color":[false,{"o":["%",{"t":["n","n","n"]}]}],"cone":[false,"n"],"grit":[false,"n"],"leak":[false,"n"],"pit":[false,"n"],"pits":[false,"n"],"pock":[false,"n"],"seed":[false,"n"]},"own":[]},"cloth":{"keys":{"cell":[false,"n"],"crease":[false,"n"],"float":[false,"b"],"grain":[false,{"o":[{"o":[{"l":"top"},{"l":"bottom"},{"l":"left"},{"l":"right"},{"l":"front"},{"l":"back"}]},{"t":["n","n","n"]},{"l":"along"}]}],"grow":[false,"*"],"key":[false,{"o":["s","n"]}],"mat":[false,"*"],"noise":[false,{"o":["n",{"m":{"amount":[true,"n"],"freq":[false,"n"],"octaves":[false,"n"],"seed":[false,"n"]}}]}],"round":[false,{"o":["n",{"l":false}]}],"segs":[false,"n"],"size":[true,{"o":["n",{"t":["n","n"]}]}],"sym":[false,"*"],"tags":[false,{"o":["s",{"a":"s"}]}],"through":[false,"b"]},"own":["size","cell"],"shape":true},"cone":{"keys":{"crease":[false,"n"],"float":[false,"b"],"grain":[false,{"o":[{"o":[{"l":"top"},{"l":"bottom"},{"l":"left"},{"l":"right"},{"l":"front"},{"l":"back"}]},{"t":["n","n","n"]},{"l":"along"}]}],"grow":[false,"*"],"height":[true,"n"],"key":[false,{"o":["s","n"]}],"mat":[false,"*"],"noise":[false,{"o":["n",{"m":{"amount":[true,"n"],"freq":[false,"n"],"octaves":[false,"n"],"seed":[false,"n"]}}]}],"radius":[true,"n"],"round":[false,{"o":["n",{"l":false}]}],"segs":[false,"n"],"sym":[false,"*"],"tags":[false,{"o":["s",{"a":"s"}]}],"through":[false,"b"],"top":[false,"n"]},"own":["radius","height","top"],"shape":true},"crumb":{"at":0,"keys":{"color":[false,{"o":["%",{"t":["n","n","n"]}]}],"crust":[false,{"o":["%",{"t":["n","n","n"]}]}],"depth":[false,"n"],"fine":[false,"n"],"flour":[false,"n"],"hole":[false,"n"],"holes":[false,"n"],"seed":[false,"n"],"vein":[false,{"o":["%",{"t":["n","n","n"]}]}],"veins":[false,"n"]},"own":[]},"cyl":{"keys":{"crease":[false,"n"],"float":[false,"b"],"grain":[false,{"o":[{"o":[{"l":"top"},{"l":"bottom"},{"l":"left"},{"l":"right"},{"l":"front"},{"l":"back"}]},{"t":["n","n","n"]},{"l":"along"}]}],"grow":[false,"*"],"height":[true,"n"],"key":[false,{"o":["s","n"]}],"mat":[false,"*"],"noise":[false,{"o":["n",{"m":{"amount":[true,"n"],"freq":[false,"n"],"octaves":[false,"n"],"seed":[false,"n"]}}]}],"radius":[true,"n"],"round":[false,{"o":["n",{"l":false}]}],"segs":[false,"n"],"sym":[false,"*"],"tags":[false,{"o":["s",{"a":"s"}]}],"through":[false,"b"],"top":[false,"n"]},"own":["radius","height","top"],"shape":true},"dent":{"keys":{"base":[true,"*"],"both":[false,"b"],"crease":[false,"n"],"depth":[false,{"o":["n",{"a":{"t":["n","n","n"]}}]}],"edges":[true,{"a":{"m":{"join":[false,{"o":[{"l":0.0},{"l":1.0},{"l":2.0},{"l":"open"}]}],"line":[true,{"a":{"t":["n","n"]}}]}}}],"float":[false,"b"],"from":[true,{"o":[{"l":"top"},{"l":"bottom"},{"l":"left"},{"l":"right"},{"l":"front"},{"l":"back"}]}],"grain":[false,{"o":[{"o":[{"l":"top"},{"l":"bottom"},{"l":"left"},{"l":"right"},{"l":"front"},{"l":"back"}]},{"t":["n","n","n"]},{"l":"along"}]}],"grow":[false,"*"],"key":[false,{"o":["s","n"]}],"mat":[false,"*"],"noise":[false,{"o":["n",{"m":{"amount":[true,"n"],"freq":[false,"n"],"octaves":[false,"n"],"seed":[false,"n"]}}]}],"round":[false,{"o":["n",{"l":false}]}],"segs":[false,"n"],"sym":[false,"*"],"tags":[false,{"o":["s",{"a":"s"}]}],"through":[false,"b"]},"own":["base","from","edges","depth","both"],"shape":true},"distribute":{"at":1,"keys":{"between":[true,{"t":["*","*"]}],"margin":[false,"n"],"mode":[false,{"o":[{"l":"equalGap"},{"l":"equalCenter"},{"l":"ends"}]}]},"own":["between","margin","mode"]},"dust":{"at":1,"keys":{"amount":[false,"n"],"color":[false,{"o":["%",{"t":["n","n","n"]}]}],"slope":[false,"n"]},"own":["amount","color","slope"]},"fabric":{"at":0,"keys":{"bump":[false,"n"],"color":[false,{"o":["%",{"t":["n","n","n"]}]}],"game":[false,"*"],"gap":[false,"n"],"metal":[false,"n"],"name":[false,"s"],"slub":[false,"n"],"thread":[false,"n"],"twill":[false,"n"],"weft":[false,{"o":["%",{"t":["n","n","n"]}]}]},"own":[]},"faces":{"at":1,"keys":{"mm":[false,"n"],"tiled":[false,"b"],"width":[false,"n"]},"own":["mm","tiled","width"]},"fade":{"at":1,"keys":{"amount":[false,"n"],"color":[false,{"o":["%",{"t":["n","n","n"]}]}],"direction":[false,{"o":[{"l":"top"},{"l":"bottom"}]}],"reach":[false,"n"]},"own":["amount","color","direction","reach"]},"fill":{"keys":{"crease":[false,"n"],"edges":[true,{"a":"*"}],"face":[false,{"o":[{"o":[{"l":"top"},{"l":"bottom"},{"l":"left"},{"l":"right"},{"l":"front"},{"l":"back"}]},{"t":["n","n","n"]}]}],"float":[false,"b"],"grain":[false,{"o":[{"o":[{"l":"top"},{"l":"bottom"},{"l":"left"},{"l":"right"},{"l":"front"},{"l":"back"}]},{"t":["n","n","n"]},{"l":"along"}]}],"grow":[false,"*"],"key":[false,{"o":["s","n"]}],"mat":[false,"*"],"noise":[false,{"o":["n",{"m":{"amount":[true,"n"],"freq":[false,"n"],"octaves":[false,"n"],"seed":[false,"n"]}}]}],"round":[false,{"o":["n",{"l":false}]}],"segs":[false,"n"],"smooth":[false,{"o":[{"l":0.0},{"l":1.0},{"l":2.0}]}],"sym":[false,"*"],"tags":[false,{"o":["s",{"a":"s"}]}],"thick":[false,"n"],"through":[false,"b"]},"own":["edges","smooth","thick","face"],"shape":true},"film":{"at":0,"keys":{"fps":[false,"n"],"hdr":[false,"b"],"shutter":[false,"n"],"size":[false,{"t":["n","n"]}],"sound":[false,{"o":["s",{"m":{"from":[false,"n"],"gain":[false,"n"],"path":[true,"s"]}}]}],"spp":[false,"n"]},"own":["fps","hdr","shutter","size","sound","spp"]},"fire":{"at":1,"keys":{"at":[false,"n"],"color":[false,"s"],"for":[false,"n"],"glow":[false,"n"],"heat":[false,"n"],"seed":[false,"n"],"size":[false,"n"],"smoke":[false,"n"]},"own":["at","color","for","glow","heat","seed","size","smoke"]},"fitInside":{"at":2,"keys":{"align":[false,{"m":{"back":[false,{"o":["n","%"]}],"down":[false,{"o":["n","%"]}],"front":[false,{"o":["n","%"]}],"left":[false,{"o":["n","%"]}],"ownLeft":[false,{"o":["n","%"]}],"ownRight":[false,{"o":["n","%"]}],"right":[false,{"o":["n","%"]}],"up":[false,{"o":["n","%"]}]}}],"padding":[false,"n"],"preserveRatio":[false,"b"]},"own":["align","padding","preserveRatio"]},"fruit":{"keys":{"crease":[false,"n"],"float":[false,"b"],"grain":[false,{"o":[{"o":[{"l":"top"},{"l":"bottom"},{"l":"left"},{"l":"right"},{"l":"front"},{"l":"back"}]},{"t":["n","n","n"]},{"l":"along"}]}],"grow":[false,"*"],"key":[false,{"o":["s","n"]}],"lobes":[false,"n"],"many":[false,{"a":{"m":{"at":[false,{"t":["n","n","n"]}],"size":[false,"n"],"sun":[false,"n"],"up":[false,{"t":["n","n","n"]}]}}}],"mat":[false,"*"],"noise":[false,{"o":["n",{"m":{"amount":[true,"n"],"freq":[false,"n"],"octaves":[false,"n"],"seed":[false,"n"]}}]}],"outline":[true,{"a":{"t":["n","n"]}}],"round":[false,{"o":["n",{"l":false}]}],"seed":[false,"n"],"segs":[false,"n"],"sun":[false,"n"],"sym":[false,"*"],"tags":[false,{"o":["s",{"a":"s"}]}],"through":[false,"b"],"uneven":[false,"n"]},"own":["outline","lobes","uneven","segs","seed","sun","crease","many"],"shape":true},"garden":{"at":2,"keys":{"area":[false,{"o":[{"a":{"t":["n","n"]}},{"a":{"a":{"t":["n","n"]}}}]}],"avoid":[false,"*"],"cell":[false,"n"],"clear":[false,"n"],"front":[false,{"o":[{"a":{"t":["n","n"]}},{"a":{"a":{"t":["n","n"]}}}]}],"full":[false,"n"],"lat":[false,"n"],"moist":[false,"n"],"north":[false,{"t":["n","n"]}],"on":[false,"*"],"path":[false,"s"],"sea":[false,"*"],"seed":[false,"n"],"spray":[false,"n"],"water":[false,"*"],"y":[false,"n"]},"own":["area","avoid","cell","clear","front","full","lat","moist","north","on","path","sea","seed","spray","water","y"]},"gem":{"keys":{"color":[false,{"o":["%",{"t":["n","n","n"]}]}],"crease":[false,"n"],"cut":[false,{"o":[{"l":"brilliant"},{"l":"emerald"},{"l":"princess"},{"l":"rose"}]}],"float":[false,"b"],"grain":[false,{"o":[{"o":[{"l":"top"},{"l":"bottom"},{"l":"left"},{"l":"right"},{"l":"front"},{"l":"back"}]},{"t":["n","n","n"]},{"l":"along"}]}],"grow":[false,"*"],"key":[false,{"o":["s","n"]}],"mat":[false,"*"],"noise":[false,{"o":["n",{"m":{"amount":[true,"n"],"freq":[false,"n"],"octaves":[false,"n"],"seed":[false,"n"]}}]}],"radius":[true,"n"],"round":[false,{"o":["n",{"l":false}]}],"segs":[false,"n"],"sym":[false,"*"],"tags":[false,{"o":["s",{"a":"s"}]}],"through":[false,"b"]},"own":["radius","cut","color"],"shape":true},"go":{"at":1,"keys":{"*":[false,"*"],"at":[false,"n"],"ease":[false,{"o":[{"l":"linear"},{"l":"in"},{"l":"out"},{"l":"inout"},{"l":"back"},{"l":"step"}]}],"for":[false,"n"]},"own":["at","ease","for"]},"group":{"at":2,"keys":{"crease":[false,"n"],"float":[false,"b"],"grain":[false,{"o":[{"o":[{"l":"top"},{"l":"bottom"},{"l":"left"},{"l":"right"},{"l":"front"},{"l":"back"}]},{"t":["n","n","n"]},{"l":"along"}]}],"grow":[false,"*"],"key":[false,{"o":["s","n"]}],"mat":[false,"*"],"noise":[false,{"o":["n",{"m":{"amount":[true,"n"],"freq":[false,"n"],"octaves":[false,"n"],"seed":[false,"n"]}}]}],"round":[false,{"o":["n",{"l":false}]}],"segs":[false,"n"],"slots":[false,"*"],"spots":[false,"*"],"sym":[false,"*"],"tags":[false,{"o":["s",{"a":"s"}]}],"through":[false,"b"]},"own":["slots","spots"]},"hide":{"at":0,"keys":{"bump":[false,"n"],"color":[false,{"o":["%",{"t":["n","n","n"]}]}],"game":[false,"*"],"grain":[false,"n"],"name":[false,"s"],"vary":[false,"n"]},"own":[]},"lathe":{"keys":{"crease":[false,"n"],"curve":[false,"b"],"float":[false,"b"],"grain":[false,{"o":[{"o":[{"l":"top"},{"l":"bottom"},{"l":"left"},{"l":"right"},{"l":"front"},{"l":"back"}]},{"t":["n","n","n"]},{"l":"along"}]}],"grow":[false,"*"],"key":[false,{"o":["s","n"]}],"mat":[false,"*"],"noise":[false,{"o":["n",{"m":{"amount":[true,"n"],"freq":[false,"n"],"octaves":[false,"n"],"seed":[false,"n"]}}]}],"profile":[true,{"a":{"o":[{"t":["n","n"]},{"m":{"height":[true,"n"],"radius":[true,"n"],"round":[false,"n"]}}]}}],"round":[false,{"o":["n",{"l":false}]}],"segs":[false,"n"],"smooth":[false,"b"],"sym":[false,"*"],"tags":[false,{"o":["s",{"a":"s"}]}],"through":[false,"b"],"wave":[false,{"m":{"count":[true,"n"],"height":[false,"n"],"phase":[false,"n"],"radius":[false,"n"],"twist":[false,"n"]}}]},"own":["profile","curve","smooth","wave"],"shape":true},"limb":{"keys":{"crease":[false,"n"],"curve":[false,"b"],"flat":[false,"n"],"float":[false,"b"],"grain":[false,{"o":[{"o":[{"l":"top"},{"l":"bottom"},{"l":"left"},{"l":"right"},{"l":"front"},{"l":"back"}]},{"t":["n","n","n"]},{"l":"along"}]}],"grow":[false,"*"],"key":[false,{"o":["s","n"]}],"lift":[false,"n"],"mat":[false,"*"],"noise":[false,{"o":["n",{"m":{"amount":[true,"n"],"freq":[false,"n"],"octaves":[false,"n"],"seed":[false,"n"]}}]}],"over":[false,"*"],"path":[true,{"o":[{"a":"*"},{"m":{"closed":[true,"b"],"length":[true,"n"],"normal":[true,{"t":["n","n","n"]}],"points":[true,{"a":{"t":["n","n","n"]}}],"rim":[true,{"a":{"t":["n","n","n"]}}],"span":[true,"n"]}}]}],"radius":[false,{"o":["n",{"a":"n"}]}],"round":[false,{"o":["n",{"l":false}]}],"sag":[false,"n"],"segs":[false,"n"],"sym":[false,"*"],"tags":[false,{"o":["s",{"a":"s"}]}],"through":[false,"b"],"up":[false,{"t":["n","n","n"]}]},"own":["path","radius"],"shape":true},"loaf":{"keys":{"crease":[false,"n"],"float":[false,"b"],"foot":[false,"n"],"from":[false,"n"],"full":[false,"n"],"grain":[false,{"o":[{"o":[{"l":"top"},{"l":"bottom"},{"l":"left"},{"l":"right"},{"l":"front"},{"l":"back"}]},{"t":["n","n","n"]},{"l":"along"}]}],"grow":[false,"*"],"height":[false,"n"],"key":[false,{"o":["s","n"]}],"length":[false,"n"],"mat":[false,"*"],"noise":[false,{"o":["n",{"m":{"amount":[true,"n"],"freq":[false,"n"],"octaves":[false,"n"],"seed":[false,"n"]}}]}],"round":[false,{"o":["n",{"l":false}]}],"seed":[false,"n"],"segs":[false,"n"],"slashes":[false,{"a":{"m":{"depth":[false,"n"],"path":[true,{"a":{"t":["n","n"]}}],"width":[false,"n"]}}}],"sym":[false,"*"],"tags":[false,{"o":["s",{"a":"s"}]}],"through":[false,"b"],"to":[false,"n"],"uneven":[false,"n"],"width":[false,"n"]},"own":["width","height","length","from","to","slashes","uneven","seed","full","segs","foot"],"shape":true},"loft":{"keys":{"caps":[false,"b"],"crease":[false,"n"],"curve":[false,"b"],"float":[false,"b"],"grain":[false,{"o":[{"o":[{"l":"top"},{"l":"bottom"},{"l":"left"},{"l":"right"},{"l":"front"},{"l":"back"}]},{"t":["n","n","n"]},{"l":"along"}]}],"grow":[false,"*"],"key":[false,{"o":["s","n"]}],"loop":[false,"b"],"mat":[false,"*"],"noise":[false,{"o":["n",{"m":{"amount":[true,"n"],"freq":[false,"n"],"octaves":[false,"n"],"seed":[false,"n"]}}]}],"round":[false,{"o":["n",{"l":false}]}],"sections":[true,{"a":{"m":{"at":[true,"*"],"facing":[false,{"t":["n","n","n"]}],"point":[false,"b"],"scale":[false,{"o":["n",{"t":["n","n"]}]}],"section":[false,{"o":[{"a":{"o":[{"t":["n","n"]},{"m":{"at":[true,{"t":["*","*"]}],"round":[false,"n"]}}]}},"n",{"t":["n","n"]}]}],"turn":[false,"n"]}}}],"segs":[false,"n"],"sym":[false,"*"],"tags":[false,{"o":["s",{"a":"s"}]}],"through":[false,"b"],"up":[false,{"t":["n","n","n"]}]},"own":["sections","curve","loop","caps","up"],"shape":true},"lowpoly":{"at":1,"keys":{"apart":[false,"*"],"bake":[false,"b"],"eye":[false,{"o":[{"t":["n","n","n"]},{"a":"*"}]}],"far":[false,"n"],"fill":[false,"n"],"format":[false,{"o":[{"l":"fmesh"},{"l":"glb"}]}],"mid":[false,"n"],"name":[false,"s"],"parts":[false,"*"],"size":[false,"n"],"textures":[false,{"o":[{"l":"bc7"},{"l":"ktx2"},{"l":"png"}]}],"tol":[false,"n"],"tris":[false,"n"]},"own":["apart","bake","eye","far","fill","format","mid","name","parts","size","textures","tol","tris"]},"metal":{"at":0,"keys":{"color":[false,{"o":["%",{"t":["n","n","n"]}]}],"feed":[false,"n"],"line":[false,"n"],"patina":[false,{"o":["%",{"t":["n","n","n"]}]}],"seed":[false,"n"]},"own":[]},"moss":{"at":1,"keys":{"cover":[false,"n"],"depth":[false,"n"],"mat":[false,"*"],"name":[false,"s"],"patch":[false,"n"],"seed":[false,"n"],"steep":[false,"n"]},"own":["cover","depth","mat","name","patch","seed","steep"]},"panel":{"keys":{"base":[true,"*"],"crease":[false,"n"],"float":[false,"b"],"gap":[false,"n"],"grain":[false,{"o":[{"o":[{"l":"top"},{"l":"bottom"},{"l":"left"},{"l":"right"},{"l":"front"},{"l":"back"}]},{"t":["n","n","n"]},{"l":"along"}]}],"grow":[false,"*"],"hem":[false,"n"],"inside":[false,{"o":[{"m":{"at":[false,{"t":["n","n"]}],"both":[false,"b"],"curve":[false,"b"],"duct":[false,{"m":{"scale":[false,"n"],"to":[true,{"o":[{"t":["n","n","n"]},{"a":{"t":["n","n","n"]}}]}]}}],"from":[true,{"o":[{"l":"top"},{"l":"bottom"},{"l":"left"},{"l":"right"},{"l":"front"},{"l":"back"}]}],"gap":[false,"n"],"hem":[false,"n"],"line":[true,{"o":[{"a":{"o":[{"t":["n","n"]},{"m":{"at":[true,{"t":["n","n"]}],"round":[false,"n"]}}]}},"n",{"t":["n","n"]}]}],"lip":[false,"n"],"round":[false,"n"],"through":[false,"b"]}},{"a":{"m":{"at":[false,{"t":["n","n"]}],"both":[false,"b"],"curve":[false,"b"],"duct":[false,{"m":{"scale":[false,"n"],"to":[true,{"o":[{"t":["n","n","n"]},{"a":{"t":["n","n","n"]}}]}]}}],"from":[true,{"o":[{"l":"top"},{"l":"bottom"},{"l":"left"},{"l":"right"},{"l":"front"},{"l":"back"}]}],"gap":[false,"n"],"hem":[false,"n"],"line":[true,{"o":[{"a":{"o":[{"t":["n","n"]},{"m":{"at":[true,{"t":["n","n"]}],"round":[false,"n"]}}]}},"n",{"t":["n","n"]}]}],"lip":[false,"n"],"round":[false,"n"],"through":[false,"b"]}}}]}],"key":[false,{"o":["s","n"]}],"lip":[false,"n"],"mat":[false,"*"],"noise":[false,{"o":["n",{"m":{"amount":[true,"n"],"freq":[false,"n"],"octaves":[false,"n"],"seed":[false,"n"]}}]}],"outside":[false,{"o":[{"m":{"at":[false,{"t":["n","n"]}],"both":[false,"b"],"curve":[false,"b"],"duct":[false,{"m":{"scale":[false,"n"],"to":[true,{"o":[{"t":["n","n","n"]},{"a":{"t":["n","n","n"]}}]}]}}],"from":[true,{"o":[{"l":"top"},{"l":"bottom"},{"l":"left"},{"l":"right"},{"l":"front"},{"l":"back"}]}],"gap":[false,"n"],"hem":[false,"n"],"line":[true,{"o":[{"a":{"o":[{"t":["n","n"]},{"m":{"at":[true,{"t":["n","n"]}],"round":[false,"n"]}}]}},"n",{"t":["n","n"]}]}],"lip":[false,"n"],"round":[false,"n"],"through":[false,"b"]}},{"a":{"m":{"at":[false,{"t":["n","n"]}],"both":[false,"b"],"curve":[false,"b"],"duct":[false,{"m":{"scale":[false,"n"],"to":[true,{"o":[{"t":["n","n","n"]},{"a":{"t":["n","n","n"]}}]}]}}],"from":[true,{"o":[{"l":"top"},{"l":"bottom"},{"l":"left"},{"l":"right"},{"l":"front"},{"l":"back"}]}],"gap":[false,"n"],"hem":[false,"n"],"line":[true,{"o":[{"a":{"o":[{"t":["n","n"]},{"m":{"at":[true,{"t":["n","n"]}],"round":[false,"n"]}}]}},"n",{"t":["n","n"]}]}],"lip":[false,"n"],"round":[false,"n"],"through":[false,"b"]}}}]}],"rim":[false,{"o":[{"l":true},{"m":{"hem":[false,"n"],"round":[false,"n"]}}]}],"round":[false,{"o":["n",{"l":false}]}],"segs":[false,"n"],"skin":[false,"*"],"sym":[false,"*"],"tags":[false,{"o":["s",{"a":"s"}]}],"thick":[false,"n"],"through":[false,"b"]},"own":["base","inside","outside","gap","hem","round","lip","thick","skin","rim"],"shape":true},"pattern":{"at":1,"keys":{"area":[false,{"t":["n","n"]}],"avoid":[false,"*"],"depth":[false,"n"],"layout":[false,{"o":[{"l":"grid"},{"l":"diamond"},{"l":"brick"},{"l":"row"},{"l":"ring"},{"l":"scatter"}]}],"margin":[false,"n"],"mat":[false,"*"],"mode":[false,{"o":[{"l":"print"},{"l":"emboss"},{"l":"engrave"},{"l":"inlay"},{"l":"cutout"},{"l":"decal"},{"l":"stitch"}]}],"motif":[false,"*"],"name":[false,"s"],"seed":[false,"n"],"size":[false,"n"],"spacing":[false,{"o":["n",{"t":["n","n"]}]}],"turn":[false,"n"]},"own":["area","avoid","depth","layout","margin","mat","mode","motif","name","seed","size","spacing","turn"]},"plaster":{"at":0,"keys":{"arc":[false,"n"],"blade":[false,"n"],"cloud":[false,"n"],"color":[false,{"o":["%",{"t":["n","n","n"]}]}],"depth":[false,"n"],"drag":[false,"n"],"seed":[false,"n"],"wave":[false,"n"]},"own":[]},"plate":{"keys":{"crease":[false,"n"],"depth":[false,"n"],"float":[false,"b"],"grain":[false,{"o":[{"o":[{"l":"top"},{"l":"bottom"},{"l":"left"},{"l":"right"},{"l":"front"},{"l":"back"}]},{"t":["n","n","n"]},{"l":"along"}]}],"grow":[false,"*"],"holes":[false,{"a":{"a":{"o":[{"t":["n","n"]},{"m":{"at":[true,{"t":["n","n"]}],"round":[false,"n"]}}]}}}],"key":[false,{"o":["s","n"]}],"mat":[false,"*"],"noise":[false,{"o":["n",{"m":{"amount":[true,"n"],"freq":[false,"n"],"octaves":[false,"n"],"seed":[false,"n"]}}]}],"outline":[true,{"a":{"o":[{"t":["n","n"]},{"m":{"at":[true,{"t":["n","n"]}],"round":[false,"n"]}}]}}],"round":[false,{"o":["n",{"l":false}]}],"segs":[false,"n"],"sym":[false,"*"],"tags":[false,{"o":["s",{"a":"s"}]}],"through":[false,"b"]},"own":["outline","depth","holes"],"shape":true},"porous":{"at":0,"keys":{"band":[false,"n"],"block":[false,{"t":["n","n","n"]}],"color":[false,{"o":["%",{"t":["n","n","n"]}]}],"contrast":[false,"n"],"dark":[false,{"o":["%",{"t":["n","n","n"]}]}],"flow":[false,"n"],"grit":[false,"n"],"holes":[false,"n"],"pale":[false,{"o":["%",{"t":["n","n","n"]}]}],"pore":[false,"n"],"seed":[false,"n"],"wave":[false,"n"]},"own":[]},"press":{"keys":{"cell":[false,"n"],"crease":[false,"n"],"curve":[false,"b"],"float":[false,"b"],"grain":[false,{"o":[{"o":[{"l":"top"},{"l":"bottom"},{"l":"left"},{"l":"right"},{"l":"front"},{"l":"back"}]},{"t":["n","n","n"]},{"l":"along"}]}],"grow":[false,"*"],"key":[false,{"o":["s","n"]}],"lift":[false,{"o":["n","fn"]}],"mat":[false,"*"],"noise":[false,{"o":["n",{"m":{"amount":[true,"n"],"freq":[false,"n"],"octaves":[false,"n"],"seed":[false,"n"]}}]}],"outline":[true,{"a":{"t":["n","n"]}}],"rim":[false,"n"],"round":[false,{"o":["n",{"l":false}]}],"segs":[false,"n"],"step":[false,"n"],"sym":[false,"*"],"tags":[false,{"o":["s",{"a":"s"}]}],"thick":[false,{"o":["n","fn"]}],"through":[false,"b"]},"own":["outline","thick","lift","rim","cell","step","curve"],"shape":true},"proportional":{"at":2,"keys":{"max":[false,"n"],"min":[false,"n"],"step":[false,"n"]},"own":["max","min","step"]},"render":{"at":1,"keys":{"back":[false,{"o":["%",{"t":["n","n","n"]}]}],"exposure":[false,"n"],"eye":[false,{"t":["n","n","n"]}],"f":[false,"n"],"focus":[false,"*"],"fog":[false,"n"],"frame":[false,{"o":[{"l":"wide"},{"l":"full"},{"l":"medium"},{"l":"close"},{"l":"detail"},"n"]}],"from":[false,{"o":[{"l":"front"},{"l":"left"},{"l":"right"},{"l":"back"},{"l":"top"},{"m":{"back":[false,"n"],"down":[false,"n"],"front":[false,"n"],"left":[false,"n"],"ownLeft":[false,"n"],"ownRight":[false,"n"],"right":[false,"n"],"up":[false,"n"]}}]}],"glow":[false,"n"],"key":[false,{"m":{"back":[false,"n"],"down":[false,"n"],"front":[false,"n"],"left":[false,"n"],"ownLeft":[false,"n"],"ownRight":[false,"n"],"right":[false,"n"],"up":[false,"n"]}}],"lens":[false,"n"],"light":[false,"n"],"look":[false,"*"],"name":[false,"s"],"roll":[false,"n"],"side":[false,{"o":[{"l":"left"},{"l":"right"},{"l":"up"},{"l":"down"},{"m":{"back":[false,"n"],"down":[false,"n"],"front":[false,"n"],"left":[false,"n"],"ownLeft":[false,"n"],"ownRight":[false,"n"],"right":[false,"n"],"up":[false,"n"]}}]}],"size":[false,{"t":["n","n"]}],"sky":[false,"fn"],"snow":[false,"n"],"spp":[false,"n"]},"own":["back","exposure","fog","glow","key","light","name","size","sky","snow","spp"]},"ribbon":{"keys":{"crease":[false,"n"],"curve":[false,"b"],"flat":[false,"n"],"float":[false,"b"],"grain":[false,{"o":[{"o":[{"l":"top"},{"l":"bottom"},{"l":"left"},{"l":"right"},{"l":"front"},{"l":"back"}]},{"t":["n","n","n"]},{"l":"along"}]}],"grow":[false,"*"],"key":[false,{"o":["s","n"]}],"lift":[false,"n"],"mat":[false,"*"],"noise":[false,{"o":["n",{"m":{"amount":[true,"n"],"freq":[false,"n"],"octaves":[false,"n"],"seed":[false,"n"]}}]}],"over":[false,"*"],"path":[true,{"o":[{"a":"*"},{"m":{"closed":[true,"b"],"length":[true,"n"],"normal":[true,{"t":["n","n","n"]}],"points":[true,{"a":{"t":["n","n","n"]}}],"rim":[true,{"a":{"t":["n","n","n"]}}],"span":[true,"n"]}}]}],"round":[false,{"o":["n",{"l":false}]}],"sag":[false,"n"],"segs":[false,"n"],"side":[false,{"t":["n","n","n"]}],"sym":[false,"*"],"tags":[false,{"o":["s",{"a":"s"}]}],"thick":[false,"n"],"through":[false,"b"],"up":[false,{"t":["n","n","n"]}],"width":[false,{"o":["n",{"a":"n"}]}]},"own":["path","width","thick","side"],"shape":true},"rind":{"at":0,"keys":{"color":[false,{"o":["%",{"t":["n","n","n"]}]}],"depth":[false,"n"],"flesh":[false,{"o":["%",{"t":["n","n","n"]}]}],"green":[false,{"o":["%",{"t":["n","n","n"]}]}],"pit":[false,"n"],"pore":[false,"n"],"pores":[false,"n"],"scar":[false,"n"],"streak":[false,"n"],"tone":[false,"n"]},"own":[]},"rock":{"at":0,"keys":{"band":[false,"n"],"black":[false,"n"],"block":[false,{"t":["n","n","n"]}],"cloud":[false,"n"],"color":[false,{"o":["%",{"t":["n","n","n"]}]}],"dark":[false,{"o":["%",{"t":["n","n","n"]}]}],"flow":[false,"n"],"grain":[false,"n"],"layer":[false,"n"],"pale":[false,{"o":["%",{"t":["n","n","n"]}]}],"rust":[false,{"o":["%",{"t":["n","n","n"]}]}],"seed":[false,"n"],"spot":[false,"n"],"spots":[false,"n"],"stain":[false,"n"],"white":[false,"n"]},"own":[]},"rod":{"keys":{"crease":[false,"n"],"float":[false,"b"],"grain":[false,{"o":[{"o":[{"l":"top"},{"l":"bottom"},{"l":"left"},{"l":"right"},{"l":"front"},{"l":"back"}]},{"t":["n","n","n"]},{"l":"along"}]}],"grow":[false,"*"],"height":[true,"n"],"key":[false,{"o":["s","n"]}],"mat":[false,"*"],"noise":[false,{"o":["n",{"m":{"amount":[true,"n"],"freq":[false,"n"],"octaves":[false,"n"],"seed":[false,"n"]}}]}],"radius":[true,"n"],"round":[false,{"o":["n",{"l":false}]}],"segs":[false,"n"],"sym":[false,"*"],"tags":[false,{"o":["s",{"a":"s"}]}],"through":[false,"b"],"top":[false,"n"]},"own":["radius","height","top"],"shape":true},"row":{"at":0,"keys":{"along":[false,"*"],"between":[false,{"t":["*","*"]}],"count":[false,"n"],"ends":[false,"*"],"face":[false,{"o":[{"l":"tangent"},{"l":"out"},{"l":"in"}]}],"gap":[false,"n"],"spacing":[false,"*"],"start":[false,"*"]},"own":["along","face","start","between","count","ends","gap"]},"scatter":{"at":0,"keys":{"apart":[false,"n"],"count":[true,"n"],"radius":[false,{"o":["n","s"]}],"seed":[false,"n"],"square":[false,"b"]},"own":["apart","count","radius","seed","square"]},"sheet":{"keys":{"both":[false,"b"],"crease":[false,"n"],"face":[false,{"o":[{"o":[{"l":"top"},{"l":"bottom"},{"l":"left"},{"l":"right"},{"l":"front"},{"l":"back"}]},{"t":["n","n","n"]}]}],"fit":[false,"n"],"float":[false,"b"],"grain":[false,{"o":[{"o":[{"l":"top"},{"l":"bottom"},{"l":"left"},{"l":"right"},{"l":"front"},{"l":"back"}]},{"t":["n","n","n"]},{"l":"along"}]}],"grow":[false,"*"],"guides":[false,{"a":{"o":[{"a":"*"},{"m":{"fit":[false,"n"],"fold":[false,{"o":[{"l":true},{"m":{"from":[false,"n"],"round":[false,{"o":["n",{"a":"n"}]}],"to":[false,"n"]}}]}],"path":[true,{"a":"*"}]}}]}}],"key":[false,{"o":["s","n"]}],"lines":[true,{"a":{"o":[{"a":"*"},{"m":{"fit":[false,"n"],"fold":[false,{"o":[{"l":true},{"m":{"from":[false,"n"],"round":[false,{"o":["n",{"a":"n"}]}],"to":[false,"n"]}}]}],"path":[true,{"a":"*"}]}}]}}],"loop":[false,{"o":["b",{"t":["b","b"]}]}],"mat":[false,"*"],"noise":[false,{"o":["n",{"m":{"amount":[true,"n"],"freq":[false,"n"],"octaves":[false,"n"],"seed":[false,"n"]}}]}],"round":[false,{"o":["n",{"l":false}]}],"segs":[false,"n"],"sym":[false,"*"],"tags":[false,{"o":["s",{"a":"s"}]}],"thick":[false,"n"],"through":[false,"b"],"weights":[false,{"a":{"a":"n"}}]},"own":["lines","thick","weights","through","loop","fit","guides","both","face"],"shape":true},"shot":{"at":1,"keys":{"ease":[false,{"o":[{"l":"linear"},{"l":"in"},{"l":"out"},{"l":"inout"},{"l":"back"},{"l":"step"}]}],"eye":[false,{"t":["n","n","n"]}],"f":[false,"n"],"fade":[false,"n"],"focus":[false,"*"],"follow":[false,"b"],"frame":[false,{"o":[{"l":"wide"},{"l":"full"},{"l":"medium"},{"l":"close"},{"l":"detail"},"n"]}],"from":[false,{"o":[{"l":"front"},{"l":"left"},{"l":"right"},{"l":"back"},{"l":"top"},{"m":{"back":[false,"n"],"down":[false,"n"],"front":[false,"n"],"left":[false,"n"],"ownLeft":[false,"n"],"ownRight":[false,"n"],"right":[false,"n"],"up":[false,"n"]}}]}],"lens":[false,"n"],"look":[false,"*"],"roll":[false,"n"],"shake":[false,{"o":["b","n"]}],"side":[false,{"o":[{"l":"left"},{"l":"right"},{"l":"up"},{"l":"down"},{"m":{"back":[false,"n"],"down":[false,"n"],"front":[false,"n"],"left":[false,"n"],"ownLeft":[false,"n"],"ownRight":[false,"n"],"right":[false,"n"],"up":[false,"n"]}}]}],"sky":[false,"*"],"to":[false,{"o":[{"m":{"eye":[false,{"t":["n","n","n"]}],"f":[false,"n"],"focus":[false,"*"],"frame":[false,{"o":[{"l":"wide"},{"l":"full"},{"l":"medium"},{"l":"close"},{"l":"detail"},"n"]}],"from":[false,{"o":[{"l":"front"},{"l":"left"},{"l":"right"},{"l":"back"},{"l":"top"},{"m":{"back":[false,"n"],"down":[false,"n"],"front":[false,"n"],"left":[false,"n"],"ownLeft":[false,"n"],"ownRight":[false,"n"],"right":[false,"n"],"up":[false,"n"]}}]}],"lens":[false,"n"],"look":[false,"*"],"roll":[false,"n"],"side":[false,{"o":[{"l":"left"},{"l":"right"},{"l":"up"},{"l":"down"},{"m":{"back":[false,"n"],"down":[false,"n"],"front":[false,"n"],"left":[false,"n"],"ownLeft":[false,"n"],"ownRight":[false,"n"],"right":[false,"n"],"up":[false,"n"]}}]}]}},{"a":{"m":{"eye":[false,{"t":["n","n","n"]}],"f":[false,"n"],"focus":[false,"*"],"frame":[false,{"o":[{"l":"wide"},{"l":"full"},{"l":"medium"},{"l":"close"},{"l":"detail"},"n"]}],"from":[false,{"o":[{"l":"front"},{"l":"left"},{"l":"right"},{"l":"back"},{"l":"top"},{"m":{"back":[false,"n"],"down":[false,"n"],"front":[false,"n"],"left":[false,"n"],"ownLeft":[false,"n"],"ownRight":[false,"n"],"right":[false,"n"],"up":[false,"n"]}}]}],"lens":[false,"n"],"look":[false,"*"],"roll":[false,"n"],"side":[false,{"o":[{"l":"left"},{"l":"right"},{"l":"up"},{"l":"down"},{"m":{"back":[false,"n"],"down":[false,"n"],"front":[false,"n"],"left":[false,"n"],"ownLeft":[false,"n"],"ownRight":[false,"n"],"right":[false,"n"],"up":[false,"n"]}}]}]}}}]}]},"own":["ease","fade","follow","shake","sky","to"]},"slab":{"keys":{"crease":[false,"n"],"depth":[false,"n"],"float":[false,"b"],"grain":[false,{"o":[{"o":[{"l":"top"},{"l":"bottom"},{"l":"left"},{"l":"right"},{"l":"front"},{"l":"back"}]},{"t":["n","n","n"]},{"l":"along"}]}],"grow":[false,"*"],"holes":[false,{"a":{"a":{"o":[{"t":["n","n"]},{"m":{"at":[true,{"t":["n","n"]}],"round":[false,"n"]}}]}}}],"key":[false,{"o":["s","n"]}],"mat":[false,"*"],"noise":[false,{"o":["n",{"m":{"amount":[true,"n"],"freq":[false,"n"],"octaves":[false,"n"],"seed":[false,"n"]}}]}],"outline":[true,{"a":{"o":[{"t":["n","n"]},{"m":{"at":[true,{"t":["n","n"]}],"round":[false,"n"]}}]}}],"round":[false,{"o":["n",{"l":false}]}],"segs":[false,"n"],"sym":[false,"*"],"tags":[false,{"o":["s",{"a":"s"}]}],"through":[false,"b"]},"own":["outline","depth","holes"],"shape":true},"smoke":{"at":1,"keys":{"at":[false,"n"],"color":[false,"s"],"for":[false,"n"],"seed":[false,"n"],"size":[false,"n"],"thick":[false,"n"]},"own":["at","color","for","seed","size","thick"]},"snow":{"at":1,"keys":{"against":[false,"*"],"bank":[false,"n"],"cell":[false,"n"],"cover":[false,"n"],"depth":[false,"n"],"least":[false,"n"],"lip":[false,"n"],"lumps":[false,"n"],"mat":[false,"*"],"melt":[false,"n"],"name":[false,"s"],"patch":[false,"n"],"press":[false,"*"],"seed":[false,"n"],"steep":[false,"n"]},"own":[]},"solid":{"keys":{"color":[false,{"a":{"o":[{"o":["%",{"t":["n","n","n"]}]},{"t":["n","n","n"]}]}}],"crease":[false,"n"],"float":[false,"b"],"grain":[false,{"o":[{"o":[{"l":"top"},{"l":"bottom"},{"l":"left"},{"l":"right"},{"l":"front"},{"l":"back"}]},{"t":["n","n","n"]},{"l":"along"}]}],"grow":[false,"*"],"key":[false,{"o":["s","n"]}],"mat":[false,"*"],"noise":[false,{"o":["n",{"m":{"amount":[true,"n"],"freq":[false,"n"],"octaves":[false,"n"],"seed":[false,"n"]}}]}],"nrm":[false,{"a":{"t":["n","n","n"]}}],"pos":[true,{"a":{"t":["n","n","n"]}}],"round":[false,{"o":["n",{"l":false}]}],"segs":[false,"n"],"sym":[false,"*"],"tags":[false,{"o":["s",{"a":"s"}]}],"through":[false,"b"],"tris":[true,{"o":[{"a":{"t":["n","n","n"]}},{"a":"n"}]}],"uv":[false,{"a":{"t":["n","n"]}}]},"own":[],"shape":true},"stone":{"at":0,"keys":{"block":[false,{"t":["n","n","n"]}],"color":[false,{"o":["%",{"t":["n","n","n"]}]}],"contrast":[false,"n"],"dark":[false,{"o":["%",{"t":["n","n","n"]}]}],"dye":[false,{"o":["%",{"t":["n","n","n"]}]}],"fan":[false,"n"],"fill":[false,"n"],"flow":[false,"n"],"gap":[false,"n"],"grit":[false,"n"],"hairs":[false,"n"],"net":[false,"n"],"pale":[false,{"o":["%",{"t":["n","n","n"]}]}],"rust":[false,{"o":["%",{"t":["n","n","n"]}]}],"seed":[false,"n"],"shard":[false,"n"],"strands":[false,"n"],"thread":[false,"n"],"twigs":[false,"n"],"vein":[false,"n"]},"own":[]},"surface":{"keys":{"cap":[false,"b"],"closeU":[false,"b"],"closeV":[false,"b"],"crease":[false,"n"],"float":[false,"b"],"fn":[true,"fn"],"grain":[false,{"o":[{"o":[{"l":"top"},{"l":"bottom"},{"l":"left"},{"l":"right"},{"l":"front"},{"l":"back"}]},{"t":["n","n","n"]},{"l":"along"}]}],"grow":[false,"*"],"key":[false,{"o":["s","n"]}],"mat":[false,"*"],"noise":[false,{"o":["n",{"m":{"amount":[true,"n"],"freq":[false,"n"],"octaves":[false,"n"],"seed":[false,"n"]}}]}],"round":[false,{"o":["n",{"l":false}]}],"segs":[false,"n"],"sym":[false,"*"],"tags":[false,{"o":["s",{"a":"s"}]}],"thick":[false,"n"],"through":[false,"b"],"u":[false,"n"],"v":[false,"n"]},"own":["fn","u","v","closeU","closeV","cap","thick"],"shape":true},"sweep":{"keys":{"crease":[false,"n"],"float":[false,"b"],"grain":[false,{"o":[{"o":[{"l":"top"},{"l":"bottom"},{"l":"left"},{"l":"right"},{"l":"front"},{"l":"back"}]},{"t":["n","n","n"]},{"l":"along"}]}],"grow":[false,"*"],"key":[false,{"o":["s","n"]}],"loop":[false,"b"],"mat":[false,"*"],"noise":[false,{"o":["n",{"m":{"amount":[true,"n"],"freq":[false,"n"],"octaves":[false,"n"],"seed":[false,"n"]}}]}],"path":[true,"*"],"profile":[false,{"o":[{"a":{"o":[{"t":["n","n"]},{"m":{"at":[true,{"t":["n","n"]}],"round":[false,"n"]}}]}},{"o":[{"l":"ogee"},{"l":"bead"},{"l":"cove"},{"l":"chamfer"},{"l":"bullnose"},{"l":"ovolo"},{"l":"astragal"},{"l":"step"},{"l":"fillet"},{"l":"scotia"}]}]}],"round":[false,{"o":["n",{"l":false}]}],"segs":[false,"n"],"size":[false,{"o":["n",{"t":["n","n"]}]}],"sym":[false,"*"],"tags":[false,{"o":["s",{"a":"s"}]}],"through":[false,"b"],"up":[false,{"t":["n","n","n"]}]},"own":["path","profile","size","loop","up"],"shape":true},"torus":{"keys":{"crease":[false,"n"],"float":[false,"b"],"grain":[false,{"o":[{"o":[{"l":"top"},{"l":"bottom"},{"l":"left"},{"l":"right"},{"l":"front"},{"l":"back"}]},{"t":["n","n","n"]},{"l":"along"}]}],"grow":[false,"*"],"key":[false,{"o":["s","n"]}],"mat":[false,"*"],"noise":[false,{"o":["n",{"m":{"amount":[true,"n"],"freq":[false,"n"],"octaves":[false,"n"],"seed":[false,"n"]}}]}],"radius":[true,"n"],"round":[false,{"o":["n",{"l":false}]}],"segs":[false,"n"],"sym":[false,"*"],"tags":[false,{"o":["s",{"a":"s"}]}],"through":[false,"b"],"tube":[true,"n"]},"own":["radius","tube"],"shape":true},"tube":{"keys":{"crease":[false,"n"],"curve":[false,"b"],"flat":[false,"n"],"float":[false,"b"],"grain":[false,{"o":[{"o":[{"l":"top"},{"l":"bottom"},{"l":"left"},{"l":"right"},{"l":"front"},{"l":"back"}]},{"t":["n","n","n"]},{"l":"along"}]}],"grow":[false,"*"],"key":[false,{"o":["s","n"]}],"lift":[false,"n"],"loop":[false,"b"],"mat":[false,"*"],"noise":[false,{"o":["n",{"m":{"amount":[true,"n"],"freq":[false,"n"],"octaves":[false,"n"],"seed":[false,"n"]}}]}],"over":[false,"*"],"path":[true,{"o":[{"a":"*"},{"m":{"closed":[true,"b"],"length":[true,"n"],"normal":[true,{"t":["n","n","n"]}],"points":[true,{"a":{"t":["n","n","n"]}}],"rim":[true,{"a":{"t":["n","n","n"]}}],"span":[true,"n"]}}]}],"radius":[false,{"o":["n",{"a":"n"}]}],"round":[false,{"o":["n",{"l":false}]}],"sag":[false,"n"],"scale":[false,{"o":["n",{"a":{"o":["n",{"t":["n","n"]}]}}]}],"section":[false,{"o":[{"a":{"o":[{"t":["n","n"]},{"m":{"at":[true,{"t":["n","n"]}],"round":[false,"n"]}}]}},"n",{"t":["n","n"]}]}],"segs":[false,"n"],"sym":[false,"*"],"tags":[false,{"o":["s",{"a":"s"}]}],"through":[false,"b"],"to":[false,{"o":[{"a":{"o":[{"t":["n","n"]},{"m":{"at":[true,{"t":["n","n"]}],"round":[false,"n"]}}]}},"n",{"t":["n","n"]}]}],"twist":[false,"n"],"up":[false,{"t":["n","n","n"]}]},"own":["path","radius","loop","section","scale","twist","to"],"shape":true},"tune":{"at":1,"keys":{"max":[true,"n"],"min":[true,"n"],"step":[false,"n"],"value":[true,"n"]},"own":["max","min","step","value"]},"variation":{"at":0,"keys":{"color":[false,"n"],"position":[false,"n"],"rotation":[false,"n"],"roughness":[false,"n"],"scale":[false,"n"],"seed":[false,"n"]},"own":["color","position","rotation","roughness","scale","seed"]},"wear":{"at":1,"keys":{"amount":[false,"n"],"color":[false,{"o":["%",{"t":["n","n","n"]}]}],"width":[false,"n"]},"own":["amount","color","width"]},"wind":{"at":0,"keys":{"back":[false,"n"],"down":[false,"n"],"front":[false,"n"],"left":[false,"n"],"ownLeft":[false,"n"],"ownRight":[false,"n"],"right":[false,"n"],"up":[false,"n"]},"own":[]},"wood":{"at":0,"keys":{"color":[false,{"o":["%",{"t":["n","n","n"]}]}],"contrast":[false,"n"],"log":[false,"n"],"pore":[false,"n"],"red":[false,"n"],"ring":[false,"n"],"seed":[false,"n"],"streak":[false,"n"],"vary":[false,"n"],"wave":[false,"n"]},"own":[]},"words":{"keys":{"crease":[false,"n"],"depth":[false,"n"],"float":[false,"b"],"font":[false,"s"],"grain":[false,{"o":[{"o":[{"l":"top"},{"l":"bottom"},{"l":"left"},{"l":"right"},{"l":"front"},{"l":"back"}]},{"t":["n","n","n"]},{"l":"along"}]}],"grow":[false,"*"],"key":[false,{"o":["s","n"]}],"mat":[false,"*"],"noise":[false,{"o":["n",{"m":{"amount":[true,"n"],"freq":[false,"n"],"octaves":[false,"n"],"seed":[false,"n"]}}]}],"round":[false,{"o":["n",{"l":false}]}],"segs":[false,"n"],"size":[false,"n"],"sym":[false,"*"],"tags":[false,{"o":["s",{"a":"s"}]}],"text":[true,"s"],"through":[false,"b"]},"own":["text","size","depth","font"],"shape":true}};
"use strict";
(() => {
  const V = {
    add: (a, b) => [a[0] + b[0], a[1] + b[1], a[2] + b[2]],
    sub: (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]],
    mul: (a, k) => [a[0] * k, a[1] * k, a[2] * k],
    had: (a, b) => [a[0] * b[0], a[1] * b[1], a[2] * b[2]],
    dot: (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2],
    cross: (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]],
    len: (a) => Math.sqrt(a[0] * a[0] + a[1] * a[1] + a[2] * a[2]),
    norm(a, d = [0, 1, 0]) {
      const l = V.len(a);
      return l > 1e-12 ? V.mul(a, 1 / l) : d;
    },
    turn(v, k, deg) {
      const s = API.sind(deg), c = API.cosd(deg);
      return V.add(V.add(V.mul(v, c), V.mul(V.cross(k, v), s)), V.mul(k, V.dot(k, v) * (1 - c)));
    },
    flat: (v, n) => V.sub(v, V.mul(n, V.dot(v, n))),
    mix: (a, b, t) => [0, 1, 2].map((i) => a[i] + (b[i] - a[i]) * t),
  };
  const X = [1, 0, 0], Y = [0, 1, 0], Z = [0, 0, 1];
  const ID = Object.freeze({ m: [X, Y, Z], t: [0, 0, 0], s: 1, flip: false });
  const app = (m, v) => V.add(V.add(V.mul(m[0], v[0]), V.mul(m[1], v[1])), V.mul(m[2], v[2]));
  const back = (m, v) => [V.dot(m[0], v), V.dot(m[1], v), V.dot(m[2], v)];
  const fx = (v) => [-v[0], v[1], v[2]];
  const flipMat = (m) => [V.mul(fx(m[0]), -1), fx(m[1]), fx(m[2])];
  const Fr = {
    ID, app, back,
    dir: (f, v) => app(f.m, f.flip ? fx(v) : v),
    dirBack: (f, v) => (f.flip ? fx(back(f.m, v)) : back(f.m, v)),
    point: (f, v) => V.add(f.t, V.mul(Fr.dir(f, v), f.s)),
    pointBack: (f, p) => V.mul(Fr.dirBack(f, V.sub(p, f.t)), 1 / f.s),
    then(a, b) {
      const m = a.flip ? flipMat(b.m) : b.m;
      return { m: m.map((c) => app(a.m, c)), t: Fr.point(a, b.t), s: a.s * b.s, flip: a.flip !== b.flip };
    },
    inv(f) {
      const m = [0, 1, 2].map((i) => [f.m[0][i], f.m[1][i], f.m[2][i]]);
      const r = { m: f.flip ? flipMat(m) : m, t: [0, 0, 0], s: 1 / f.s, flip: f.flip };
      r.t = V.mul(Fr.point(r, f.t), -1);
      return r;
    },
    basis(y, z) {
      const yy = V.norm(y);
      let zz = V.flat(z, yy);
      if (V.len(zz) < 1e-6) zz = V.flat(Math.abs(yy[2]) < 0.9 ? Z : X, yy);
      zz = V.norm(zz);
      return [V.cross(yy, zz), yy, zz];
    },
    euler(m) {
      const s = -m[0][2];
      const clean = (d) => (Math.abs(d) < 1e-9 ? 0 : d);
      if (Math.abs(s) > 0.9999999) return [clean(API.atan2d(s > 0 ? m[1][0] : -m[1][0], s > 0 ? m[2][0] : -m[2][0])), s > 0 ? 90 : -90, 0];
      return [clean(API.atan2d(m[1][2], m[2][2])), clean(API.asind(API.clamp(s, -1, 1))), clean(API.atan2d(m[0][1], m[0][0]))];
    },
    placed(f, stretch = [1, 1, 1]) {
      const k = V.mul(stretch, f.s);
      return { at: f.t, rot: Fr.euler(f.m), scale: f.flip ? [-k[0], k[1], k[2]] : k };
    },
  };
  const WORDS = { left: X, right: [-1, 0, 0], up: Y, top: Y, down: [0, -1, 0], bottom: [0, -1, 0], front: Z, back: [0, 0, -1], ownLeft: [-1, 0, 0], ownRight: X };
  const wordsOf = (o, who, skip = []) => Object.entries(o ?? {}).filter(([k, v]) => v !== undefined && !skip.includes(k)).map(([k, v]) => {
    if (!WORDS[k]) throw new Error(who + " does not recognize " + k + ". Directions: left, right, up, down, front, back (as seen facing the part). Use ownLeft and ownRight for the character's left and right");
    return [k, WORDS[k], v];
  });
  const amount = (v, half, who) => {
    if (typeof v === "number" && Number.isFinite(v)) return v;
    if (typeof v === "string" && v.trim().endsWith("%") && Number.isFinite(parseFloat(v))) return parseFloat(v) / 100 * half;
    throw new Error(who + " distance must be in meters or a percentage like \"80%\" (from center to edge), got " + JSON.stringify(v));
  };
  const tangent = (n) => {
    const v = V.norm(Math.abs(n[1]) > 0.999 ? V.flat(n[1] > 0 ? V.mul(Z, -1) : Z, n) : V.flat(Y, n));
    return [V.cross(n, v), v];
  };
  const offset = (o, sup, who, n) => {
    const { u, v, ...words } = o ?? {}, half = (d) => (sup(d) + sup(V.mul(d, -1))) / 2;
    const base = wordsOf(words, who).reduce((s, [, d, x]) => V.add(s, V.mul(d, amount(x, half(d), who))), [0, 0, 0]);
    if (u === undefined && v === undefined) return base;
    if (!n) throw new Error(who + " has no face here. Replace u and v with directions like left and up");
    return tangent(n).reduce((s, d, i) => ([u, v][i] === undefined ? s : V.add(s, V.mul(d, amount([u, v][i], half(d), who)))), base);
  };
  const record = (x) => {
    const p = Object.getPrototypeOf(x);
    return p !== null && Object.getPrototypeOf(p) === null;
  };
  Object.assign(K, { V, Fr, X, Y, Z, WORDS, wordsOf, amount, offset, tangent, record });
})();

"use strict";
(() => {
  const { V, Fr, X, Y, Z } = K;
  const NOW = 2;
  API.kit = (n) => {
    if (n > NOW) throw new Error("This file uses syntax version " + n + " but this Livwerk build supports only version " + NOW + ". Update Livwerk first");
    if (n !== NOW) throw new Error("kit(" + n + ") is obsolete. Remove this line and use numeric material settings (help kit look)");
  };

  const neg = (v) => V.mul(v, -1);
  K.detail = 1;
  K.slackOf = (p) => {
    if (K.baring) return K.baring;
    const top = K.unit(p), u = top.unit || top.frozen ? top : p.parent ?? p, e = u.unit?.error;
    return K.detail * (e ? e / 1000 : u.slack ??= API.clamp(Math.max(...K.guessed(() => u.extent)) * u.world().s * 0.00025, 0.00004, 0.001));
  };
  K.bevel = (p, most, placing) => {
    const r = p.opts.round;
    if (r === false || r === 0) return 0;
    const m = Math.min(...p.extent), e = typeof r === "number" ? r : Math.min(m * 0.08, 0.004 + m * 0.01, most ?? Infinity);
    return !placing && e * 0.4 < K.slackOf(p) * 0.5 ? 0 : e;
  };
  K.shade = (a) => engine.call("stage.shade", K.detail > 1 ? { ...a, coarse: K.detail } : a);
  K.origin = {
    foot: (p, d) => K.tab(p, "f", d, (q) => K.origin.sole(q, d)),
    sole(p, d) {
      const low = p.sup(neg(d));
      let c = p.mid;
      if (p.path && d[1] > 0.5) return V.had(p.path()[0], p.stretch);
      if (p.kids.length) {
        const h = low + p.sup(d);
        const feet = K.grown(p).map((k) => ({ k, f: k.local() })).filter(({ k, f }) => V.dot(f.t, neg(d)) + f.s * k.sup(Fr.dirBack(f, neg(d))) > low - h * 0.05);
        const lo = [Infinity, Infinity, Infinity], hi = [-Infinity, -Infinity, -Infinity];
        for (const { k, f } of feet) {
          const q = d[1] > 0 ? null : Fr.point(f, k.foot(V.norm(Fr.dirBack(f, d))));
          [X, Y, Z].forEach((a, i) => {
            hi[i] = Math.max(hi[i], q ? q[i] : f.t[i] + f.s * k.sup(Fr.dirBack(f, a)));
            lo[i] = Math.min(lo[i], q ? q[i] : f.t[i] - f.s * k.sup(Fr.dirBack(f, neg(a))));
          });
        }
        if (feet.length) c = V.mul(V.add(lo, hi), 0.5);
      }
      return V.add(V.flat(c, d), V.mul(d, -low));
    },
    rest(p, rough) {
      const drawn = (q) => !q.how && (q.asis || q.path || q.kind === "lathe" || q.kind === "extrude" || q.kids.length > 0 && q.kids.every(drawn));
      const held = K.stand(p, rough);
      if (held) return held;
      if (p.kind === "group" || p.kind === "csg" || p.kind === "mesh" && !p.own || (K.sealed(p) ? p.seal.drawn : drawn(p))) return rough;
      return { ...rough, t: neg(Fr.point(rough, p.foot(Y))) };
    },
  };

  const thin = (pts, e) => {
    const keep = new Set([0, pts.length - 1]);
    const cut = (a, b) => {
      let far = 0, at = -1;
      for (let i = a + 1; i < b; i++) {
        const d = pts[b].map((x, k) => x - pts[a][k]), q = pts[i].map((x, k) => x - pts[a][k]);
        const t = API.clamp(d.reduce((s, x, k) => s + x * q[k], 0) / Math.max(1e-18, d.reduce((s, x) => s + x * x, 0)), 0, 1);
        const off = Math.sqrt(q.reduce((s, x, k) => s + (x - d[k] * t) ** 2, 0));
        if (off > far) [far, at] = [off, i];
      }
      if (far <= e) return;
      keep.add(at);
      cut(a, at);
      cut(at, b);
    };
    cut(0, pts.length - 1);
    return [...keep].sort((a, b) => a - b);
  };
  const sides = (p, r) => Math.ceil(180 / API.acosd(1 - Math.min(K.slackOf(p) / Math.max(r, 1e-6), 0.5)) / 4) * 4;
  const few = (n, least = 6) => Math.max(least, 2 * Math.round(n / Math.sqrt(Math.max(1, K.detail)) / 2));
  const turns = (p, r, least) => API.clamp(sides(p, r), few(r < 0.005 ? least : 32), 160);
  K.rings = {
    ring: (p, r) => turns(p, r, 12),
    ball: (p, r) => [turns(p, r, 16), Math.max(few(8, 4), Math.round(turns(p, r, 16) / 2))],
    lathe: (p, r) => (p.opts.segs > 16 ? Math.min(p.opts.segs, turns(p, r, 16)) : p.opts.segs ?? turns(p, r, 16)),
    side: (p, r) => API.clamp(sides(p, r), few(8, 5), 160),
    tube: () => few(20, 5),
    cap: () => (K.detail > 20 ? [45] : K.detail > 3 ? [70, 35] : [80, 60, 40, 20]),
    cell: () => API.clamp(Math.sqrt(K.detail), 1, 3),
    edge: (p, r) => API.clamp(Math.ceil(45 / API.acosd(1 - Math.min(0.5, K.slackOf(p) / r))), 1, 6),
    run: (p, pts) => thin(pts, K.slackOf(p) * 0.6),
  };
})();

"use strict";
(() => {
  const { V, Fr, X, Y, Z, WORDS } = K;
  const neg = (v) => V.mul(v, -1);
  const initialValue = (p) => p.game?.hinge?.value ?? p.game?.rail?.value;
  const all = [];
  const links = [];
  let used = new Map();
  const say = (p) => "“" + p.name + "”";

  class Piece {
    constructor(name, kind, spec, opts = {}) {
      this.name = String(name);
      this.kind = kind;
      this.spec = spec;
      if (opts.key !== undefined || opts.tags !== undefined) opts = K.identify(this, opts);
      this.opts = opts.mat != null ? { ...opts, mat: K.worned(this, opts.mat) } : opts;
      this.stretch = [1, 1, 1];
      this.size = 1;
      this.flip = false;
      this.parent = null;
      this.kids = [];
      this.how = null;
      this.nudges = [];
      this.fixed = null;
      this.ids = null;
      this.hidden = false;
      this.meant(opts);
      this.site = new Error();
      all.push(this);
    }
    open(what) {
      if (this.ids) throw new Error(say(this) + " is already built; cannot " + what + ". Move this step before build() or rendering");
      if (this.fixed) throw new Error(say(this) + " already anchors another part; cannot " + what + ". Position it before attaching other parts");
    }
    meant(o) {
      if (o.float) this.afloat = true;
      if (o.through) this.through = true;
    }
    place(how, what) {
      this.open(what);
      if (this.held) throw new Error(say(this) + " was positioned by " + say(this.held) + " via assemble. Change the assembly rules or use .pose or .drag instead of placing it separately");
      K.touch(this.parent);
      this.site = new Error();
      this.how = how;
      return this;
    }
    local() {
      if (this.due) K.settle(this);
      if (this.fixed) return this.fixed;
      if (this.busy) throw new Error(say(this) + " has a circular placement dependency");
      this.busy = true;
      const host = this.guest && this.parent, was = host && host.fixed;
      try {
        const rough = { ...Fr.ID, s: this.size, flip: this.flip };
        if (host) [host.fixed, this.parent] = [this.guest.local(), host.parent];
        let f = this.how ? this.how(this, rough) : K.origin.rest(this, rough);
        for (const n of this.nudges) f = n(f);
        const value = initialValue(this);
        if (value !== undefined) f = K.jointFrame(this, f, value);
        this.fixed = f = host ? Fr.then(Fr.inv(host.fixed), f) : f;
        K.fixing?.push(this);
        if (!K.sealed(this) && this.opts.over) K.drape(this, f);
        return f;
      } catch (e) {
        if (!e.sited) Object.assign(e, { sited: true, stack: e + this.site.stack.slice(this.site.stack.indexOf("\n")) });
        throw e;
      } finally {
        this.busy = false;
        if (host) [host.fixed, this.parent] = [was, host];
      }
    }
    world() {
      const f = this.local();
      return this.parent ? Fr.then(this.parent.world(), f) : f;
    }
    seen(space = null) {
      const over = new Set();
      for (let q = space; q; q = q.parent) over.add(q);
      const up = (q, stop) => {
        let f = Fr.ID;
        for (; q && !stop(q); q = q.parent) f = Fr.then(q.local(), f);
        return [f, q];
      };
      const [f, top] = up(this, (q) => over.has(q));
      if (top === space) return f;
      return Fr.then(Fr.inv(up(space, (q) => q === top)[0]), f);
    }
    sup(d) {
      if (this.due) K.settle(this);
      return K.tab(this, K.guess ? "g" : "s", d, (p) => p.wide(d));
    }
    wide(d) {
      if (this.kids.length) {
        const now = K.now(this);
        if (now !== this) return now.wide(d);
        if (K.warped(this) && !K.guess) return K.boxed(this, d);
        let best = -Infinity;
        for (const k of K.grown(this)) {
          const f = k.local();
          best = Math.max(best, V.dot(f.t, d) + f.s * k.sup(Fr.dirBack(f, d)));
        }
        return K.guess || !K.crisp(this) ? best : Math.min(best, K.boxed(this, d));
      }
      return K.reach(this, V.had(d, this.stretch));
    }
    get mid() {
      return [X, Y, Z].map((d) => (this.sup(d) - this.sup(neg(d))) / 2);
    }
    get extent() {
      return [X, Y, Z].map((d) => this.sup(d) + this.sup(neg(d)));
    }
    foot(d) {
      return K.origin.foot(this, d);
    }
    adopt(list, who) {
      for (const k of K.flat(list)) {
        if (!(k instanceof Piece)) throw new Error(who + " accepts only parts" + (K.recipeOf(k) ? ", but this is a " + K.recipeOf(k).title + " recipe. Place it first: recipe.between(a, b), recipe.support(at), or region.fit(recipe)" : ""));
        if (k.parent) throw new Error(say(k) + " already belongs to " + say(k.parent) + ". A part can belong to only one group");
        if (k.fixed && !k.parent) k.fixed = null;
        k.parent = this;
        this.kids.push(k);
      }
      return this;
    }
    named(name) {
      K.touch(this.parent);
      this.name = String(name);
      return this;
    }
    guide() {
      K.touch(this.parent);
      this.hidden = true;
      return this;
    }
    look(mat) {
      if (this.ids) throw new Error(say(this) + " is already built. Set the material before building");
      K.touch(this);
      K.wear(this, mat);
      if (this.husk || this.spec.chain) this.kids[0].look(K.stockOf(mat) ? this.opts.mat : mat);
      return this;
    }
    noise(o) {
      K.touch(this);
      this.opts.noise = typeof o === "number" ? { amount: o } : o;
      return this;
    }
    round(r, where) {
      K.touch(this);
      if (this.kind === "csg") return K.rimmed(this, r, where);
      if (where === undefined) {
        this.opts.round = r;
        return this;
      }
      const core = this.husk ? this.kids[0] : this, back = (d) => (this.husk ? Fr.dirBack(core.local(), d) : d);
      if (!["box", "extrude", "cylinder"].includes(core.kind)) throw new Error(say(this) + " cannot select edges: only box, cyl, cone, plate and slab accept a second round argument");
      const all = [].concat(where), odd = all.find((w) => w !== "upright" && !WORDS[w]);
      if (odd) throw new Error(say(this) + " round does not recognize " + odd + ". Use \"top\", \"bottom\", \"front\", \"back\", \"left\" or \"right\" for edges around a face, \"upright\" for vertical edges, or a list like [\"top\", \"upright\"]");
      core.opts.round = r;
      core.opts.edge = { face: all.filter((w) => w !== "upright").map((w) => back(WORDS[w])), along: all.includes("upright") ? [back(Y)] : [] };
      return this;
    }
    swing(what, side, range, sides, how, opts) {
      if (!sides.includes(side) || !Array.isArray(range) || range.length !== 2 || !range.every(Number.isFinite)) throw new Error(say(this) + " " + what + " expects " + how);
      const joint = { side, range };
      if (opts !== undefined || initialValue(this) !== undefined) {
        this.open("change the initial joint position");
        if (this.game?.[what === "rail" ? "hinge" : "rail"]) throw new Error(say(this) + " cannot combine hinge and rail when setting an initial position");
        if (opts !== undefined) {
          const value = opts?.value, unit = what === "rail" ? " m" : " degrees";
          if (!opts || typeof opts !== "object" || Array.isArray(opts) || !Number.isFinite(value) || !(range[0] <= value && value <= range[1])) throw new Error(say(this) + " " + what + " expects {value: initialValue} as the third argument, in the range " + range.join(" … ") + unit);
          if (this.seal || K.under(this) || this.held || this.mated || this.guest || this.flip) throw new Error(say(this) + " " + what + ": initial position requires an unsealed, unassembled, unmirrored standalone part");
          joint.value = value;
          joint.range = [range[0], range[1]];
        }
      }
      K.touch(this);
      this.game = { ...this.game, [what]: joint };
      return this;
    }
    hinge(side, range = [0, 90], opts) {
      return this.swing("hinge", side, range, ["left", "right", "top", "bottom"], ".hinge(\"left\", [0, 95]): axis side and rotation range in degrees (positive opens forward)", opts);
    }
    rail(side, range = [0, 0.3], opts) {
      return this.swing("rail", side, range, ["left", "right", "up", "down", "front", "back"], ".rail(\"front\", [0, 0.35]): slide direction and range in meters", opts);
    }
    spot(name) {
      const s = this.spots?.[name];
      if (s) s.tag ??= name;
      if (!s) throw new Error(say(this) + " has no anchor named " + name + (this.spots ? ". Available: " + Object.keys(this.spots).join(", ") : ". Define it with group(name, […], { spots: { " + name + ": hook.bottom } })"));
      return s;
    }
    collide(what = true) {
      if (![true, false, "box", "sphere", "cylinder", "hull", "mesh"].includes(what)) throw new Error(say(this) + " collide accepts false (disabled), true (original shape), \"box\", \"sphere\", \"cylinder\", \"hull\" or \"mesh\"");
      K.touch(this);
      this.game = { ...this.game, collide: what };
      return this;
    }
    grow(k) {
      this.open("scale");
      K.touch(typeof k === "number" ? this.parent : this);
      const v = typeof k === "number" ? [k, k, k] : k;
      if (typeof k === "number") this.size *= k;
      else if (this.kids.length) throw new Error(say(this) + " is a group. Use one number for uniform scaling");
      else this.stretch = V.had(this.stretch, v);
      return this;
    }
    mirror() {
      this.open("mirror left to right");
      K.touch(this.parent);
      this.flip = !this.flip;
      return this;
    }
    copy() {
      throw new Error("copy was renamed. Use .clone(" + (arguments[0] ? JSON.stringify(arguments[0]) : "") + ")");
    }
    clone(name, o) {
      if (o) return K.identify(this.clone(name), o, true);
      if (K.sealed(this)) return Object.assign(K.again(this), { name: name ?? this.name, key: undefined, frozen: this.frozen, tagged: this.tagged, size: this.size, flip: this.flip, how: this.how, nudges: [...this.nudges], afloat: this.afloat, through: this.through });
      const c = new Piece(name ?? this.name, this.kind, this.spec, { ...this.opts });
      Object.assign(c, { frozen: this.frozen, stretch: this.stretch, size: this.size, flip: this.flip, how: this.how, nudges: [...this.nudges], path: this.path, soft: this.soft, game: this.game, unit: this.unit, own: this.own, redo: this.redo, asis: this.asis, scan: this.scan, taken: this.taken, stood: this.stood, raw: this.raw, born: this.born, afloat: this.afloat, through: this.through, crew: this.crew, zones: this.zones, laid: this.laid, tagged: this.tagged, wiring: this.wiring, born: this.born });
      if (this.kids.length) {
        const map = new Map();
        for (const k of this.kids) {
          const placed = k.local(), value = initialValue(k);
          const f = value ? K.jointFrame(k, placed, -value) : placed;
          const d = k.clone();
          d.key = k.key;
          d.how = () => f;
          d.nudges = [];
          d.size = 1;
          d.rest = f.s;
          d.flip = false;
          map.set(k, d);
          d.parent = c;
          c.kids.push(d);
        }
      }
      if (c.kind === "mesh" && !c.own) K.seize(c, true);
      return c;
    }
    toString() {
      return this.name;
    }
    toJSON() {
      return this.name;
    }
  }

  class Spot {
    constructor(piece, d, o = {}) {
      Object.assign(this, { piece, d, off: {}, turns: [], ...o });
    }
    slide(o) {
      return new Spot(this.piece, this.d, { ...this, off: { ...this.off, ...o } });
    }
    turn(o) {
      return new Spot(this.piece, this.d, { ...this, turns: [...this.turns, ...K.wordsOf(o, say(this.piece) + " turn").map(([, d, v]) => [d, Number(v)])] });
    }
    find(space) {
      const p = this.piece;
      if (this.end !== undefined) return this.onPath(space);
      if (!this.sky && !this.turns.length && !Object.keys(this.off).length && K.shaped(p)) return K.onPlane(this, space);
      const f = p.seen(space);
      let d = this.sky ? Fr.dirBack(f, Y) : this.d;
      for (const [a, deg] of this.turns) {
        const side = V.flat(a, d);
        if (V.len(side) < 1e-6) throw new Error(say(p) + " cannot turn: direction is parallel to the ray");
        d = V.norm(V.add(V.mul(d, API.cosd(deg)), V.mul(V.norm(side), API.sind(deg))));
      }
      const plain = !Object.keys(this.off).length;
      const off = plain && !this.turns.length && (p.kind === "group" || p.kids.length && !K.crisp(p)) ? V.flat(V.sub(p.foot(neg(d)), p.mid), d) : V.flat(K.offset(this.off, (a) => p.sup(a), say(p), d), d);
      const hit = K.probe(p, d, off, !plain);
      return { p: Fr.point(f, hit.p), n: V.norm(Fr.dir(f, hit.n)), m: [Fr.dir(f, X), Fr.dir(f, Y), Fr.dir(f, Z)], t: K.tangent(hit.n).map((x) => V.norm(Fr.dir(f, x))), who: p, d: Fr.dir(f, d) };
    }
    onPath(space) {
      let p = this.piece;
      while (p.husk) p = p.kids[0];
      p = K.core(p);
      if (K.bent(this.piece)) throw new Error(say(this.piece) + ": tip, root and along are unreliable after bending or wrapping. Use surface or closestPoint");
      const f = p.seen(space), { at, along, r } = K.walk(p, this.end);
      const dir = V.norm(Fr.dir(f, along));
      return { p: Fr.point(f, at), n: this.end >= 1 ? dir : this.end <= 0 ? neg(dir) : Y, m: [Fr.dir(f, X), Fr.dir(f, Y), Fr.dir(f, Z)], who: p, r: r * f.s, line: true };
    }
  }

  class Point {
    constructor(p, n = Y) {
      Object.assign(this, { p, n });
    }
    slide(o) {
      return new Point(V.add(this.p, K.offset(o, () => 0, "this point", this.n)), this.n);
    }
    find(space) {
      const f = space ? Fr.inv(space.world()) : Fr.ID;
      return { p: Fr.point(f, this.p), n: V.norm(Fr.dir(f, this.n)), m: [Fr.dir(f, X), Fr.dir(f, Y), Fr.dir(f, Z)], who: null };
    }
  }

  class Local extends Point {
    slide(o) {
      return new Local(V.add(this.p, K.offset(o, () => 0, "this point", this.n)), this.n);
    }
    find(space) {
      return space ? { p: this.p, n: this.n, m: [X, Y, Z], who: null } : super.find(space);
    }
  }

  class Stuck extends Point {
    constructor(piece, p, n) {
      super(p, n);
      this.piece = piece;
    }
    slide(o) {
      return new Stuck(this.piece, V.add(this.p, K.offset(o, () => 0, "this point", this.n)), this.n);
    }
    find(space) {
      const f = this.piece.seen(space);
      return { p: Fr.point(f, this.p), n: V.norm(Fr.dir(f, this.n)), m: [Fr.dir(f, X), Fr.dir(f, Y), Fr.dir(f, Z)], who: null };
    }
  }

  for (const k of ["top", "bottom", "left", "right", "front", "back"]) {
    Object.defineProperty(Piece.prototype, k, { get() { return new Spot(this, WORDS[k]); } });
  }
  Object.defineProperty(Piece.prototype, "above", { get() { return new Spot(this, Y, { sky: true }); } });
  Object.defineProperty(Piece.prototype, "tip", { get() { return new Spot(this, Y, { end: 1 }); } });
  Object.defineProperty(Piece.prototype, "root", { get() { return new Spot(this, Y, { end: 0 }); } });
  Piece.prototype.along = function (t) {
    return new Spot(this, Y, { end: API.clamp(t, 0, 1) });
  };
  Piece.prototype.side = function (o) {
    return new Spot(this, Z).turn(o);
  };

  K.flat = (l) => (l?.none ? lost(l.none) : Array.isArray(l) ? l.flatMap(K.flat) : l && l.each && l.left ? [l.left, l.right].flatMap(K.flat) : l ? [l] : []);
  const lost = (who) => {
    throw new Error(who + " function did not return a part. With braces use an explicit return: (c) => { …; return leg }");
  };
  K.made = (who, l) => {
    const all = Array.isArray(l) ? l : [l.left, l.right];
    if (all.length && all.every((x) => x === undefined)) Object.defineProperty(l, "none", { value: who });
    return l;
  };
  K.spot = (x, dflt) => {
    if (x instanceof Spot || x instanceof Point) return x;
    if (x instanceof Piece) return x[dflt];
    if (Array.isArray(x) && x.length === 3 && x.every((v) => typeof v === "number")) return new Local(x);
    if (Array.isArray(x?.point)) return x.of ? new Stuck(x.of.piece, x.of.p, x.of.n) : new Point(x.point, x.normal);
    if (x === null) throw new Error("Expected a position, got null: " + (K.missed?.() ?? "surface and raycast return null on a miss. Check before use"));
    if (x === API.ground || x === undefined) return new Point([0, 0, 0]);
    if (x && x.left instanceof Piece) throw new Error("This is a mirrored pair. Specify .left or .right");
    throw new Error("Expected a part (body), a location (body.top or head.front.turn({left: 20})) or a point [x, y, z], got " + String(x));
  };
  K.unique = (name) => {
    const n = used.get(name) ?? 0;
    used.set(name, n + 1);
    return n ? K.unique(name + (n + 1)) : name;
  };
  let turn = 0;
  const spare = new Set();
  const there = (l) => engine.call("__marks", l);
  K.fresh = (name) => name + "~" + ++turn;
  K.source = (p) => {
    const { id } = p.spec;
    if (p.own && p.redo && !there([id])[0]) {
      engine.call(p.redo[0], { id, ...p.redo[1] });
      spare.add(id);
    }
    return id;
  };
  K.spares = (l) => {
    const was = [...spare];
    if (l) {
      spare.clear();
      l.forEach((id) => spare.add(id));
    }
    return was;
  };
  K.sweepUp = () => {
    const l = [...spare], marks = l.length ? there(l) : [], left = l.filter((_, i) => marks[i]);
    spare.clear();
    if (left.length) engine.call("mesh.delete", { ids: left });
  };
  K.used = () => {
    const was = new Map(used);
    return () => { used = was; };
  };
  K.scope = (fn) => {
    const was = used;
    used = new Map();
    try {
      return fn();
    } finally {
      used = was;
    }
  };
  K.roots = () => all.filter((p) => !p.parent && !p.hidden && (!K.manual || p.added));
  Object.assign(K, { Piece, Spot, Point, all, links, say });
})();

"use strict";
(() => {
  const { V, Fr, Piece, Spot, Point } = K;
  const neg = (v) => V.mul(v, -1);
  const call = (n, a) => engine.call(n, a);
  const felt = new Map();
  K.feel = (ask) => {
    if (ask.ids) return call("sculpt.probe", ask).hits;
    const key = JSON.stringify(ask);
    if (!felt.has(key)) felt.set(key, call("sculpt.probe", ask).hits);
    return felt.get(key);
  };
  const vec = (x, who) => {
    const v = typeof x === "number" ? [x, x, x] : x;
    if (!Array.isArray(v) || v.length !== 3 || !v.every(Number.isFinite)) throw new Error(who + " expects a number or [width, height, depth] in meters");
    return v;
  };
  const list = (x) => (Array.isArray(x) ? x : [x]);
  const most = (l, f) => l.reduce((m, x) => Math.max(m, f(x)), -Infinity);

  const blend = (...l) => l[0][0].map((_, k) => l.reduce((s, [v, w]) => s + v[k] * w, 0));
  const size = (v) => Math.sqrt(v.reduce((s, x) => s + x * x, 0));
  const slopes = (p, h) => {
    const n = p.length - 1, d = h.map((x, i) => blend([p[i + 1], 1 / x], [p[i], -1 / x]));
    const straight = (i) => i > 0 && i < n && size(blend([d[i - 1], 1 / size(d[i - 1])], [d[i], -1 / size(d[i])])) < 0.01;
    const rows = p.map((_, i) => {
      if (straight(i)) return [0, 1, 0, blend([d[i - 1], h[i] / (h[i - 1] + h[i])], [d[i], h[i - 1] / (h[i - 1] + h[i])])];
      if (i === 0) return [0, 2, 1, blend([d[0], 3])];
      if (i === n) return [1, 2, 0, blend([d[n - 1], 3])];
      return [1 / h[i - 1], 2 / h[i - 1] + 2 / h[i], 1 / h[i], blend([d[i - 1], 3 / h[i - 1]], [d[i], 3 / h[i]])];
    });
    for (let i = 1; i <= n; i++) {
      const w = rows[i][0] / rows[i - 1][1];
      rows[i][1] -= w * rows[i - 1][2];
      rows[i][3] = blend([rows[i][3], 1], [rows[i - 1][3], -w]);
    }
    const m = [];
    for (let i = n; i >= 0; i--) m[i] = i < n ? blend([rows[i][3], 1 / rows[i][1]], [m[i + 1], -rows[i][2] / rows[i][1]]) : blend([rows[i][3], 1 / rows[i][1]]);
    return m;
  };
  const FINE = 24;
  K.curve = (raw, inner) => {
    const p = raw.filter((q, i) => !i || size(blend([q, 1], [raw[i - 1], -1])) > 1e-9);
    if (p.length < 3) return p;
    if (!inner && p.length > 4 && size(blend([p[0], 1], [p[p.length - 1], -1])) < 1e-6) return K.curve([...p.slice(-4, -1), ...p, ...p.slice(1, 4)], true).slice(3 * FINE, (p.length + 2) * FINE + 1);
    const h = p.slice(1).map((q, i) => Math.sqrt(size(blend([q, 1], [p[i], -1])))), m = slopes(p, h), out = [];
    for (let s = 0; s < h.length; s++) {
      for (let i = 0; i < FINE; i++) {
        const t = i / FINE, t2 = t * t, t3 = t2 * t;
        out.push(blend([p[s], 2 * t3 - 3 * t2 + 1], [m[s], (t3 - 2 * t2 + t) * h[s]], [p[s + 1], 3 * t2 - 2 * t3], [m[s + 1], (t3 - t2) * h[s]]));
      }
    }
    out.push(p[p.length - 1]);
    return out;
  };
  const turned = (p) => {
    const flat = (a, b) => (a[0] === 0 || b[0] === 0) && a[1] === b[1], from = flat(p[0], p[1]) ? 1 : 0, to = p.length - (flat(p[p.length - 1], p[p.length - 2]) ? 1 : 0);
    return [...p.slice(0, from), ...K.curve(p.slice(from, to)).map((q) => [Math.max(0, q[0]), q[1]]), ...p.slice(to)];
  };

  K.ringed = (p) => p[0][0] === p[p.length - 1][0] && p[0][1] === p[p.length - 1][1] && p[0][0] > 0;
  const boundsReach = (b, d) => d[0] * (d[0] > 0 ? b[1][0] : b[0][0]) + d[1] * (d[1] > 0 ? b[1][1] : b[0][1]) + d[2] * (d[2] > 0 ? b[1][2] : b[0][2]);
  const REACH = {
    ball: (s, d) => V.len(V.had(s.r, d)),
    box: (s, d) => Math.abs(d[0]) * s.size[0] / 2 + Math.abs(d[1]) * s.size[1] / 2 + Math.abs(d[2]) * s.size[2] / 2,
    cylinder(s, d) {
      const q = Math.sqrt(d[0] * d[0] + d[2] * d[2]);
      return Math.max(q * s.r - d[1] * s.h / 2, q * s.r_top + d[1] * s.h / 2);
    },
    torus: (s, d) => Math.sqrt(d[0] * d[0] + d[2] * d[2]) * s.r + s.tube * V.len(d),
    lathe: (s, d) => most(s.profile, (p) => Math.sqrt(d[0] * d[0] + d[2] * d[2]) * p[0] + d[1] * p[1]),
    extrude: (s, d) => most(s.outline, (p) => d[0] * p[0] + d[1] * p[1]) + Math.abs(d[2]) * s.depth / 2,
    limb(s, d, piece) {
      const p = piece.path(), r = list(s.r), l = V.len(d);
      if (piece.opts.strip && s.flat < 1) {
        let up = s.side ?? K.lie(piece);
        return most(p.map((q, i) => {
          const t = V.norm(V.sub(p[Math.min(i + 1, p.length - 1)], p[Math.max(i - 1, 0)])), u = V.flat(up, t), at = i / Math.max(1, p.length - 1) * (r.length - 1), k = Math.min(Math.floor(at), Math.max(0, r.length - 2)), big = API.lerp(r[k], r[Math.min(k + 1, r.length - 1)], at - k);
          if (V.len(u) > 1e-6) up = V.norm(u);
          const a = Math.abs(V.dot(d, up)), b = Math.abs(V.dot(d, V.cross(up, t)));
          return V.dot(q, d) + big * (s.side ? a + b * s.flat : b + a * s.flat);
        }), (x) => x);
      }
      const wide = (i) => {
        if (!piece.opts.crisp) return l;
        const t = V.norm(V.sub(p[Math.min(i + 1, p.length - 1)], p[Math.max(i - 1, 0)]));
        return V.len(V.flat(d, t));
      };
      return most(p.map((q, i) => V.dot(q, d) + wide(i) * r[Math.min(r.length - 1, Math.round(i / Math.max(1, p.length - 1) * (r.length - 1)))]), (x) => x);
    },
    mesh(s, d, piece) {
      s.box ??= call("sculpt.probe", { ids: [K.source(piece)] }).bounds;
      return boundsReach(s.box, d);
    },
  };
  K.reach = (piece, d) => {
    const f = REACH[piece.kind];
    if (!f) throw new Error("Unknown part type: " + piece.kind);
    return f(piece.spec, d, piece);
  };

  K.parts = (piece, f, op) => {
    const s = piece.spec;
    if (piece.kids.length) {
      const now = K.now(piece);
      if (now !== piece) return K.parts(now, f, op);
      const l = K.meltable(piece, op);
      if (l) return l.flatMap(([k, how]) => K.parts(k, Fr.then(f, k.local()), how));
    }
    const where = Fr.placed(f, piece.stretch);
    const more = {};
    if (op) more.op = op;
    if (piece.soft !== undefined) more.blend = piece.soft;
    for (const k of ["noise", "grow", "sym"]) if (piece.opts[k] !== undefined) more[k] = piece.opts[k];
    if (piece.opts.mat !== undefined && !op) more.mat = K.paint(piece.opts.mat);
    if (piece.kind === "mesh" || piece.kids.length) return [{ kind: "mesh", id: piece.kind === "mesh" ? K.source(piece) : K.bare(piece), ...where, ...more }];
    const { box: _, ...own } = s;
    const one = { kind: piece.kind, ...own, ...more, ...where };
    if (piece.kind === "limb") {
      one.path = piece.path();
      delete one.side;
      if (s.side) delete one.flat;
      else if ((one.flat ?? 1) < 1) one.up = K.lie(piece);
      one.curve = false;
      if (piece.opts.crisp && !piece.opts.strip) one.butt = true;
    }
    if (piece.kind === "extrude") delete one.holes;
    if (piece.kind === "lathe" && piece.opts.segs <= 16) one.segs = piece.opts.segs;
    if (["box", "cylinder", "extrude"].includes(piece.kind)) one.round = piece.opts.edge ? 0 : K.bevel(piece, piece.kind === "extrude" ? piece.spec.depth * 0.3 : undefined, true);
    return [one];
  };

  K.castOn = (whole, rays) => {
    const piece = K.now(whole);
    const ask = piece.kind === "mesh" && piece.stretch.every((k) => k === 1) ? { ids: [K.source(piece)], rays } : K.crisp(piece) ? { ids: [K.bare(piece)], rays } : { parts: K.parts(piece, Fr.ID).map((p) => ({ ...p, mat: undefined })), blend: K.blendOf(piece), rays };
    return K.feel(ask).map((h) => h && { p: h.slice(0, 3), n: h.slice(3, 6) });
  };
  K.probe = (piece, d, off, asked) => K.tab(piece, asked ? "P" : "p", [d, off], (p) => seekOn(p, d, off, asked));
  const seekOn = (whole, d, off, asked) => {
    const piece = K.now(whole), mid = piece.mid;
    const start = (o) => V.add(V.add(mid, o), V.mul(d, piece.sup(d) - V.dot(mid, d) + 0.05 * (piece.sup(d) + piece.sup(neg(d))) + 0.001));
    const cast = (os) => K.castOn(piece, os.map((o) => [...start(o), ...neg(d)]));
    const [one] = cast([off]);
    if (one && !(asked && V.dot(one.n, d) < 0.9995 && V.dot(one.n, d) > 0.2)) return one;
    const [, u, w] = Fr.basis(d, Math.abs(d[1]) > 0.9 ? [0, 0, 1] : [0, 1, 0]).map((_, i, m) => m[[1, 0, 2][i]]);
    const hu = [piece.sup(u) - V.dot(mid, u), piece.sup(neg(u)) + V.dot(mid, u)], hw = [piece.sup(w) - V.dot(mid, w), piece.sup(neg(w)) + V.dot(mid, w)];
    if (one) {
      const reach = Math.min(...hu, ...hw) * 0.2, high = V.dot(one.p, d);
      const level = cast([0.5, 1].flatMap((k) => Array.from({ length: 12 }, (_, i) => V.add(off, V.add(V.mul(u, reach * k * API.cosd(i * 30)), V.mul(w, reach * k * API.sind(i * 30))))))).filter((h) => h && V.dot(h.n, d) > 0.9995).map((h) => V.dot(h.p, d)), top = Math.max(...level);
      return level.filter((x) => top - x < 1e-5).length < 4 || top < high || top - high > reach ? one : { p: V.add(one.p, V.mul(d, top - high)), n: d };
    }
    if (asked) {
      const wide = [Math.min(...hu), Math.min(...hw)];
      for (const k of [0.04, 0.08, 0.13, 0.2]) {
        const near = cast(Array.from({ length: 12 }, (_, i) => V.add(off, V.add(V.mul(u, wide[0] * k * API.cosd(i * 30)), V.mul(w, wide[1] * k * API.sind(i * 30)))))).filter(Boolean).sort((a, b) => V.dot(b.p, d) - V.dot(a.p, d))[0];
        if (near) return near;
      }
      const over = V.len(off);
      throw new Error("Ray missed " + K.say(piece) + ": offset from center is " + over.toFixed(3) + " m, beyond the edge. Maximum distance on either side of center: " + hu.map((x) => x.toFixed(3)).join(" / ") + ", " + hw.map((x) => x.toFixed(3)).join(" / ") + " m. Use a percentage like \"80%\" to stay inside");
    }
    const grid = [];
    const n = 8;
    for (let i = -n; i <= n; i++) {
      for (let j = -n; j <= n; j++) {
        if (i || j) grid.push(V.add(V.mul(u, (i > 0 ? hu[0] : hu[1]) * i / n * 0.98), V.mul(w, (j > 0 ? hw[0] : hw[1]) * j / n * 0.98)));
      }
    }
    const far = (h) => V.len(V.flat(V.sub(h.p, mid), d)), best = cast(grid).filter(Boolean).sort((a, b) => Math.round(V.dot(V.sub(b.p, a.p), d) * 1e4) || far(a) - far(b))[0];
    if (!best) throw new Error("Cannot find this face on " + K.say(piece) + ". The part may be too thin or hollowed out");
    return best;
  };

  K.walk = (piece, t) => {
    if (K.longBoxes.has(piece)) return { at: [0, (t - 0.5) * piece.extent[1], 0], along: K.Y, r: 0 };
    if (!piece.path && piece.kind !== "cylinder") throw new Error(K.say(piece) + " has no endpoints. tip, root and along require an elongated part such as cyl, limb, tube or rod");
    const p = piece.path ? piece.path().map((q) => V.had(q, piece.stretch)) : [[0, -piece.sup([0, -1, 0]), 0], [0, piece.sup([0, 1, 0]), 0]];
    const cut = p.slice(1).map((q, i) => V.len(V.sub(q, p[i])));
    const total = cut.reduce((a, b) => a + b, 0) || 1;
    let left = t * total, i = 0;
    while (i < cut.length - 1 && left > cut[i]) left -= cut[i++];
    const k = cut[i] ? API.clamp(left / cut[i], 0, 1) : 0;
    const r = list(piece.spec.r ?? piece.spec.radius ?? 0), q = t * (r.length - 1), j = Math.min(Math.floor(q), Math.max(0, r.length - 2));
    return { at: V.mix(p[i], p[i + 1] ?? p[i], k), along: V.norm(V.sub(p[i + 1] ?? p[i], p[i])), r: r.length > 1 ? API.lerp(r[j], r[j + 1], q - j) : r[0] };
  };

  const pathOf = (piece, raw) => {
    let done = null;
    piece.raw = raw;
    piece.resetPath = () => { done = null; };
    const pinned = raw.some((x) => !Array.isArray(x));
    if (pinned) K.depend(piece, raw.filter((x) => !Array.isArray(x)));
    piece.pinned = pinned;
    piece.path = () => {
      if (done) return done;
      const pts = raw.map((x) => {
        if (Array.isArray(x)) return vec(x, K.say(piece) + " path");
        const a = K.spot(x, "mid0");
        return a.find(piece.parent).p;
      });
      const sag = piece.opts.sag;
      if (sag && pts.length === 2) {
        const n = 2 * FINE;
        done = Array.from({ length: n + 1 }, (_, i) => V.sub(V.mix(pts[0], pts[1], i / n), [0, sag * 4 * (i / n) * (1 - i / n), 0]));
      } else done = piece.opts.curve === false || pts.length < 3 ? pts : K.curve(pts);
      return done;
    };
    if (pinned) piece.how = (_, f) => f;
    return piece;
  };
  K.lie = (piece) => {
    if (piece.spec.up) return piece.spec.up;
    const p = piece.path(), v = V.sub(p[p.length - 1], p[0]);
    return Math.abs(v[1]) < 0.6 * V.len(v) ? [0, 1, 0] : [0, 0, 1];
  };
  K.drape = (piece, f) => {
    const who = K.flat(piece.opts.over);
    who.forEach((w) => { K.links.push([piece, w]); K.depend(piece, w); });
    const drawn = piece.drawn ??= piece.path;
    const space = piece.parent, gap = piece.opts.lift ?? (piece.spec.flat ?? 1) * most(list(piece.spec.r), (r) => r) + 0.001;
    const gapped = [], step = most(list(piece.spec.r), (r) => r) * 0.6;
    for (const [i, p, l] of drawn().map((p, i, l) => [i, p, l])) if (!i || i === l.length - 1 || V.len(V.sub(p, gapped.at(-1))) >= step) gapped.push(p);
    const pts = K.curve(gapped.map((p, i) => {
      if (!i) return p;
      let q = Fr.point(f, V.had(p, piece.stretch));
      for (const w of who) {
        const g = w.seen(space), mid = Fr.point(g, w.mid), n = V.norm(V.sub(q, mid));
        const d = Fr.dirBack(g, n), at = Fr.pointBack(g, q), side = V.flat(V.sub(at, w.mid), d);
        let hit = null;
        try { hit = K.probe(w, d, side, true); } catch { continue; }
        const h = V.dot(V.sub(Fr.point(g, hit.p), q), n) + gap;
        if (h > 0) q = V.add(q, V.mul(n, h));
      }
      return V.had(Fr.pointBack(f, q), piece.stretch.map((k) => 1 / k));
    }));
    piece.path = () => pts;
  };
  Object.defineProperty(Piece.prototype, "mid0", { get() { return new K.Middle(this); } });
  K.Middle = class extends Spot {
    constructor(p) {
      super(p, [0, 1, 0]);
    }
    find(space) {
      const f = this.piece.seen(space);
      return { p: Fr.point(f, V.had(this.piece.mid, this.piece.stretch.map(() => 1))), n: Fr.dir(f, [0, 1, 0]), m: f.m, who: this.piece };
    }
  };
  K.pathOf = pathOf;
  K.vec = vec;
  K.turned = turned;
  K.make = (name, kind, spec, opts) => new Piece(name, kind, spec, opts);
})();

"use strict";
(() => {
  const { V, Piece } = K;
  const neg = (v) => V.mul(v, -1);
  const call = (n, a) => engine.call(n, a);
  const COMMON = ["mat", "round", "noise", "grow", "sym", "segs", "crease", "float", "through", "grain"];
  const lit = K.lit = (v) => {
    if (typeof v === "number") return String(+v.toFixed(6));
    if (Array.isArray(v)) return "[" + v.map(lit).join(", ") + "]";
    if (v && K.record(v)) return "{ " + Object.entries(v).filter(([, x]) => x !== undefined).map(([k, x]) => k + ": " + lit(x)).join(", ") + " }";
    return typeof v === "string" ? JSON.stringify(v) : "…";
  };
  const renamed = K.renamed = (title, name, ...args) => {
    throw new Error(title + " now uses named arguments. Use: " + title + "(" + [...(name ? [JSON.stringify(name)] : []), ...args.map(lit)].join(", ") + ")");
  };
  const known = (title, name, o, own) => {
    if (K.defs?.[title]) return;
    const odd = Object.keys(o).find((k) => !COMMON.includes(k) && !own.includes(k));
    if (odd) throw new Error(title + (name ? " " + name : "") + " does not recognize " + odd + ". Options: " + [...own, ...COMMON].join(", "));
  };
  const positive = (v, who) => {
    if (typeof v === "number" && Number.isFinite(v) && v > 0) return v;
    throw new Error(who + " requires a positive number in meters, got " + lit(v));
  };
  const list = (title, own, read) => (...args) => {
    const name = typeof args[0] === "string" ? args.shift() : null, [x, o = {}] = args;
    if (x === undefined) throw new Error(title + " missing dimensions");
    const who = title + (name ? " " + name : ""), got = read(x, o, who, name);
    known(title, name, o, own);
    const p = new Piece(name ?? title, got.kind, got.spec, got.opts ?? o);
    if (got.path) K.pathOf(p, got.path);
    p.born = { title, name, args: [x, o], own };
    return p;
  };
  const named = (title, own, read) => (...args) => {
    const name = typeof args[0] === "string" ? args.shift() : null, [x, o = {}] = args, who = title + (name ? " " + name : "");
    if (Array.isArray(x) || x?.r !== undefined || x?.h !== undefined) {
      const { r, h, ...more } = Array.isArray(x) ? o : x, [a, b] = Array.isArray(x) ? x : [];
      renamed(title, name, own.includes("tube") ? { radius: a ?? r, tube: b, ...more } : { radius: a ?? r, height: b ?? h, ...more });
    }
    if (!x || typeof x !== "object" || x instanceof Piece) throw new Error(who + " expects " + title + "(name, " + (own.includes("tube") ? "{ radius: 0.5, tube: 0.1 }" : "{ radius: 0.1, height: 0.5 }") + ")");
    known(title, name, x, own);
    const { kind, spec, path, opts } = read(x, who), p = new Piece(name ?? title, kind, spec, { ...x, ...opts });
    if (path) K.pathOf(p, path);
    p.born = { title, name, args: [x], own };
    return p;
  };
  Piece.prototype.set = function (o) {
    if (this.spec.chain) return this.kids[0].set(o), this;
    const m = this.born;
    if (!m) throw new Error(K.say(this) + " has no editable dimensions. Use set on ball, box, cyl, lathe, plate or limb parts");
    this.open("resize");
    const [x, more] = m.args, key = K.first[m.title];
    const { [key]: now, points, ...rest } = o, size = now ?? points, args = key ? [size ?? x, { ...more, ...rest }] : [{ ...x, ...o }];
    const q = API[m.title](this.name, ...args);
    K.all.splice(K.all.indexOf(q), 1);
    K.touch(this);
    Object.assign(this, { spec: q.spec, kind: q.kind, opts: { ...q.opts, ...(this.opts.mat && !o.mat ? { mat: this.opts.mat } : {}) }, path: q.path, pinned: q.pinned, born: q.born });
    return this;
  };

  const outline = (pts, who, mend) => {
    if (!Array.isArray(pts) || pts.length < 2) throw new Error(who + " expects points [[x, y], …]");
    if (pts.some((p) => Array.isArray(p) && p.length > 2)) mend(pts.map((p) => (Array.isArray(p) && p[2] ? { at: [p[0], p[1]], round: p[2] } : [p[0], p[1]])));
    return pts.map((p) => {
      const at = Array.isArray(p) ? p : p?.at;
      if (!Array.isArray(at) || at.length !== 2 || !at.every(Number.isFinite)) throw new Error(who + " expects [x, y] or { at: [x, y], round: 0.02 }, got " + lit(p));
      return p.round ? [at[0], at[1], p.round] : [at[0], at[1]];
    });
  };
  const turned = (pts, who) => {
    if (!Array.isArray(pts) || pts.length < 2) throw new Error(who + " expects points [{ radius: 0, height: 0 }, …]");
    return pts.map((x) => {
      const p = Array.isArray(x) && x.length === 2 ? { radius: x[0], height: x[1] } : x;
      if (!Number.isFinite(p?.radius) || !Number.isFinite(p?.height)) throw new Error(who + " expects [radius, height] or { radius: 0.2, height: 0.5, round: 0.01 }, got " + lit(p));
      return p.round ? [p.radius, p.height, p.round] : [p.radius, p.height];
    });
  };
  const soften = (pts, closed, who) => {
    if (!pts.some((p) => p.length > 2)) return pts;
    const n = pts.length, out = [];
    for (const [i, p] of pts.entries()) {
      const r = p[2] ?? 0, at = [p[0], p[1]];
      if (!(r > 0) || !closed && (i === 0 || i === n - 1)) {
        out.push(at);
        continue;
      }
      const go = (q) => { const d = [q[0] - at[0], q[1] - at[1]], l = Math.sqrt(d[0] * d[0] + d[1] * d[1]) || 1; return { d: [d[0] / l, d[1] / l], l }; };
      const a = go(pts[(i + n - 1) % n]), b = go(pts[(i + 1) % n]), half = API.acosd(API.clamp(a.d[0] * b.d[0] + a.d[1] * b.d[1], -1, 1)) / 2;
      if (half > 89.5) {
        out.push(at);
        continue;
      }
      const share = (q, l) => (q[2] > 0 ? l * r / (r + q[2]) : l);
      const t = r / API.tand(half), room = Math.min(share(pts[(i + n - 1) % n], a.l), share(pts[(i + 1) % n], b.l));
      if (t > room + 1e-9) throw new Error(who + " point " + (i + 1) + " [" + at.join(", ") + "] has rounding radius " + r + " too large for adjacent edges. Maximum: " + (room * API.tand(half)).toFixed(4));
      const h = r / API.sind(half), m = [a.d[0] + b.d[0], a.d[1] + b.d[1]], ml = Math.sqrt(m[0] * m[0] + m[1] * m[1]), c = [at[0] + m[0] / ml * h, at[1] + m[1] / ml * h];
      const from = API.atan2d(at[1] + a.d[1] * t - c[1], at[0] + a.d[0] * t - c[0]);
      let turn = API.atan2d(at[1] + b.d[1] * t - c[1], at[0] + b.d[0] * t - c[0]) - from;
      turn -= Math.round(turn / 360) * 360;
      const slack = K.loose ?? Math.max(0.0001, r * 0.0015), k = API.clamp(Math.ceil(Math.abs(turn) / (2 * API.acosd(1 - Math.min(0.5, slack / r)))), 1, 24);
      for (let j = 0; j <= k; j++) out.push([c[0] + r * API.cosd(from + turn * j / k), c[1] + r * API.sind(from + turn * j / k)]);
    }
    return out;
  };
  const uncrossed = (l, who) => {
    const n = l.length, side = (a, b, c) => (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    for (let i = 0; n < 300 && i < n; i++) for (let j = i + 2; j < n - (i ? 0 : 1); j++) {
      const [a, b, c, d] = [l[i], l[(i + 1) % n], l[j], l[(j + 1) % n]];
      if (side(a, b, c) * side(a, b, d) >= 0 || side(c, d, a) * side(c, d, b) >= 0) continue;
      const t = side(c, d, a) / (side(c, d, a) - side(c, d, b)), at = [0, 1].map((k) => +(a[k] + (b[k] - a[k]) * t).toFixed(4));
      engine.call("__warn", who + " has a self-intersecting outline at [" + at.join(", ") + "]. The edge from [" + a.map((x) => +x.toFixed(4)).join(", ") + "] crosses the edge from [" + c.map((x) => +x.toFixed(4)).join(", ") + "], causing reversed or missing faces");
      return l;
    }
    return l;
  };
  const ring = K.ring = (x, who) => (typeof x === "number" || Array.isArray(x) && x.length === 2 && x.every((v) => typeof v === "number") ? x : soften(outline(x, who, () => { throw new Error(who + " expects [x, y] points"); }), true, who));
  K.allowed = known;
  const swept = (name, x, o) => {
    const path = (Array.isArray(x) ? x : []).map((q) => q?.point ?? q).map((q) => (Array.isArray(q) && q.length === 3 && q.every(Number.isFinite) ? q : null));
    if (path.length < 2 || path.includes(null)) throw new Error("A tube with section needs a path of [x, y, z] points. The section [[right, up], …] follows it. Set loop: true to close it");
    known("tube", name, o, ["section", "loop", "up", "radius", "scale", "twist", "to", "curve"]);
    const n = path.reduce((s, p, i) => V.add(s, V.cross(p, path[(i + 1) % path.length])), [0, 0, 0]), d = V.sub(path[1], path[0]);
    const flat = V.norm(n, Math.abs(d[1]) > 0.6 * V.len(d) ? [0, 0, 1] : [0, 1, 0]), k = [1, 2, 0].find((i) => Math.abs(flat[i]) > 0.3) ?? 1;
    const id = K.fresh("_tube"), p = new Piece(name ?? "tube", "mesh", { id }, o), up = o.up ?? (flat[k] < 0 ? neg(flat) : flat);
    if ([o.scale, o.twist, o.to, o.curve].some((x) => x !== undefined && x !== false) || !Array.isArray(Array.isArray(o.section?.[0]) ? o.section[0] : o.section?.[0]?.at)) {
      const soft = o.curve === false || path.length < 3 ? path : K.curve(o.loop ? [...path, path[0]] : path), run = o.loop && o.curve !== false ? soft.slice(0, -1) : soft;
      return Object.assign(p, { own: true, redo: ["mesh.loft", { path: run, section: ring(o.section, "tube section"), to: o.to === undefined ? undefined : ring(o.to, "tube to"), girth: o.scale, twist: o.twist, loop: o.loop, up, crease: o.crease }], asis: true });
    }
    const cut = outline(o.section, "tube section", (l) => renamed("tube", name, "path", { ...o, section: l }));
    const how = { path, section: soften(cut, true, "section"), loop: o.loop, up, miter: true, crease: o.crease ?? 35 };
    return Object.assign(p, { own: true, redo: ["mesh.sweep", how], asis: true });
  };
  const LONG = ["radius", "flat", "up", "curve", "sag", "over", "lift"];
  const long = (title, own, spec) => list(title, own, (x, o, who, name) => {
    const { r, w, t, ...more } = o;
    if (r !== undefined || w !== undefined || t !== undefined) renamed(title, name, "path", own.includes("width") ? { width: w, thick: t, ...more } : { radius: r, ...more });
    if (!Array.isArray(x)) throw new Error(who + " expects [[x, y, z], …] (part locations or surface hits also accepted)");
    const opts = { ...o };
    return { kind: "limb", path: x, opts, spec: spec(o, opts) };
  });
  K.files = new Set();
  const RAW = ["pos", "tris", "uv", "color", "crease", "nrm"];
  const raw = (name, x, o = {}) => {
    const odd = Object.keys(x).find((k) => !RAW.includes(k));
    if (odd || !x.pos || !x.tris) throw new Error("solid expects an object name or a mesh { pos: [[x, y, z], …], tris: [0, 1, 2, …], uv, color, crease, nrm }");
    if (Array.isArray(x.tris[0])) x = { ...x, tris: x.tris.flat() };
    if (x.color?.some((c) => typeof c === "string" || c.length === 3)) {
      const read = (c, i) => {
        const l = typeof c === "string" && /^#[0-9a-f]{6}$/i.test(c) ? [1, 3, 5].map((k) => (parseInt(c.slice(k, k + 2), 16) / 255) ** 2.2) : c;
        if (!Array.isArray(l) || !l.every((v) => v >= 0 && v <= 1)) throw new Error("solid color expects \"#c9a56a\" or [r, g, b] (0 … 1) per vertex. Vertex " + (i + 1) + " has " + lit(c));
        return [...l.map((v) => Math.round(v * 255)), 255];
      };
      x = { ...x, color: x.color.map(read) };
    }
    const id = K.fresh("_raw");
    const box = [Math.min, Math.max].map((f) => [0, 1, 2].map((k) => x.pos.reduce((m, p) => f(m, p[k]), x.pos[0][k])));
    return Object.assign(new Piece(name ?? "mesh", "mesh", { id, box }, o), { own: true, redo: ["mesh.raw", x], asis: true });
  };
  const whole = (...a) => {
    const p = list("solid", [], (x) => ({ kind: "mesh", spec: { id: String(x) } }))(...a);
    return K.files.has(p.spec.id) ? Object.assign(p, { scan: true }) : p;
  };
  const round = long("tube", LONG, (o, opts) => {
    opts.crisp = true;
    return { r: o.radius ?? 0.01 };
  });
  const flat = (title) => list(title, ["depth", "holes"], (x, o, who, name) => {
    const { holes, ...more } = o, mend = (l) => renamed(title, name, l, { ...more, holes });
    const cuts = holes?.map((h) => outline(h, who + " hole", (l) => renamed(title, name, x, { ...more, holes: holes.map((q) => (q === h ? l : q)) })));
    return { kind: "extrude", spec: { outline: uncrossed(soften(outline(x, who, mend), true, who), who), depth: o.depth ?? 0.02, holes: cuts?.map((h) => soften(h, true, who + " hole")) } };
  });
  const plate = flat("plate"), slab = flat("slab");
  const post = (top) => (o, who) => ({ kind: "cylinder", spec: { r: positive(o.radius, who + " radius"), r_top: o.top ?? (top === undefined ? o.radius : top), h: positive(o.height, who + " height") } });
  const POST = ["radius", "height", "top"];
  Object.assign(API, {
    ball: list("ball", [], (x, o, who, name) => {
      if (x?.r !== undefined) renamed("ball", name, x.r);
      return { kind: "ball", spec: { r: K.vec(x, who) } };
    }),
    box: list("box", [], (x, o, who, name) => {
      if (x?.size !== undefined) renamed("box", name, x.size, { ...x, size: undefined });
      return { kind: "box", spec: { size: K.vec(x, who) } };
    }),
    cyl: named("cyl", POST, post()),
    cone: named("cone", POST, post(0)),
    rod: named("rod", POST, (o, who) => {
      const r = positive(o.radius, who + " radius"), h = positive(o.height, who + " height");
      return { kind: "limb", path: [[0, 0, 0], [0, h, 0]], opts: { crisp: true }, spec: { r: o.top !== undefined ? [r, o.top] : r } };
    }),
    torus: named("torus", ["radius", "tube"], (o, who) => ({ kind: "torus", spec: { r: positive(o.radius, who + " radius"), tube: positive(o.tube, who + " tube") } })),
    lathe: list("lathe", ["curve"], (x, o, who, name) => {
      const raw = turned(x, who);
      const done = o.curve ? K.turned(raw) : soften(raw, false, who);
      const rim = K.ringed(done) ? done : [[0, done[0][1]], ...done, [0, done[done.length - 1][1]]];
      const p = rim.reduce((s, a, i) => s + a[0] * rim[(i + 1) % rim.length][1] - rim[(i + 1) % rim.length][0] * a[1], 0) < 0 ? [...done].reverse() : done;
      if (K.ringed(p)) return { kind: "lathe", spec: { profile: p } };
      const [from, to] = [p[0], p[p.length - 1]], high = Math.max(...p.map((q) => q[1]));
      if (from[0] > 0 && to[0] > 0 && high - Math.max(from[1], to[1]) > (high - Math.min(...p.map((q) => q[1]))) * 0.05) engine.call("__warn", who + " has an open profile; the base was filled. Repeat the first point at the end for a hollow shape");
      return { kind: "lathe", spec: { profile: [...(from[0] > 0 ? [[0, from[1]]] : []), ...p, ...(to[0] > 0 ? [[0, to[1]]] : [])] } };
    }),
    plate,
    slab: (...args) => slab(...args).lay("front"),
    limb: long("limb", LONG, (o) => ({ r: o.radius ?? 0.05, flat: o.flat, up: o.up })),
    tube: (...args) => {
      const [name, x, o] = typeof args[0] === "string" ? args : [null, ...args];
      return o?.section ? swept(name, x, o) : round(...args);
    },
    ribbon: long("ribbon", ["width", "thick", "side", "up", "curve", "sag", "over", "lift"], (o, opts) => {
      const w = [].concat(o.width ?? 0.03), t = o.thick ?? 0.003;
      Object.assign(opts, { crisp: true, strip: true });
      return { r: w.map((v) => v / 2), flat: Math.min(1, t / Math.max(...w)), up: o.up, side: o.side };
    }),
    solid: (a, b, c) => (typeof a === "object" ? raw(null, a, b) : b?.pos ? raw(a, b, c) : typeof b === "string" ? whole(a, b, c) : whole(a, a, b)),
  });
  API.words = (name, str, o = {}) => {
    const id = K.fresh("_" + name);
    const how = { text: str, size: o.size ?? 0.1, depth: o.depth ?? 0.02, font: o.font, align: "center", steps: K.detail > 1 ? Math.max(2, Math.round(6 / Math.sqrt(K.detail))) : undefined };
    return Object.assign(new Piece(name, "mesh", { id }, o), { own: true, redo: ["mesh.text", how] });
  };
})();

"use strict";
(() => {
  const { V, Fr, X, Y, Z, WORDS, Piece, Spot } = K;
  const neg = (v) => V.mul(v, -1);
  const HOW = ["sink", "gap", "lean", "spin", "follow", "float", "through", "by"];
  const rest = (o) => Object.fromEntries(Object.entries(o).filter(([k]) => !HOW.includes(k)));
  const heightOf = (p, d) => p.sup(d) + p.sup(neg(d));
  const link = (a, b, o, kind) => {
    if (o.gap > 0) a.afloat = true;
    a.meant(o);
    const { by, gap, sink, spin } = o;
    a.placement = kind;
    a.placementData = { by: typeof by === "string" ? by : undefined, gap, sink, spin };
    if (b) {
      K.links.push([a, b]);
      a.base = b;
    }
  };

  const pose = (piece, o, y, z, pivot, p, off, was) => {
    let m = Fr.basis(y, z);
    if (o.spin) m = Fr.basis(m[1], V.turn(m[2], m[1], o.spin));
    for (const [, d, v] of K.wordsOf(o.lean, K.say(piece) + " lean")) {
      const to = Fr.app(Fr.basis(y, z), d);
      const k = V.cross(y, to);
      if (V.len(k) < 1e-6) throw new Error("lean accepts only left, right, front or back");
      m = m.map((c) => V.turn(c, V.norm(k), Number(v)));
    }
    if (was) m = [0, 1, 2].map((j) => m.reduce((s, c, k) => V.add(s, V.mul(c, was[k][j])), [0, 0, 0]));
    const f = { m, t: [0, 0, 0], s: piece.size, flip: piece.flip };
    return { ...f, t: V.sub(V.add(p, off), Fr.point(f, pivot)) };
  };

  const snug = (piece, a, f, pivot, d) => {
    const tall = heightOf(piece, d) * piece.size;
    if (!a.who || a.line) return a.line ? Math.min(a.r ?? 0, tall * 0.2) : 0;
    const [u, , w] = d === Y ? [X, Y, Z] : Fr.basis(d, Math.abs(d[1]) > 0.9 ? Z : Y), wide = [u, w].map((k) => heightOf(piece, k) / 2), out = (q, s) => V.add(V.mul(u, wide[0] * q[0] * s), V.mul(w, wide[1] * q[1] * s));
    let flat = 0;
    const base = (q) => {
      const from = V.add(V.add(pivot, out(q, 1)), V.mul(d, -0.5 * heightOf(piece, d) - 0.01));
      return [...from, ...d];
    };
    const ring = Array.from({ length: 8 }, (_, i) => [API.cosd(i * 45), API.sind(i * 45)]);
    const sizes = [0.9, 0.7, 0.45];
    const parts = K.parts(piece, Fr.ID).map((p) => ({ ...p, mat: undefined }));
    const hits = K.feel({ parts, blend: K.blendOf(piece), rays: sizes.flatMap((s) => ring.map((q) => base(V2(q, s)))) });
    for (const [i, s] of sizes.entries()) {
      const up = hits.slice(i * 8, i * 8 + 8).filter(Boolean).map((h) => V.dot(V.sub(h.slice(0, 3), pivot), d));
      if (up.length >= 6 && up.every((u) => u < heightOf(piece, d) * 0.03)) {
        flat = s;
        break;
      }
    }
    if (!flat) return tall * 0.06;
    const who = a.who, g = who.seen(a.space), n = a.n;
    const back = (p) => Fr.pointBack(g, p);
    const rays = ring.map((q) => {
      const p = Fr.point(f, V.add(pivot, out(q, flat)));
      return [...back(V.add(p, V.mul(n, tall))), ...V.norm(Fr.dirBack(g, neg(n)))];
    });
    const tp = K.parts(who, Fr.ID).map((p) => ({ ...p, mat: undefined }));
    const drops = K.feel(who.kind === "mesh" ? { ids: [K.source(who)], rays } : { parts: tp, blend: K.blendOf(who), rays }).map((h) => (h ? V.dot(V.sub(a.p, Fr.point(g, h.slice(0, 3))), n) : 0));
    const most = Math.max(0, ...drops);
    return most < tall * 0.002 ? 0 : Math.min(most, tall * 0.2);
  };
  const V2 = (q, s) => [q[0] * s, q[1] * s];

  const seat = (spot, o) => (piece) => {
    const space = piece.parent;
    const a = spot.find(space);
    a.space = space;
    if (spot.sky && !o.follow && !spot.turns.length && !Object.keys(spot.off).length) a.n = Y;
    const n = a.n, flatTop = (V.dot(n, Y) > 0.82 || a.line) && !o.follow;
    const y = flatTop && !(spot instanceof ContourPoint) ? Y : n;
    let z = flatTop || spot instanceof ContourPoint ? a.m[2] : V.flat(neg(Y), n);
    if (V.len(z) < 1e-3) z = a.m[2];
    const was = piece.laid && V.dot(piece.laid[1], y) > 0.9 ? piece.laid : undefined, up = was ? was[1] : Y;
    const pivot = K.grip(piece, o, () => piece.foot(up));
    const f = pose(piece, o, y, z, pivot, a.p, [0, 0, 0], was);
    const sink = typeof o.sink === "number" ? o.sink : o.sink ? K.amount(o.sink, heightOf(piece, up) * piece.size, K.say(piece) + " sink") : o.gap || typeof o.by === "string" ? 0 : snug(piece, a, f, pivot, up);
    return { ...f, t: V.add(f.t, V.mul(n, (o.gap ?? 0) - sink)) };
  };
  const held = (p, w) => {
    if (w === "origin") return [0, 0, 0];
    if (w === "center") return p.mid;
    if (w === "bottom" || w === "top") return p.foot(w === "top" ? neg(Y) : Y);
    if (p.spots?.[w]) return p.spot(w).find(p).p;
    if (WORDS[w] || w === "tip" || w === "root") return p[w].find(p).p;
    throw new Error(K.say(p) + ": unknown by value " + w + ". Options: origin (local origin), center, bottom, top, left, right, front, back, tip, root" + (p.spots ? ", " + Object.keys(p.spots).join(", ") : ""));
  };
  K.grip = (piece, o, dflt) => (o.by === undefined ? dflt() : Array.isArray(o.by) ? o.by : typeof o.by === "string" ? held(piece, o.by) : K.spot(o.by, "mid0").find(piece).p);
  const sunk = (me, o, d) => (o.sink === undefined || o.sink === false ? 0 : K.amount(o.sink === true ? "6%" : o.sink, heightOf(me, d) * me.size, K.say(me) + " sink"));
  const put = (me, x, o, by) => {
    if (!Array.isArray(x)) return me.pin(x, { by, ...o });
    const p = K.vec(x, K.say(me) + " position");
    me.meant(o);
    Object.assign(me, { base: undefined, placement: undefined, placementData: undefined, wiring: undefined });
    return me.place((q) => pose(q, o, Y, Z, K.grip(q, o, () => (by === "center" ? q.mid : q.foot(Y))), p, [0, 0, 0]), "reposition");
  };
  const at = (x, dflt, o) => {
    const s = K.spot(x, dflt), more = rest(o);
    return Object.keys(more).length ? s.slide(more) : s;
  };

  Object.assign(Piece.prototype, {
    on(x, o = {}) {
      const s = at(x, "above", o);
      link(this, s.piece, o, "on");
      return this.place(seat(s, o), "reposition");
    },
    under(x, o = {}) {
      const s = at(x, "bottom", o);
      link(this, s.piece, o, "under");
      return this.place((me) => {
        const a = s.find(me.parent);
        return pose(me, o, Y, a.m[2], me.foot(neg(Y)), a.p, [0, (typeof o.sink === "number" ? o.sink : 0) - (o.gap ?? 0), 0]);
      }, "reposition");
    },
    hang(x, o = {}) {
      const s = at(x, "bottom", o);
      link(this, s.piece, { ...o, gap: 0 }, "hang");
      this.hung = true;
      return this.place((me) => {
        const a = s.find(me.parent);
        const mid = me.mid;
        const top = K.grip(me, o, () => [mid[0], me.sup(Y), mid[2]]);
        const low = a.line ? a.r ?? 0 : 0;
        return pose(me, o, Y, a.m[2], top, a.p, [0, -(o.gap ?? 0) - low * 0.6 + (typeof o.sink === "number" ? o.sink : 0), 0]);
      }, "reposition");
    },
    against(x, o = {}) {
      const s = at(x, "front", o), hug = o.follow ?? (o.u !== undefined || o.v !== undefined);
      link(this, s.piece, o, "against");
      return this.place((me) => {
        const a = s.find(me.parent), out = hug ? a.n : V.flat(a.n, Y);
        if (V.len(out) < 0.2) throw new Error(K.say(me) + ": target face points up or down. Use on to rest on it, hang or under to suspend, or follow: true to align the back flush");
        const mid = me.mid, z = V.norm(out), up = hug ? (a.t ?? K.tangent(a.n))[1] : Y;
        const pivot = K.grip(me, o, () => [mid[0], mid[1], -me.sup(neg(Z))]);
        return pose(me, { ...o, spin: undefined }, V.turn(up, z, o.spin ?? 0), z, pivot, a.p, V.mul(z, (o.gap ?? 0) - sunk(me, o, Z)));
      }, "reposition");
    },
    beside(x, word, o = {}) {
      const d = WORDS[word];
      if (!(x instanceof Piece)) throw new Error("beside requires a target part");
      if (!d || d[1]) throw new Error("beside expects left, right, front or back as its second argument");
      if (!o.gap) link(this, x, o, "beside");
      this.base = undefined;
      return this.place((me) => {
        const f = x.seen(me.parent), more = K.offset(rest(o), (a) => x.sup(a), K.say(me), d);
        const mine = { m: Fr.basis(Y, f.m[2]), t: [0, 0, 0], s: me.size, flip: me.flip };
        if (o.spin) mine.m = mine.m.map((c) => V.turn(c, Y, o.spin));
        const w = V.norm(Fr.dir(f, d)), foot = Fr.point(mine, me.foot(Y));
        const edge = V.dot(f.t, w) + f.s * x.sup(Fr.dirBack(f, w)), own = me.size * me.sup(Fr.dirBack(mine, neg(w)));
        const c = Fr.point(f, x.mid), low = V.dot(f.t, Y) - f.s * x.sup(Fr.dirBack(f, neg(Y)));
        let t = V.add(V.flat(V.sub(c, foot), Y), V.mul(Y, low - foot[1]));
        t = V.add(V.flat(t, w), V.mul(w, edge + own + (o.gap ?? 0)));
        return { ...mine, t: V.add(t, V.mul(Fr.dir(f, more), f.s)) };
      }, "reposition");
    },
    inside(x, o = {}) {
      if (!(x instanceof Piece)) throw new Error("inside requires a container part");
      link(this, x, o, "inside");
      return this.place((me) => {
        const f = x.seen(me.parent);
        const p = Fr.point(f, V.add(x.mid, K.offset(rest(o), (a) => x.sup(a), K.say(me))));
        return pose(me, o, Y, f.m[2], me.mid, p, [0, 0, 0]);
      }, "reposition");
    },
    at(p, o = {}) {
      return put(this, p, o, "bottom");
    },
    center(p, o = {}) {
      return put(this, p, o, "center");
    },
    shift(o) {
      this.open("move");
      const v = K.offset(o, () => 0, K.say(this) + " shift");
      K.touch(this.parent);
      this.nudges.push(Object.assign((f) => ({ ...f, t: V.add(f.t, v) }), { data: { shift: o } }));
      return this;
    },
    lay(to, spin = 0) {
      const d = Array.isArray(to) ? V.norm(to) : WORDS[to];
      if (!d) throw new Error("lay needs a direction for the top end: left, right, front, back, down or [x, y, z]");
      if (this.how || this.parent) throw new Error(K.say(this) + " is already placed. Call lay before on, hang or other placement operations");
      const m = Fr.basis(d, Math.abs(d[1]) > 0.9 ? Z : [0, -1, 0]);
      this.how = (_, f) => ({ ...f, m: spin ? Fr.basis(d, V.turn(m[2], d, spin)) : m });
      const g = K.make(this.name, "group", { blend: 0 }, {}).adopt([this], "lay");
      g.husk = true;
      g.laid = m;
      return g;
    },
    pin(x, o = {}) {
      const s = at(x, "mid0", o);
      link(this, s.piece, o, "pin");
      if (Array.isArray(x)) this.placementData.at = [...x];
      return this.place((me) => {
        const a = s.find(me.parent);
        const own = K.grip(me, o, () => me.mid);
        return pose(me, o, Y, a.m[2], own, a.p, V.mul(a.n, (o.gap ?? 0) - sunk(me, o, Y)));
      }, "reposition");
    },
    melt(blend) {
      K.touch(this);
      this.soft = blend;
      return this;
    },
  });

  Object.assign(K, { tie: link, posed: pose });
  K.hooks = (p, spots) => {
    if (spots) p.spots = { ...p.spots, ...Object.fromEntries(Object.entries(spots).map(([k, x]) => [k, Array.isArray(x) ? new Inner(p, K.spot(x).p) : K.spot(x, "above")])) };
    return p;
  };
  class Inner extends Spot {
    constructor(piece, at) {
      super(piece, Y, { at });
    }
    slide(o) {
      return new Inner(this.piece, V.add(this.at, K.offset(o, () => 0, "this anchor", Y)));
    }
    find(space) {
      const f = this.piece.seen(space);
      return { p: Fr.point(f, this.at), n: V.norm(Fr.dir(f, Y)), m: [Fr.dir(f, X), Fr.dir(f, Y), Fr.dir(f, Z)], who: null };
    }
  }
  API.ground = Object.freeze({ toString: () => "ground" });
  const groupSlots = new WeakMap();
  K.groupSlot = (child) => groupSlots.get(child);
  API.group = (name, list, o = {}) => {
    if (typeof name !== "string") throw new Error("group expects a name first: group(\"hat\", [brim, crown])");
    const { spots, slots, ...opts } = o, p = K.make(name, "group", {}, opts), at = K.all.length - 1;
    try {
      p.adopt(list, "group");
    } catch (e) {
      K.all.splice(at, 1);
      throw e;
    }
    if (!p.kids.length) throw new Error("group(\"" + name + "\") contains no parts");
    if (slots !== undefined) K.slotGroup(p, slots);
    return K.hooks(p, spots);
  };
  K.slotGroup = (p, slots) => {
    if (!slots || typeof slots !== "object" || !(K.record(slots) || Object.getPrototypeOf(slots) === null))
      throw new Error("Use group slots like { handle: pull }");
    const names = new Map();
    for (const [key, child] of Object.entries(slots)) {
      if (!key.trim()) throw new Error("Group slot names cannot be empty");
      if (!(child instanceof Piece) || child.parent !== p || !p.kids.includes(child))
        throw new Error("group slots." + key + " requires a direct child of this group");
      if (names.has(child)) throw new Error("A group part cannot have both slots " + names.get(child) + " and " + key);
      names.set(child, key);
    }
    for (const [child, key] of names) groupSlots.set(child, { name: key, kids: p.kids });
  };
  API.both = (fn) => {
    const one = (side) => {
      const r = fn(side, side === "left" ? 1 : -1);
      return Array.isArray(r) ? API.group("pair", r) : r;
    };
    return K.made("both", { left: one("left"), right: one("right"), each: true });
  };
  const pct = (x) => (typeof x === "number" ? x : parseFloat(x));
  const scaled = (r, k) => (typeof r === "number" ? r * k : pct(r) * k + "%");
  API.corners = (inset, fn) => K.made("corners", [["left", "front"], ["right", "front"], ["right", "back"], ["left", "back"]].map(([a, b], i) => fn(Array.isArray(inset) ? { [a]: inset[0], [b]: inset[1] } : { [a]: inset, [b]: inset }, i, a, b)));
  const spread = (title, own, o, fn, old) => {
    if (typeof o === "number") K.renamed(title, null, old, "(at, i) => …");
    if (typeof fn !== "function" || !o || typeof o !== "object") throw new Error(title + " expects " + title + "(" + K.lit(old) + ", (at, i) => part)");
    const odd = Object.keys(o).find((k) => !own.includes(k));
    if (odd) throw new Error(title + " does not recognize " + odd + ". Options: " + own.join(", "));
    if (!(Number.isInteger(o.count) && o.count >= 0)) throw new Error(title + " count must be an integer (number of instances)");
    return o;
  };
  API.around = (o, fn, f3, o4) => {
    const { count: n, radius: r = 0, from = 0, span = 360 } = spread("around", ["count", "radius", "from", "span"], o, fn, { count: typeof o === "number" ? o : 6, radius: typeof o === "number" ? fn : 0.3, ...o4 });
    return K.made("around", Array.from({ length: n }, (_, i) => {
      const a = from + span * i / (span < 360 ? Math.max(1, n - 1) : n);
      return fn({ left: scaled(r, API.sind(a)), front: scaled(r, API.cosd(a)), spin: a }, i, a);
    }));
  };
  class ContourPoint extends Spot {
    constructor(p, n, z) {
      super(null, n);
      this.p = p;
      this.m = Fr.basis(n, z);
    }
    find() {
      return { p: this.p, n: this.m[1], m: this.m, who: null };
    }
    slide(o) {
      const off = K.offset(o, () => 0, "contour placement point");
      return new ContourPoint(V.add(this.p, Fr.app(this.m, off)), this.m[1], this.m[2]);
    }
    turn() {
      throw new Error("Contour placement points have no surface. Use spin in on to adjust orientation");
    }
  }
  class RowPoint extends Spot {
    constructor(a, b, t) {
      super(a.piece === b.piece ? a.piece : null, Y);
      Object.assign(this, { a, b, t });
    }
    find(space) {
      const a = this.a.find(space), b = this.b.find(space);
      return { p: V.mix(a.p, b.p, this.t), n: Y, m: Fr.ID.m, who: null };
    }
    slide() {
      throw new Error("Interior row points are for positioning only. Move the endpoint anchors first");
    }
    turn() {
      throw new Error("Interior row points have no surface and cannot use turn");
    }
  }
  Object.assign(K, { RowPoint, ContourPoint, Inner });
  const rowPath = (x, label) => {
    const who = "row between " + label;
    if (x instanceof Piece) {
      let p = x;
      while (p.husk) p = p.kids[0];
      p = K.core(p);
      if (K.bent(x) || (!p.path && p.kind !== "cylinder" && !K.longBoxes.has(p))) throw new Error(who + " must be an elongated part supporting along");
      return (t) => x.along(t);
    }
    if (!Array.isArray(x) || x.length !== 2 || x[0] === undefined || x[1] === undefined) throw new Error(who + " must be [start, end] or an elongated part supporting along");
    const [a, b] = x.map((q) => K.spot(Array.isArray(q) ? K.vec(q, who) : q, "mid0"));
    return (t) => t === 0 ? a : t === 1 ? b : new RowPoint(a, b, t);
  };
  API.row = (o, fn, f3, o4) => {
    if (o && typeof o === "object" && "between" in o) {
      if (typeof fn !== "function") throw new Error("row between requires (from, i, to) => part");
      const { count: n, between, ends = false } = spread("row", ["count", "between", "ends", "start"], o, fn);
      if (!Array.isArray(between) || between.length !== 2) throw new Error("row between expects [startPath, endPath]");
      if (typeof ends !== "boolean") throw new Error("row ends must be true or false");
      const a = K.isContour(between[0]), b = K.isContour(between[1]);
      if (a !== b) throw new Error("row between cannot mix closed contours and open paths. Supply two Contours or two open paths");
      if (a) {
        if (ends) throw new Error("Closed contours have no endpoints; row cannot use ends: true");
        const { start = 0 } = o;
        if (!Number.isFinite(start) || start < 0 || start > 1) throw new Error("row start must be between 0 and 1");
        if (!n) return K.made("row", []);
        const from = between[0].sample({ count: n, start }), to = between[1].sample({ count: n, start });
        return K.made("row", from.map((point, i) => fn(point, i, to[i])));
      }
      if ("start" in o) throw new Error("row start is only for sampling between two closed contours");
      const start = rowPath(between[0], "start path"), end = rowPath(between[1], "end path");
      return K.made("row", Array.from({ length: n }, (_, i) => {
        const t = n === 1 ? 0.5 : ends ? i / (n - 1) : (i + 1) / (n + 1);
        return fn(start(t), i, end(t));
      }));
    }
    if (K.isContour(o?.along)) {
      if (typeof fn !== "function") throw new Error("Contour placement with row requires (at, i) => part");
      const { along, face = "tangent", ...sampling } = o;
      if (!["tangent", "out", "in"].includes(face)) throw new Error("row face must be tangent, out or in");
      const points = K.sampleContour(along, sampling, (p, n, t) =>
        new ContourPoint(p, n, face === "tangent" ? t : face === "out" ? V.cross(t, n) : V.cross(n, t)));
      return K.made("row", points.map((point, i) => fn(point, i)));
    }
    const { count: n, gap, along = "left" } = spread("row", ["count", "gap", "along"], o, fn, { count: typeof o === "number" ? o : 4, gap: typeof o === "number" ? fn : 0.5, ...o4 });
    if (!Number.isFinite(gap)) throw new Error("row gap is the center-to-center distance in meters");
    return K.made("row", Array.from({ length: n }, (_, i) => fn({ [along]: (i - (n - 1) / 2) * gap }, i)));
  };
  API.scatter = (o, fn, o3) => {
    const { count: n, seed = 1, radius = "85%", apart = 0.8 / Math.sqrt(o?.count), square } = spread("scatter", ["count", "seed", "radius", "apart", "square"], o, fn, { count: typeof o === "number" ? o : 20, seed: 1, ...o3 });
    const out = [], r = pct(radius) / 100;
    for (let i = 0, k = 0; out.length < n && i < n * 60; i++) {
      const a = API.rand(seed * 7919 + k++) * 2 - 1, b = API.rand(seed * 7919 + k++) * 2 - 1;
      if (!square && a * a + b * b > 1 || out.some((q) => (q[0] - a) ** 2 + (q[1] - b) ** 2 < apart * apart)) continue;
      out.push([a, b]);
    }
    return K.made("scatter", out.map(([a, b], i) => fn({ left: a * r * 100 + "%", front: b * r * 100 + "%", spin: API.rand(seed * 104729 + i) * 360 }, i)));
  };
})();

"use strict";
(() => {
  const INNER = { weave: "For fabric use part.material = fabric({ thread: 1.6 }).cut()", fiber: "Use wood({ … }).cut(), bark({ … }).cut() or metal({ … }).cut().brush() for brushed metal. For other streaks use noise: [width, length]", grain: "Use hide({ grain: 1.4 }).cut() for leather or rock({ grain: 2 }).cut() for stone. For other spots use noise", crack: "Use bark({ … }).cut() for bark or rock({ … }).cut() for stone" }, OPEN = ["noise", "grid"], TILE = [...OPEN, ...Object.keys(INNER)], SHAPES = [...OPEN, "drip"], PLACE = ["top", "foot", "hollow", "edge"];
  const WHOLE = { metal: "surf.metal", rough: "surf.rough", coat: "surf.coat", coat_rough: "surf.coat_rough", clear: "surf.transmit", ior: "surf.ior", soft: "surf.trans", aniso: "surf.aniso", coat_even: "surf.coat_even" }, TINT = { sheen: "surf.sheen", soft_color: "surf.trans_color" };
  const SPEC = ["name", "color", ...Object.keys(WHOLE), ...Object.keys(TINT), "alpha", "glow", "strand", "two_sided", "image", "on", "tile", "seed", "size", "each", "one", "game", "kind"], ONLY = { aniso: "For elongated highlights use metal({ … }).cut().brush() or fabric({ … }).cut().polish(0.9)", coat_even: "For an even clear coat use fabric({ … }).cut().coat()", twill: "Use fabric({ twill: 2 }) for twill" }, LAYER = ["color", "mix", "bump", "rough", "metal", "amount", "gap", "shift", "twill", "vary", "turn", "seed"];
  const PLAIN = { name: "默认", color: "#b9bab6", rough: 0.55 };
  const HOW = "look({ color: \"#c9a56a\", rough: 0.6 }); add on: [{ noise: 40, color: \"#8a6a3c\", mix: 0.5 }] for texture (mm). Use stock for wood, stone, fabric, leather or metal (help kit stock). For realism, import m from \"asset:name\" then use .look(m)";
  const plain = (x) => x && K.record(x);
  const made = new Map(), known = new Map();
  K.worn = new Map();

  const color = (c, who) => {
    if (typeof c === "string" && /^#[0-9a-f]{3}$/i.test(c)) return "#" + [...c.slice(1)].map((x) => x + x).join("");
    if (typeof c === "string" && /^#[0-9a-f]{6}$/i.test(c) || Array.isArray(c) && c.length === 3 && c.every(Number.isFinite)) return c;
    throw new Error(who + " color must be \"#c9a56a\" or [r, g, b] (0 … 1), got " + JSON.stringify(c));
  };
  const open = (l, i) => {
    const was = plain(l) && Object.keys(INNER).find((k) => l[k] !== undefined);
    if (was) throw new Error("on layer " + (i + 1) + " does not support " + was + ": " + INNER[was]);
    if (l?.twill !== undefined) throw new Error("on layer " + (i + 1) + " does not support twill: " + ONLY.twill);
  };
  const layer = (l, i) => {
    const who = "on layer " + (i + 1);
    if (!plain(l)) throw new Error(who + " expects { shape: millimeters, color, mix, bump, … }. Shapes: " + SHAPES.join(", "));
    const shape = [...SHAPES, ...Object.keys(INNER)].filter((s) => l[s] !== undefined), spots = PLACE.filter((s) => l[s] !== undefined), odd = Object.keys(l).find((k) => ![...SHAPES, ...Object.keys(INNER), ...PLACE, ...LAYER, "from", "off"].includes(k));
    if (odd) throw new Error(who + " does not recognize " + odd + ". Shapes: " + SHAPES.join(", ") + "; placement: " + PLACE.join(", ") + "; other options: " + LAYER.join(", ") + ", from, off");
    if (shape.length > 1 || !shape.length && !spots.length) throw new Error(who + " requires one shape (" + SHAPES.join(", ") + ") or a placement: top (angle from up in degrees), foot (mm from base), hollow (recess width) or edge (edge width)");
    const size = shape.length ? l[shape[0]] : undefined, nums = [].concat(size ?? 1);
    if (nums.length > 2 || !nums.every((x) => x > 0)) throw new Error(who + " " + shape[0] + " expects millimeters or [width, length]");
    for (const k of spots) if (!(Number.isFinite(l[k]) && l[k] > 0)) throw new Error(who + " " + k + " requires a positive number (" + (k === "top" ? "degrees" : "mm") + ")");
    if (l.from !== undefined && shape[0] !== "drip") throw new Error(who + ": from is for drip. Specify the parts whose edges the water drips from");
    const out = { shape: shape[0], size: nums };
    for (const k of [...PLACE, ...LAYER]) if (l[k] !== undefined) out[k] = l[k];
    if (l.color !== undefined) out.color = Array.isArray(l.color) && !l.color.every(Number.isFinite) ? l.color.map((c) => color(c, who)) : color(l.color, who);
    if (l.from !== undefined) out.from = [].concat(l.from).map(String);
    return out;
  };
  const placed = (l) => PLACE.some((k) => l[k] !== undefined), tiled = (l) => TILE.includes(l.shape) && !placed(l);
  const lin = (c) => (typeof c === "string" ? [1, 3, 5].map((i) => (parseInt(c.slice(i, i + 2), 16) / 255) ** 2.2) : c);
  const hush = (fn) => {
    const quiet = K.quiet;
    K.quiet = true;
    try {
      return fn();
    } finally {
      K.quiet = quiet;
    }
  };
  const call = (n, a) => API.forge.call(n, Object.fromEntries(Object.entries(a).filter(([, v]) => v !== undefined)));
  const shared = new Map();
  const sharing = ({ name, color, ...spec }, over) => {
    const on = [].concat(spec.on ?? []);
    return !over && on.length && on.every((l) => l.color === undefined && TILE.some((s) => l[s] !== undefined) && !placed(l)) ? "_" + K.short(JSON.stringify(spec)) : undefined;
  };
  const pic = (path) => {
    const id = "图 " + path;
    if (!pics.has(id)) pics.add(id) && call("tex.load", { id, path, max: 2048 });
    return id;
  };
  const pics = new Set();
  const paint = (id, over, spec, reach) => {
    const on = [].concat(spec.on ?? []).map(layer), cloud = (l) => l.shape === "noise" && l.bump === undefined && !Array.isArray(l.color), solid = !over && on.some((l) => !tiled(l)) && on.filter(tiled).every(cloud);
    const flat = solid ? [] : on.filter(tiled), extra = on.filter((l) => !flat.includes(l));
    const seed = spec.seed ?? parseInt(K.short(id).slice(0, 5), 36) % 10007, draft = engine.call("__draft", null);
    const set = Object.fromEntries(Object.entries(WHOLE).filter(([k]) => spec[k] !== undefined).map(([k, to]) => [to, spec[k]]));
    for (const [k, to] of Object.entries(TINT)) if (spec[k] !== undefined) set[to] = k === "sheen" && typeof spec[k] === "number" ? [spec[k], spec[k], spec[k]] : lin(color(spec[k], k));
    if (spec.aniso && flat.some((l) => ["weave", "fiber"].includes(l.shape))) set["surf.aniso_map"] = 1;
    if (spec.glow !== undefined) {
      if (Array.isArray(spec.glow) && spec.glow.length === 2) throw new Error("glow now takes named arguments. Use glow: " + K.lit({ color: spec.glow[0], power: spec.glow[1] }));
      const { temperature, color: c = temperature && K.kelvin(temperature), power = 3 } = plain(spec.glow) ? spec.glow : { color: spec.glow };
      set["surf.emit_rgb"] = lin(color(c, "glow")).map((x) => x * power);
    }
    for (const k of Object.keys(spec)) if (k.includes(".")) set[k] = spec[k];
    const px = spec.size ?? (K.near ? Math.min(2048, K.side ?? 2048) : undefined);
    const build = (name, layers, plain) => {
      const r = call("tex.surface", { id: name, over, bricks: extra.some((l) => l.edge !== undefined) || undefined, color: plain ? undefined : spec.color, plain, rough: spec.rough ?? (over ? undefined : PLAIN.rough), metal: spec.metal, tile: spec.tile, reach, seed: plain ? spec.seed ?? 1 : seed, near: K.near, size: draft ? 512 : px, layers: layers.map((l) => Object.fromEntries(Object.entries(l).filter(([k]) => !PLACE.includes(k)))) });
      for (const f of draft ? [] : r?.faint ?? []) engine.call("__warn", "“" + id + "” layer " + f.shape + " will fade. Each tile spans " + r.tile.map((x) => +x.toFixed(3)).join(" × ") + " m; features below " + +f.finest_mm.toFixed(2) + " mm are not visible. Use tile: " + +f.tile_m.toFixed(3) + (f.because === f.layer ? "" : " or reduce the " + f.because_shape + " layer"));
      return r;
    };
    const { "surf.rough": rough, "surf.metal": metal, ...rest } = set, both = { kind: spec.strand ? "hair" : undefined, two_sided: spec.two_sided ?? (spec.strand || undefined), game: spec.game };
    if (flat.length) {
      const same = sharing(spec, over);
      if (same && !shared.has(same)) shared.set(same, build(same, flat, true)?.lift);
      if (same) call("mat.tint", { name: id, from: same, color: spec.color, lift: shared.get(same) });
      else build(id, flat);
      if (Object.keys(rest).length || both.kind || both.two_sided || both.game) call("mat.set", { name: id, set: rest, ...both });
    } else if (over) build(id, []);
    else call("mat.set", { name: id, color: spec.color ?? (spec.image ? "#ffffff" : PLAIN.color), tex: spec.image && pic(spec.image), ...both, set: { "surf.rough": PLAIN.rough, ...(spec.strand ? { "surf.metal": 0.3 } : {}), ...set } });
    if (spec.alpha !== undefined) call("mat.tint", { name: id, from: id, alpha: spec.alpha });
    if (extra.length) {
      const layers = extra.map((l, i) => {
        const mat = TILE.includes(l.shape) && (l.shape !== "noise" || l.bump !== undefined || Array.isArray(l.color?.[0]) || typeof l.color === "object" && typeof l.color[0] === "string") ? id + "·" + (i + 1) : undefined;
        if (mat) build(mat, [...flat, l]);
        return { ...l, mat, seed: l.seed ?? seed + i * 101, seams: l.hollow !== undefined && flat.some((q) => ["grid", "weave", "crack"].includes(q.shape)) || undefined };
      });
      K.worn.set(id, { layers, size: draft ? 512 : spec.size && Math.min(spec.size, 4096) });
    }
  };
  const textured = (spec, over) => over !== undefined || [].concat(spec.on ?? []).map(layer).some(tiled);
  const waiting = new Map();
  K.ready = (roots, args) => {
    if (!waiting.size && roots) {
      const prime = (p) => {
        if (K.sealed(p)) K.fixed(p);
        else if (p.kind === "group") p.kids.forEach(prime);
      };
      roots.forEach(prime);
    }
    if (!waiting.size) return;
    const far = {}, seek = (p) => {
      if (K.fixed(p)) {
        for (const [m, x] of Object.entries(K.sizes(p))) if (waiting.has(m)) far[m] = Math.max(far[m] ?? 0, x * p.world().s);
        return;
      }
      if (p.kids.length && p.kind === "group") return p.kids.forEach(seek);
      for (const mat of K.matsOf(p)) if (waiting.has(mat)) far[mat] = Math.max(far[mat] ?? 0, Math.max(...p.extent) * p.world().s);
    };
    roots?.forEach(seek);
    const said = roots ? null : JSON.stringify(args) ?? "", most = {};
    for (const [id, { from }] of waiting) if (from) far[from] = Math.max(far[from] ?? 0, far[id] ?? 0);
    for (const [id, { same }] of waiting) if (same) most[same] = Math.max(most[same] ?? 0, far[id] ?? 0);
    const fire = (id) => {
      const { same, go } = waiting.get(id);
      waiting.delete(id);
      hush(() => go(same ? most[same] : far[id]));
    };
    for (const [id, { from }] of [...waiting]) {
      if (!waiting.has(id)) continue;
      if (said !== null && !said.includes(JSON.stringify(id))) continue;
      if (waiting.has(from)) fire(from);
      fire(id);
    }
  };
  const EACH = 8, turns = new WeakMap();
  const shifted = (id, from, { each, ...spec }) => {
    const r = [1, 2, 3].map((k) => parseInt(K.short(id + k).slice(0, 5), 36) % 1000 / 500 - 1), c = each.color ?? 0, top = textured(spec) ? 1 + c * 1.35 : 1;
    call("mat.tint", { name: id, from, times: [1, 0, -1].map((w) => Math.max(0, (1 + c * r[0] + c * 0.35 * w * r[1]) / top)), rough: (each.rough ?? 0) * r[2] });
    if (K.worn.has(from)) K.worn.set(id, K.worn.get(from));
  };
  const which = (p) => {
    while (p.parent && (p.parent.kind === "csg" || p.parent.husk)) p = p.parent;
    const had = turns.get(p);
    if (had?.parent === p.parent) return had.k;
    let s = "";
    for (let q = p; q; q = q.unit ? null : q.parent) s += q.name + "," + (q.parent ? q.parent.kids : K.all.filter((x) => !x.parent && x.name === q.name)).indexOf(q) + ";";
    const k = parseInt(K.short(s).slice(0, 5), 36) % EACH;
    turns.set(p, { parent: p.parent, k });
    return k;
  };
  const off = String((engine.call("__vars", null) ?? {}).off ?? "").split(",").filter(Boolean), offs = K.offs = new Set();
  const seen = (id, spec) => {
    if (!spec.on) return spec;
    const on = [].concat(spec.on).filter((l, i) => !l?.off && !off.some((o) => [id, id + "." + (i + 1)].includes(o) && offs.add(o)));
    return { ...spec, on };
  };
  const nameOf = (spec, over) => spec.name ?? [over, spec.kind, spec.image, typeof spec.color === "string" ? spec.color : "", ...(spec.kind ? [] : [].concat(spec.on ?? [])).map((l) => SHAPES.find((s) => l?.[s] !== undefined) ?? "")].filter(Boolean).join(" ");
  K.surface = (spec, over) => {
    const odd = Object.keys(spec).find((k) => !SPEC.includes(k) && !k.includes("."));
    if (odd) throw new Error("Unknown look option " + odd + ". Options: " + SPEC.filter((k) => !["one", "kind", ...Object.keys(ONLY)].includes(k)).join(", "));
    if (spec.kind === undefined) {
      const no = Object.keys(ONLY).find((k) => spec[k] !== undefined);
      if (no) throw new Error("look does not support " + no + ": " + ONLY[no]);
      [].concat(spec.on ?? []).forEach(open);
    }
    if (spec.color !== undefined && color(spec.color, "look") !== spec.color) spec = { ...spec, color: color(spec.color, "look") };
    if (spec.each !== undefined && !(plain(spec.each) && Object.entries(spec.each).every(([k, v]) => ["color", "rough"].includes(k) && v >= 0 && v < 1))) throw new Error("Use look each: { color: 0.1, rough: 0.1 } for per-part shade and roughness variation");
    const all = [].concat(spec.on ?? []);
    if (spec.game !== undefined && !(plain(spec.game) && Object.values(spec.game).every((v) => [v].flat().every(Number.isFinite)))) throw new Error("Use look game: { \"weave.size\": 0.0012 } with game shader parameter names and numeric values or arrays");
    if (spec.image !== undefined && (typeof spec.image !== "string" || textured(spec, over))) throw new Error("look image expects a path: look({ image: \"image.png\", rough: 0.6 }). One image covers the front face; cannot combine with " + OPEN.join(", "));
    const key = JSON.stringify([spec, over]);
    if (!made.has(key) && spec.one !== undefined) {
      const { one, ...base } = spec, from = K.surface(base, over).mat, id = K.unique(from + "~" + one);
      known.set(id, { ...known.get(from), self: [spec, over] });
      waiting.set(id, { from, go: () => shifted(id, from, base) });
      made.set(key, id);
    }
    if (!made.has(key)) {
      const id = K.unique(nameOf(spec, over) || "料");
      const now = seen(id, spec), on = [].concat(now.on ?? []);
      known.set(id, { made: [spec, over], spot: on.some((l) => l.grain !== undefined || l.crack !== undefined) && !on.some((l) => ["fiber", "weave", "grid"].some((s) => l[s] !== undefined)), pic: spec.image !== undefined, tex: textured(now, over), fit: true, run: over ? undefined : on.some((l) => l.fiber !== undefined) && !on.some((l) => l.weave !== undefined || l.grid !== undefined), foot: on.some((l) => l.foot !== undefined), grid: over ? undefined : on.map(layer).find((l) => l.shape === "grid" && tiled(l) && l.turn === undefined), own: spec.each && [spec, over] });
      waiting.set(id, { same: sharing(now, over), go: (reach) => paint(id, over, now, reach) });
      made.set(key, id);
    }
    const mat = made.get(key);
    for (const w of K.watching) w.mats.has(mat) || w.mats.set(mat, [spec, over]);
    return { mat, spec, with: (o) => K.surface({ ...spec, ...o, name: o?.name }, over) };
  };
  K.sawn = (mat) => {
    const [spec, over] = known.get(mat)?.made ?? [], woven = !over && [].concat(spec?.on ?? []).some((l) => l?.weave !== undefined || l?.fiber !== undefined);
    if (!woven) return mat;
    const { on, aniso, coat, coat_even, coat_rough, sheen, each, image, name, kind, ...more } = spec;
    return K.surface({ ...more, metal: 0, rough: 0.75, name: name && name + "断面" }).mat;
  };
  K.cutOf = (p, mat) => { const c = p.redo?.[1].cut; return c === undefined ? undefined : c ? c.mat : K.sawn(mat); };
  K.skin = (v) => plain(v) && Object.keys(v).length > 0 && Object.keys(v).every((k) => SPEC.includes(k) || k.includes("."));
  K.grained = (mat) => known.get(mat)?.tex === true;
  K.pictured = (mat) => known.get(mat)?.pic === true;
  K.speckled = (mat) => known.get(mat)?.spot === true;
  K.fitted = (mat) => known.get(mat)?.fit === true;
  K.runs = (mat) => known.get(mat)?.run;
  K.know = (name) => known.set(name, { tex: true });
  const named = (m) => {
    if (!known.has(m) && (engine.call("stage.list", {}).materials ?? []).includes(m)) K.know(m);
    return known.has(m);
  };
  const words = (m) => {
    throw new Error("Material cannot be a string (“" + m + "”). Use numeric settings: " + HOW.replace("#c9a56a", /#[0-9a-f]{6}/i.exec(m)?.[0] ?? "#c9a56a"));
  };
  K.paint = (m) => {
    if (m === undefined || m === null) return K.surface(PLAIN).mat;
    if (K.stockOf(m)) return K.clad(null, m).mat;
    if (typeof m === "function" && m.asMat) return m.asMat().mat;
    if (typeof m?.mat === "string") return m.mat;
    if (plain(m)) return K.surface(m).mat;
    if (typeof m !== "string") throw new Error("Specify material as an object: " + HOW);
    if (!named(m)) words(m);
    return m;
  };
  K.worned = (p, mat) => (K.stockOf(mat) ? K.clad(p, mat) : { mat: K.paint(mat) });
  K.layOf = (p) => K.wornBy(p)?.lay;
  K.wear = (p, mat) => {
    p.opts.mat = mat != null ? K.worned(p, mat) : mat;
  };
  const cutBy = (q) => (q.parent?.kind === "csg" && q.parent.kids[0] !== q ? q.parent : null), first = (p) => (p.kids.length ? first(p.kids[0]) : p);
  K.wornBy = (p, top) => {
    const up = [];
    for (let q = p; q && q !== top?.parent; q = q.parent) up.push(q);
    for (const q of up) {
      const n = cutBy(q), s = n && K.stepOf(n, q);
      if (s?.skin && s.op !== "union") return s.skin;
    }
    for (const q of up) {
      if (q === p ? q.opts.mat != null : q.opts.mat !== undefined) return q.opts.mat;
      const n = cutBy(q);
      if (n && n.opts.mat === undefined && (n.spec.chain || K.stepOf(n, q).op !== "union")) return K.wornBy(first(n.kids[0]), top);
    }
  };
  K.matOf = (p) => {
    const mat = K.paint(K.wornBy(p)), own = known.get(mat)?.own;
    return own ? K.surface({ ...own[0], one: which(p) }, own[1]).mat : mat;
  };
  const flown = (p) => K.warped(p) || p.kind === "csg" && p.kids.some(flown);
  const sheer = (p) => !flown(p) && (p.kind === "csg" ? K.ends(p).every((q) => ["box", "extrude"].includes(q.kind)) : ["box", "extrude"].includes(p.kind)) && p.world().m.some((a) => Math.abs(a[1]) > 0.9995);
  K.courses = (l) => {
    if (![...known.values()].some((k) => k.grid)) return;
    const ids = [...new Set(l.filter(sheer).flatMap((p) => p.ids ?? []))];
    const mats = [...known].filter(([, k]) => k.grid).map(([mat, { grid: { size: [w, h = w], shift, gap } }]) => ({ mat, w, h, shift, gap: gap ?? API.clamp(Math.min(w, h) * 0.02, 0.6, 12) }));
    if (mats.length && ids.length) engine.call("uv.course", { ids, mats });
  };
  K.selfOf = (mat) => known.get(mat)?.self ?? known.get(mat)?.made;
  K.specOf = (mat) => (known.get(mat)?.made ?? known.get(mat)?.self)?.[0];
  K.footAt = (mat) => known.get(mat)?.foot;
  K.footed = (p) => K.matsOf(p).some((m) => known.get(m)?.foot);
  K.spotted = (p, id) => {
    if (!K.footed(p)) return;
    let q = p;
    const own = K.wornBy(p);
    while (own && q.parent && q !== K.home?.top && q.opts.mat !== own) q = q.parent;
    const f = q.world(), low = f.t[1] - f.s * K.guessed(() => q.sup(K.Fr.dirBack(f, [0, -1, 0]))), c = K.Fr.point(f, q.mid);
    engine.call("stage.spot", { id, from: [c[0], low, c[2]] });
  };
  API.look = (m) => {
    if (typeof m === "string") words(m);
    if (typeof m === "function" && m.asMat) return m();
    if (K.stockOf(m)) throw new Error("Do not wrap stock in look. Use part.look(" + (m.stock ?? m).kind + "({ … }).cut()) or specify it in mat");
    if (typeof m?.mat === "string") return m;
    return K.surface({ ...m });
  };
})();

"use strict";
(() => {
  const done = new Set();
  K.loaded = new Map();
  K.assets = new Map();
  K.assetOf = (id, raw) => K.assets.get(id)?.(raw)?.mat;
  K.asset = (a) => {
    const at = (f) => a.dir + "/" + f, has = (f) => a.files.includes(f);
    const load = (f, srgb) => {
      if (!has(f)) return undefined;
      const id = a.id + "." + f.replace(/\..*/, "");
      API.forge.call("tex.load", { id, path: at(f), srgb, max: engine.call("__draft", null) ? 512 : 2048 });
      return id;
    };
    if (a.kind === "texture") {
      const make = (all = {}) => {
        const { tile, color, bump, ...more } = all, base = own({ tile, color, bump });
        return { ...(Object.keys(more).length ? K.surface(more, base.mat) : base), with: (o) => make({ ...all, ...o }) };
      };
      K.assets.set(a.id, (raw) => own(raw));
      const own = (raw = {}) => {
        const o = Object.fromEntries(Object.entries(raw).filter(([, v]) => v !== undefined));
        const tile = o.tile ?? a.size[0] ?? 1, name = a.id + (Object.keys(o).length ? "*" + JSON.stringify(o) : "");
        if (!done.has(name)) {
          const quiet = K.quiet;
          K.quiet = true;
          const arm = load("arm.jpg", false);
          API.forge.call("mat.set", { name, color: o.color ?? "#ffffff", tex: load("color.jpg", true), tile, ...(has("normal.jpg") ? { normal: load("normal.jpg", false) } : {}), ...(arm ? { mr: arm, ao: arm } : {}), set: { "surf.normal": o.bump ?? 1 } });
          K.quiet = quiet;
          K.know(name);
          done.add(name);
        }
        for (const w of K.watching) w.mats.has(name) || w.mats.set(name, [o, undefined, a.id]);
        return { mat: name };
      };
      make.asMat = make;
      return make;
    }
    if (a.kind === "hdri") {
      return (o = {}) => {
        API.forge.call("film.sky", { pitch: 60, intensity: 0, sky: [0.72, 0.76, 0.82], horizon: [0.62, 0.65, 0.69], ground: [0.24, 0.23, 0.22], back: [[0.55, 0.6, 0.66], [0.78, 0.8, 0.83]] });
        API.forge.call("light.envmap", { path: at(a.main), rotate: o.turn ?? 0, gain: o.gain ?? 1, background: o.show === false ? false : o.blur ?? 0 });
        K.photo = { path: at(a.main), turn: o.turn ?? 0, gain: o.gain ?? 1, blur: o.blur ?? 0, show: o.show !== false };
      };
    }
    return (o = {}) => {
      if (!K.loaded.has(a.id)) {
        const id = K.unique("_" + a.id), quiet = K.quiet;
        K.quiet = true;
        API.forge.call("file.load", { path: at(a.main), id });
        K.quiet = quiet;
        K.loaded.set(a.id, { id });
      }
      const p = K.make(o.name ?? a.id, "mesh", K.loaded.get(a.id), {});
      p.own = true;
      p.scan = true;
      return p;
    };
  };
})();

"use strict";
(() => {
  const { V, Fr, X, Y, Z, Piece, Spot, Point } = K;
  const ONE = Object.freeze({ m: [X, Y, Z], t: [0, 0, 0] });
  const point = (a, p) => V.add(a.t, Fr.app(a.m, p));
  const then = (a, b) => ({ m: b.m.map((c) => Fr.app(a.m, c)), t: point(a, b.t) });
  const EASE = {
    linear: (p) => p,
    in: (p) => p * p,
    out: (p) => 1 - (1 - p) * (1 - p),
    inout: (p) => p * p * (3 - 2 * p),
    back: (p) => 1 + 2.7 * (p - 1) ** 3 + 1.7 * (p - 1) ** 2,
    step: (p) => (p < 1 ? 0 : 1),
  };
  K.ease = (name, who) => {
    if (name === undefined) return EASE.inout;
    if (!EASE[name]) throw new Error(who + " ease must be " + Object.keys(EASE).join(", ") + ", got " + name);
    return EASE[name];
  };
  const KEYS = ["at", "for", "to", "hop", "hops", "spin", "lean", "grow", "roll", "pop", "hide", "every", "about", "ease"];
  const acts = new Map();
  const plain = (x) => x && K.record(x);

  API.go = (who, o = {}) => {
    const list = K.flat(typeof who === "string" ? API.solid(who) : who);
    if (!list.length || list.some((p) => !(p instanceof Piece))) throw new Error("go expects a part, parts or object name first: go(hat, { at: 1, for: 0.5, to: { up: 0.3 } })");
    list.forEach((p) => K.touch(p.parent));
    if (K.swims(o)) {
      K.launch(list, o);
      return who;
    }
    if (K.physical(o)) {
      K.drop(list, o);
      return who;
    }
    const odd = Object.keys(o).find((k) => !KEYS.includes(k));
    if (odd) throw new Error("Unknown go option " + odd + ". Options: " + KEYS.join(", "));
    for (const p of list) {
      for (let q = p.parent; q; q = q.parent) if (q.kind === "csg") throw new Error(K.say(p) + " is already merged into or subtracted from " + K.say(q) + " and cannot move separately. Move " + K.say(q) + " instead");
      const at = o.at ?? 0, len = o.for ?? (o.pop || o.hide ? 0.45 : o.every ? Infinity : 1);
      if (!Number.isFinite(at) || !(len > 0)) throw new Error("go at and for must be seconds (for must be positive)");
      if (o.to || o.pop) p.afloat = true;
      const l = acts.get(p) ?? [];
      l.push({ ...o, at, len, ease: K.ease(o.ease ?? (o.pop ? "back" : undefined), "go") });
      l.sort((a, b) => a.at - b.at);
      acts.set(p, l);
    }
    return who;
  };

  const box = (p) => {
    const f = p.world();
    const sup = (d) => V.dot(f.t, d) + f.s * p.sup(Fr.dirBack(f, d));
    return { hi: [X, Y, Z].map(sup), lo: [X, Y, Z].map((d) => -sup(V.mul(d, -1))) };
  };
  const spots = new Map();
  const rest = (p) => {
    if (!spots.has(p)) {
      const { lo, hi } = box(p), mid = V.mul(V.add(lo, hi), 0.5);
      spots.set(p, { center: mid, foot: [mid[0], lo[1], mid[2]], top: [mid[0], hi[1], mid[2]], r: (hi[1] - lo[1]) / 2 });
    }
    return spots.get(p);
  };
  const pivotOf = (p, a) => {
    const r = rest(p);
    if (a.about !== undefined) return typeof a.about === "string" && r[a.about] ? r[a.about] : K.spot(a.about, "mid0").find(null).p;
    return a.roll || a.spin !== undefined && a.lean === undefined ? r.center : p.hung ? r.top : r.foot;
  };
  const offsetOf = (p, a) => {
    if (a.to === undefined) return [0, 0, 0];
    if (plain(a.to)) return K.offset(a.to, () => 0, K.say(p) + " to");
    return V.sub(K.spot(a.to, "above").find(null).p, rest(p).foot);
  };

  const own = (p, t) => {
    let now = ONE;
    for (const a of acts.get(p) ?? []) {
      const early = t < a.at;
      if (early && !a.pop) continue;
      const u = early ? 0 : Math.min(1, (t - a.at) / a.len);
      let k = a.ease(u), turn = k;
      if (a.every) {
        const s = t - a.at, fade = Math.min(1, s / Math.min(a.every, 1)) * (Number.isFinite(a.len) ? API.clamp((a.at + a.len - t) / Math.min(a.every, 1), 0, 1) : 1);
        k = API.sind(360 * s / a.every) * fade;
        turn = s / a.every;
      }
      const c = point(now, a.pivot ??= pivotOf(p, a));
      let m = [X, Y, Z], off = V.mul(a.off ??= offsetOf(p, a), k);
      const rot = (axis, deg) => { m = m.map((v) => V.turn(v, axis, deg)); };
      if (a.spin) rot(Y, a.spin * turn);
      if (a.lean) for (const [, d, v] of K.wordsOf(a.lean, K.say(p) + " lean")) rot(V.norm(V.cross(Y, d)), Number(v) * k);
      if (a.roll) {
        const flat = [off[0], 0, off[2]], l = V.len(flat);
        if (l > 1e-9) rot(V.cross(Y, V.norm(flat)), l / Math.max(1e-6, rest(p).r) * 180 / Math.PI);
      }
      if (a.hop) {
        const h = u >= 1 ? 0 : (u * (a.hops ?? 1)) % 1;
        off = V.add(off, [0, a.hop * 4 * h * (1 - h), 0]);
      }
      const size = (a.pop ? Math.max(0.0005, early ? 0 : k) : 1) * (a.hide ? Math.max(0.0005, 1 - k) : 1) * (a.grow !== undefined ? 1 + (a.grow - 1) * k : 1);
      if (size !== 1) m = m.map((v) => V.mul(v, size));
      now = then({ m, t: V.add(V.sub(c, Fr.app(m, c)), off) }, now);
    }
    return now;
  };
  const carrier = (p) => (p.base && p.base.parent === p.parent ? p.base : p.parent ?? p.base);
  K.carrier = carrier;
  K.moves = (p) => {
    for (let q = p, i = 0; q && i < 64; q = carrier(q), i++) if (acts.has(q) || q.sim || q.freed || K.swimming(q)) return true;
    return false;
  };
  K.stirs = (p, top) => {
    for (let q = p, i = 0; q && q !== top && i < 64; q = carrier(q), i++) if (acts.has(q) || q.sim || q.freed || K.swimming(q)) return true;
    return false;
  };
  K.delta = (p, t) => {
    const up = carrier(p), mine = K.swimming(p) ? K.swimAt(p, t) : acts.has(p) ? own(p, t) : ONE;
    const base = up && K.moves(up) ? K.delta(up, t) : ONE;
    return base === ONE ? mine : mine === ONE ? base : then(base, mine);
  };
  K.moved = (p, t, q) => point(K.delta(p, t), q);
  K.box = box;
  K.acting = () => acts.size > 0;

  const swum = (p) => {
    for (let q = p; q; q = q.parent) if (K.swimming(q)) return true;
    return false;
  };
  const leaves = (p) => (K.leaf(p) ? [p] : p.kids.flatMap(leaves));
  K.tracks = (from, to, fps) => {
    const n = Math.max(1, Math.round((to - from) * fps)), out = [];
    for (const p of K.all) {
      if (!K.leaf(p) || !p.ids || !K.moves(p) || swum(p)) continue;
      const keys = Array.from({ length: n + 1 }, (_, i) => { const d = K.delta(p, from + i / fps); return [...d.m[0], ...d.m[1], ...d.m[2], ...d.t].map((x) => Math.round(x * 1e6) / 1e6); });
      const same = keys.every((k) => k.every((x, i) => x === keys[0][i]));
      if (same && keys[0].every((x, i) => x === [1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0][i])) continue;
      if (p.shared) throw new Error(K.say(p) + " has been batched with identical parts and cannot move separately. Use go before rendering");
      out.push({ ids: p.ids, from, fps, m: same ? [keys[0]] : keys });
    }
    return out;
  };
  K.leavesOf = leaves;
  K.isPlain = plain;
})();

"use strict";
(() => {
  const { V, X, Y, Z, Piece } = K;
  const list = [];
  const KEYS = ["at", "fall", "break", "cloth", "jelly", "push", "turn", "spin", "bounce", "heavy", "grip", "tough", "pin", "stiff", "inner", "seed"];
  const round = (v) => v.map((x) => Math.round(x * 1e6) / 1e6);
  K.physical = (o) => o.fall || o.break || o.cloth || o.jelly;
  K.drop = (l, o) => {
    const odd = Object.keys(o).find((k) => !KEYS.includes(k));
    if (odd) throw new Error("Unknown go physics option for fall, break, cloth or jelly: " + odd + ". Options: " + KEYS.join(", "));
    for (const p of l) {
      p.sim = true;
      p.afloat = true;
      list.push({ p, o });
    }
  };
  const speed = (o, who) => (o === undefined ? undefined : round(K.offset(o, () => 0, who)));
  const whirl = (o, who) => {
    let v = o.spin ? [0, o.spin, 0] : [0, 0, 0];
    for (const [, d, x] of K.wordsOf(o.turn, who + " turn")) v = V.add(v, V.mul(V.norm(V.cross(Y, d)), Number(x)));
    return round(V.mul(v, Math.PI / 180));
  };
  const under = (p) => K.all.filter((q) => {
    if (!K.leaf(q) || q.hidden) return false;
    for (let r = q, i = 0; r && i < 64; r = K.carrier(r), i++) {
      if (r === p) return true;
      if (r.sim) return false;
    }
    return false;
  }).flatMap((q) => q.ids ?? []);
  const HOLD = { top: Y, bottom: [0, -1, 0], left: X, right: [-1, 0, 0], front: Z, back: [0, 0, -1] };
  const holds = (pin, p) => (pin === undefined ? [] : [].concat(pin).map((x) => {
    if (x === "corners") return { corners: true };
    if (typeof x === "string") {
      if (!HOLD[x]) throw new Error(K.say(p) + " pin must be " + Object.keys(HOLD).join(", ") + ", corners or a part location");
      return { dir: HOLD[x] };
    }
    return { at: round(K.spot(x, "mid0").find(null).p) };
  }));
  const run = (secs, bake) => {
    const bodies = [], cloths = [];
    for (const { p, o } of list) {
      const ids = [...new Set(under(p))], who = K.say(p);
      if (!ids.length) throw new Error(who + " was not built and cannot fall");
      if (o.cloth || o.jelly) for (const id of ids) cloths.push({ id, jelly: !!o.jelly, hold: holds(o.pin, p), stiff: o.stiff, heavy: o.heavy, grip: o.grip });
      else bodies.push({ ids, at: bake ? 0 : o.at, push: speed(o.push, who + " push"), turn: whirl(o, who), bounce: o.bounce, heavy: o.heavy, grip: o.grip, pieces: o.break === true ? 24 : o.break, tough: o.tough, seed: o.seed, inner: o.inner === undefined ? undefined : K.paint(o.inner) });
    }
    const clean = (x) => JSON.parse(JSON.stringify(x));
    const r = API.forge.call("sim.run", clean({ secs, bake, bodies, cloths, tracks: K.tracks(0, secs, 30), wind: K.air?.wind, gust: K.air?.gust }));
    list.splice(0);
    K.wantsBreak = bodies.some((b) => b.pieces);
    if (r.lost.length) throw new Error("Physics simulation diverged: " + r.lost.slice(0, 5).join(", ") + " fell far away. Check for initial intersections or missing support below");
    return r;
  };
  K.waiting = () => list.length > 0;
  K.simulate = (secs) => (list.length ? run(secs, false) : null);
  API.wind = (o, gust = 0.5) => { K.air = { wind: speed(o, "wind"), gust }; };
  const airs = [];
  const FIRE = ["size", "at", "for", "smoke", "heat", "glow", "color", "seed", "k"], SMOKE = ["size", "at", "for", "thick", "color", "seed", "k"];
  const blaze = (fire) => (where, o = {}) => {
    const l = fire ? FIRE : SMOKE, who = fire ? "fire" : "smoke", odd = Object.keys(o).find((k) => !l.includes(k));
    if (odd) throw new Error(who + " does not recognize " + odd + ". Options: " + l.join(", "));
    airs.push({ fire, where: K.spot(where, "above"), o });
  };
  API.fire = blaze(true);
  API.smoke = blaze(false);
  K.burn = (total) => airs.splice(0).map(({ fire, where, o }) => {
    const at = where.find(null).p, who = where.piece, n = who && K.moves(who) ? Math.ceil(total * 30) + 1 : 1;
    const path = Array.from({ length: n }, (_, i) => round(who ? K.moved(who, i / 30, at) : at));
    const { size, at: from, for: len, ...rest } = o;
    const r = API.forge.call("sim.smoke", JSON.parse(JSON.stringify({ fire, path, secs: total, size: size ?? (fire ? 0.4 : 0.5), from, to: len === undefined ? undefined : (from ?? 0) + len, wind: K.air?.wind, fine: engine.call("__draft", null) ? 0.62 : 1, ...rest })));
    return r.hash;
  }).join("");
  API.settle = (secs = 4) => {
    if (!list.length) throw new Error("settle requires a prior go(part, { fall: true }) to let falling parts come to rest");
    K.quiet = true;
    K.flush();
    const r = run(secs, true);
    K.quiet = false;
    if (!r.calm) API.forge.echo("settle: after " + secs + " seconds some objects are still moving. Allow more time");
    return r;
  };
  API.cloth = (name, size, o = {}) => {
    const [w, d] = Array.isArray(size) ? size : [size, size], cell = o.cell ?? Math.max(Math.max(w, d) / 48, 0.008);
    const id = K.fresh("_" + name);
    const sheet = { w, d, cuts: [Math.max(2, Math.round(w / cell)), Math.max(2, Math.round(d / cell))] };
    const p = K.make(name, "mesh", { id }, o);
    return Object.assign(p, { own: true, redo: ["mesh.plane", sheet] });
  };
})();

"use strict";
(() => {
  const { V, X, Y, Z, Piece } = K;
  const waters = [], swims = new Map();
  const FPS = 60, G = 9.81;
  const round = (v) => v.map((x) => Math.round(x * 1e5) / 1e5);
  const known = (o, l, who) => {
    const odd = Object.keys(o).find((k) => !l.includes(k));
    if (odd) throw new Error(who + " does not recognize " + odd + ". Options: " + l.join(", "));
  };

  const WET = ["depth", "flow", "rough", "foam", "spray", "color", "clear", "chop", "ripple", "cell", "seed", "warm", "port", "mat", "white", "strand", "thread", "veil", "crumb", "gloom", "wake", "brim", "edge", "lift", "skip", "absorb", "scatter", "swell", "rim"];
  const open = () => engine.call("__trial", null);
  API.water = (name, size, o = {}) => {
    if (!open()) throw new Error("Flowing water is not available yet. For still water use slab(…).look({ color: \"#ffffff\", rough: 0.03, clear: 1, ior: 1.33 })");
    if (typeof name !== "string") return API.water("water", name, size);
    known(o, WET, "water");
    const [w, d] = Array.isArray(size) ? size : [size, size], id = K.fresh("_" + name);
    const p = K.make(name, "mesh", { id }, { mat: undefined });
    Object.assign(p, { own: true, redo: ["mesh.plane", { w, d, cuts: [8, 8] }], scan: true, afloat: true, pool: { ...o, size: [w, d] } });
    const mat = K.unique("水");
    p.opts.mat = { mat };
    p.pool.mat = mat;
    const quiet = K.quiet;
    K.quiet = true;
    for (const [n, ior, thru] of [[mat, 1.33, 1], [mat + "珠", 1.2, 0.78]]) API.forge.call("mat.set", { name: n, color: "#ffffff", set: { "surf.rough": 0.03, "surf.transmit": thru, "surf.ior": ior } });
    K.quiet = quiet;
    waters.push(p);
    return p;
  };

  const SWIM = ["swim", "at", "for", "wave", "beat", "coil", "leap", "bob", "roll", "drift"];
  const LEAP = ["at", "up", "far", "spin", "deep", "air", "stiff", "stand"];
  K.swims = (o) => o.swim !== undefined && open();
  K.launch = (list, o) => {
    known(o, SWIM, "go swim");
    for (const l of [].concat(o.leap ?? [])) known(l, LEAP, "swim leap");
    for (const p of list) {
      p.afloat = true;
      swims.set(p, { o, track: null });
    }
  };
  const ease = (u) => u * u * (3 - 2 * u);
  const herm = (a, va, b, vb, len, t) => {
    const u = t / len, u2 = u * u, u3 = u2 * u;
    return (2 * u3 - 3 * u2 + 1) * a + (u3 - 2 * u2 + u) * len * va + (3 * u2 - 2 * u3) * b + (u3 - u2) * len * vb;
  };
  const jump = (l) => {
    const up = l.up ?? 0.4, g = l.air ? 8 * up / l.air ** 2 : G, v = Math.sqrt(2 * g * up), air = 2 * v / g, deep = l.deep ?? Math.min(0.35, up * 0.6), run = Math.max(0.12, 2 * deep / v), dip = 0.55;
    const keys = [[l.at - run - dip, 0, 0], [l.at - run, -deep, 0], [l.at, 0, v], [l.at + air, 0, -v], [l.at + air + run, -deep, 0], [l.at + air + run + 0.9, 0, 0]];
    return {
      air, from: l.at, to: l.at + air, stiff: l.stiff ?? 0.85,
      y(t) {
        if (t <= keys[0][0] || t >= keys[5][0]) return 0;
        if (t >= l.at && t <= l.at + air) return v * (t - l.at) - g / 2 * (t - l.at) ** 2;
        const i = keys.findIndex((k) => k[0] > t);
        const [a, b] = [keys[i - 1], keys[i]];
        return herm(a[1], a[2], b[1], b[2], b[0] - a[0], t - a[0]);
      },
      go: (t) => (l.far ?? 0) / air * ease(API.clamp((t - l.at + 0.35) / 0.35, 0, 1)) * (1 - ease(API.clamp((t - l.at - air) / 0.45, 0, 1))),
      aim: (t, run) => {
        const w = (l.stiff ?? 0.85) * ease(API.clamp((t - l.at + 0.22) / 0.25, 0, 1)) * (1 - ease(API.clamp((t - l.at - air + 0.05) / 0.3, 0, 1)));
        const rise = API.atan2d(v, Math.max(0.01, run + (l.far ?? 0) / air));
        return [w, API.lerp(rise * (1 - 2 * API.clamp((t - l.at) / air, 0, 1)), Math.max(rise, 84), l.stand ?? 0)];
      },
      roll: (t) => (l.spin ?? 0) * ease(API.clamp((t - l.at + 0.1) / (air + 0.2), 0, 1)),
    };
  };
  const trackOf = (p, total) => {
    const s = swims.get(p);
    if (s.track && s.track.total >= total) return s.track;
    const { o } = s, who = K.say(p), { lo, hi } = K.box(p), mid = V.mul(V.add(lo, hi), 0.5), size = V.sub(hi, lo);
    const spots = Array.isArray(o.swim) ? o.swim.map((x) => K.spot(x, "mid0").find(null).p) : null;
    const way = spots ? null : typeof o.swim === "object" ? K.offset(o.swim, () => 0, who + " swim") : null;
    const line = spots ? K.curve([mid, ...spots]) : null;
    const cut = line ? line.slice(1).map((q, i) => V.len(V.sub(q, line[i]))) : null, all = cut?.reduce((a, b) => a + b, 0);
    const long = size.indexOf(Math.max(...size)), axis = [X, Y, Z][long];
    const head = way && V.len([way[0], 0, way[2]]) > 1e-6 ? V.norm([way[0], 0, way[2]]) : line ? V.norm([line[1][0] - line[0][0], 0, line[1][2] - line[0][2]], axis) : axis;
    const at = o.at ?? 0, len = o.for ?? total - at, leaps = [].concat(o.leap ?? []).map(jump), bob = o.bob ?? 0.012, seed = p.name.length * 7 + K.all.indexOf(p) * 13;
    const n = Math.ceil((total + 1.5) * FPS), lead = Math.ceil(1.2 * FPS);
    const along = (s) => {
      let i = 0;
      while (i < cut.length - 1 && s > cut[i]) s -= cut[i++];
      return V.mix(line[i], line[i + 1], Math.min(1, s / (cut[i] || 1)));
    };
    const speed = (t) => (t < at - 1.2 ? 0 : 1) * (way ? V.len(way) / len : line ? all / len : 0);
    const pos = [], roll = [], aim = [];
    let s0 = 0;
    for (let i = -lead; i < 0; i++) s0 -= speed(i / FPS) / FPS;
    let dist = s0;
    for (let i = -lead; i <= n; i++) {
      const t = i / FPS;
      const flat = line ? along(API.clamp(dist, 0, all)) : V.add(mid, V.mul(head, dist));
      const sway = (k, w) => API.sind(360 * (t * w + API.rand(seed + k)));
      const side = V.cross(Y, head);
      const y = leaps.reduce((a, l) => a + l.y(t), 0), quiet = leaps.some((l) => t > l.from - 0.7 && t < l.to + 0.7) ? 0 : 1;
      pos.push(round(V.add(V.add(flat, V.mul(side, (o.drift ?? 0.02) * sway(1, 0.23))), [0, y + (way ? way[1] * API.clamp((t - at) / len, 0, 1) : 0) + quiet * bob * (sway(2, 0.9) + 0.5 * sway(3, 1.7)), 0])));
      roll.push(Math.round((leaps.reduce((a, l) => a + l.roll(t), 0) + (o.roll ?? 4) * sway(4, 0.55)) * 100) / 100);
      const hold = leaps.map((l) => l.aim(t, speed(t))).reduce((a, b) => (b[0] > a[0] ? b : a), [0, 0]);
      const tall = (q) => leaps.reduce((a, l) => a + l.y(q), 0), rise = API.atan2d(tall(t + 0.14) - tall(t - 0.14), 0.28 * Math.max(0.2, speed(t) + leaps.reduce((a, l) => a + l.go(t), 0))), k = API.clamp(hold[0] / 0.85, 0, 1);
      hold[1] = API.lerp(rise, hold[1], k);
      hold[0] = Math.max(Math.min(0.68, ...leaps.map((l) => l.stiff)), hold[0]);
      aim.push(Math.round(hold[0] * 1e4) / 1e4, Math.round(hold[1] * 100) / 100);
      dist += (speed(t) + leaps.reduce((a, l) => a + l.go(t), 0)) / FPS;
    }
    s.track = { total, pos, roll, aim, lead, head, mid, size };
    return s.track;
  };
  K.swimAt = (p, t) => {
    const k = trackOf(p, Math.max(t, swims.get(p).track?.total ?? 0)), q = API.clamp(t * FPS + k.lead, 0, k.pos.length - 1), i = Math.min(Math.floor(q), k.pos.length - 2);
    return { m: [X, Y, Z], t: V.sub(V.mix(k.pos[i], k.pos[i + 1], q - i), k.mid) };
  };
  K.swimming = (p) => swims.has(p);
  K.flow = (total, draft) => {
    let marks = "";
    const bodies = [];
    for (const [p, { o }] of swims) {
      const k = trackOf(p, total), ids = K.leavesOf(p).flatMap((q) => q.ids ?? []), long = Math.max(...k.size), thin = Math.min(...k.size);
      API.forge.call("sim.swim", { ids, fps: FPS, path: k.pos.slice(k.lead), roll: k.roll.slice(k.lead), aim: k.aim.slice(k.lead * 2), head: k.head, wave: o.wave ?? Math.min(long * 0.05, thin * 0.6), beat: o.beat ?? 1.7, coil: o.coil ?? long * 1.15 });
      bodies.push(...ids);
      marks += JSON.stringify([ids, k.pos, k.roll, k.aim, o]);
    }
    const drop = [];
    for (const p of waters.splice(0)) {
      const { size, flow, mat, skip = [], ...rest } = p.pool, f = p.world(), run = flow === undefined ? [0, 0, 0] : K.offset(flow, () => 0, K.say(p) + " flow");
      const tracks = K.tracks(0, total, 30), moving = tracks.flatMap((x) => x.ids).filter((id) => !skip.includes(id));
      const r = API.forge.call("sim.water", { id: p.ids[0], at: f.t, size, flow: [run[0], run[2]], mat, secs: total, bodies: [...bodies, ...moving], tracks, fine: !draft, ...rest });
      marks += r.hash;
      drop.push(r.spray);
    }
    return { mark: marks ? K.short(marks) : "", drop };
  };
  K.short = (s) => {
    let a = 0x811c9dc5, b = 0x9e3779b9;
    for (let i = 0; i < s.length; i++) {
      a = Math.imul(a ^ s.charCodeAt(i), 0x01000193) >>> 0;
      b = Math.imul(b + s.charCodeAt(i), 0x5bd1e995) >>> 0;
    }
    return a.toString(36) + b.toString(36);
  };
})();

"use strict";
(() => {
  const { V, Fr, X, Y, Z, Piece, Spot, Point } = K;
  const neg = (v) => V.mul(v, -1);
  const shots = [], cfg = {};
  const FILL = { wide: 0.3, 远景: 0.3, full: 0.72, 全景: 0.72, medium: 1.3, 中景: 1.3, close: 2.1, 近景: 2.1, detail: 3.6, 特写: 3.6 };
  const VIEW = ["look", "from", "eye", "frame", "lens", "side", "roll", "focus", "f"];
  const KEYS = [...VIEW, "to", "follow", "ease", "shake", "fade", "sky"];
  const known = (o, l, who) => {
    const odd = Object.keys(o).find((k) => !l.includes(k));
    if (odd) throw new Error(who + " does not recognize " + odd + ". Options: " + l.join(", "));
  };
  API.film = (o) => {
    known(o, ["size", "fps", "spp", "sound", "hdr", "shutter"], "film");
    Object.assign(cfg, o);
  };
  API.shot = (secs, o = {}) => {
    if (!(secs > 0)) throw new Error("shot expects a duration in seconds first: shot(4, { look: tree, from: { left: 30, up: 10 }, frame: \"full\" })");
    known(o, KEYS, "shot");
    if (!shots.length) engine.call("__ffmpeg", null);
    const to = [].concat(o.to ?? []);
    to.forEach((x) => known(x, VIEW, "shot to"));
    if (typeof o.sky === "function") o.sky();
    else if (o.sky) {
      if (typeof o.sky !== "object") throw new Error("shot sky expects numeric settings { pitch: 11, color: [1, 0.62, 0.32], intensity: 3 } (see help film.sky) or an environment map: import dusk from \"asset:name\"");
      API.forge.call("film.sky", o.sky);
    } else if (!K.lit) API.forge.call("film.sky", {});
    const look = engine.call("film.mark", K.photo?.show ? { photo: K.photo } : {}), last = shots.at(-1), fade = shots.length ? o.fade ?? 0 : 0;
    if (fade && !(fade > 0 && fade < Math.min(secs, last.secs))) throw new Error("fade is the crossfade duration in seconds and must be shorter than both shots");
    const start = last ? last.end - fade : 0;
    const s = { secs, start, end: start + secs, fade, o, to, light: look, at: (k) => start + secs * k };
    shots.push(s);
    return s;
  };

  const roots = K.roots;
  const subject = (x) => {
    if (x === undefined) return { all: roots(), spot: null };
    if (x instanceof Spot) return { all: [x.piece], spot: x };
    if (x instanceof Point || Array.isArray(x) && x.every((v) => typeof v === "number")) return { all: [], spot: K.spot(x) };
    const all = K.flat((Array.isArray(x) ? x : [x]).map((p) => (typeof p === "string" ? API.solid(p) : p)));
    if (!all.length || all.some((p) => !(p instanceof Piece))) throw new Error("look expects a part, several parts, a part location (head.front) or a point [x, y, z]");
    return { all, spot: null };
  };
  const reach = (all, d) => all.reduce((m, p) => { const f = p.world(); return Math.max(m, V.dot(f.t, d) + f.s * p.sup(Fr.dirBack(f, d))); }, -Infinity);
  K.angles = (from) => (Array.isArray(from) ? from : angles(from, "from"));
  const angles = (from, who) => {
    const NAMED = { front: [0, 0], left: [90, 0], right: [-90, 0], back: [180, 0], top: [0, 89] };
    if (from === undefined) return [25, 12];
    if (typeof from === "string") {
      if (!NAMED[from]) throw new Error(who + " from must be front, left, right, back, top or angles in degrees like { left: 30, up: 10 }");
      return NAMED[from];
    }
    let [az, el] = [0, 0];
    for (const [k, , v] of K.wordsOf(from, who + " from")) {
      if (k === "left" || k === "ownRight") az += v;
      else if (k === "right" || k === "ownLeft") az -= v;
      else if (k === "up" || k === "top") el += v;
      else if (k === "down" || k === "bottom") el -= v;
      else throw new Error(who + " from is relative to the front: { left: 30, up: 10 }. For a rear view use { left: 160 }");
    }
    return [az, API.clamp(el, -89, 89)];
  };

  const stateOf = (v, s, aspect, who) => {
    const sub = subject(v.look), [az, el] = angles(v.from, who);
    const lead = sub.all[0], face = lead ? lead.world().m[2] : Z, turn = sub.all.length === 1 && V.len([face[0], 0, face[2]]) > 0.5 ? API.atan2d(face[0], face[2]) : 0;
    const a = az + turn, d = [API.sind(a) * API.cosd(el), API.sind(el), API.cosd(a) * API.cosd(el)];
    const right = V.norm(V.cross(Y, neg(d)), X), up = V.cross(neg(d), right);
    const lens = v.lens ?? 40, tan = 12 / lens;
    let mid, half = [0.5, 0.5], deep = 0;
    if (sub.all.length) {
      const span = (q) => (reach(sub.all, q) + reach(sub.all, neg(q))) / 2, c = (q) => (reach(sub.all, q) - reach(sub.all, neg(q))) / 2;
      mid = [c(X), c(Y), c(Z)];
      half = [span(right), span(up)];
      deep = span(d);
      const off = [right, up, d].map((q) => c(q));
      mid = V.add(V.add(V.mul(right, off[0]), V.mul(up, off[1])), V.mul(d, off[2]));
    }
    if (sub.spot) {
      const p = sub.spot.find(null).p;
      deep = sub.all.length ? Math.max(0, reach(sub.all, d) - V.dot(p, d)) : 0;
      mid = p;
    }
    if (v.eye) {
      const to = V.sub(v.eye, mid), far = V.len(to), flat = Math.hypot(to[0], to[2]);
      if (far < 1e-4) throw new Error(who + " eye coincides with the look target");
      const hole = v.f ? lens / 1000 / (2 * v.f) : Math.min(lens / 16000, far * 0.003);
      return { sub, sharp: null, who: lead, v: [...mid, flat > 1e-6 ? API.atan2d(to[0], to[2]) : a, API.atan2d(to[1], flat), Math.log(far), Math.log(tan), 0, 0, v.roll ?? 0, Math.log(hole)], deep };
    }
    const fr = v.frame ?? "full";
    const fill = typeof fr === "number" ? fr : FILL[fr];
    if (!(fill > 0)) throw new Error(who + " frame must be " + ["wide", "full", "medium", "close", "detail"].join(", ") + " or the fraction of frame height occupied by the subject (0.5 = half)");
    const span = Math.max(half[1], half[0] / aspect) / fill, dist = deep + span / tan;
    const side = v.side === undefined ? [0, 0] : typeof v.side === "string" ? { left: [-0.33, 0], right: [0.33, 0], up: [0, 0.3], down: [0, -0.3] }[v.side] : [(v.side.right ?? 0) - (v.side.left ?? 0), (v.side.up ?? 0) - (v.side.down ?? 0)];
    if (!side) throw new Error(who + " side must specify the subject position: left, right, up or down");
    const fo = v.focus === undefined ? null : subject(v.focus);
    const sharp = fo ? (fo.spot ? fo.spot.find(null).p : V.mul([X, Y, Z].map((q, i) => V.mul(q, reach(fo.all, q) - reach(fo.all, neg(q)))).reduce(V.add), 0.5)) : null;
    const hole = v.f ? lens / 1000 / (2 * v.f) : Math.min(lens / 16000, dist * 0.003);
    return { sub, sharp, who: fo?.all[0] ?? lead, v: [...mid, a, el, Math.log(dist), Math.log(tan), side[0], side[1], v.roll ?? 0, Math.log(hole)], deep };
  };
  const between = (l, u) => {
    if (l.length === 1) return l[0].v;
    const q = u * (l.length - 1), i = Math.min(Math.floor(q), l.length - 2), t = q - i;
    const at = (k) => l[API.clamp(k, 0, l.length - 1)].v;
    if (l.length === 2) return at(0).map((x, k) => x + (at(1)[k] - x) * t);
    return at(i).map((_, k) => {
      const [a, b, c, d] = [at(i - 1)[k], at(i)[k], at(i + 1)[k], at(i + 2)[k]];
      return 0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t * t + (3 * b - a - 3 * c + d) * t * t * t);
    });
  };

  const eyesOf = (s, no, n, fps, aspect) => {
    const who = "Shot " + no + " (camera)", first = Object.fromEntries(VIEW.filter((k) => s.o[k] !== undefined).map((k) => [k, s.o[k]]));
    const l = [stateOf(first, s, aspect, who)];
    let keep = first;
    for (const x of s.to) l.push(stateOf(keep = { ...keep, ...x }, s, aspect, who));
    const ease = K.ease(s.o.ease, who), shake = s.o.shake === true ? 1 : s.o.shake ?? 0;
    const goal = (x, t) => {
      const p = x.v.slice(0, 3), who = x.sub.all[0], d = who ? K.delta(who, s.o.follow ? t : s.start) : null;
      return d && V.len(d.m[1]) > 0.5 ? V.add(d.t, Fr.app(d.m, p)) : p;
    };
    const drift = (t, k) => [0.37, 0.83, 1.71].reduce((a, w, i) => a + API.sind(360 * (t * w + API.rand(no * 97 + k * 13 + i))) / (i + 1.5), 0);
    const cam = Array.from({ length: n + 1 }, (_, i) => {
      const t = s.start + i / fps, p = between(l.map((x) => ({ v: [...goal(x, t), ...x.v.slice(3)] })), ease(n ? i / n : 0));
      const mid = p.slice(0, 3);
      const [a, el, dist, tan] = [p[3] + shake * 0.3 * drift(t, 1), API.clamp(p[4] + shake * 0.25 * drift(t, 2), -89.5, 89.5), Math.exp(p[5]), Math.exp(p[6])];
      const d = [API.sind(a) * API.cosd(el), API.sind(el), API.cosd(a) * API.cosd(el)], fwd = neg(d);
      let right = V.norm(V.cross(Y, fwd), X), up = V.cross(fwd, right);
      const span = dist * tan, aim = V.sub(mid, V.add(V.mul(right, p[7] * span * aspect), V.mul(up, p[8] * span)));
      const pos = V.add(aim, V.mul(d, dist));
      const f2 = V.norm(V.add(fwd, V.add(V.mul(right, shake * 0.004 * drift(t, 3)), V.mul(up, shake * 0.004 * drift(t, 4)))));
      if (p[9]) up = V.turn(up, fwd, p[9]);
      const sharp = l[0].sharp ? K.moved(l[0].who, t, l[0].sharp) : null;
      const focus = sharp ? Math.max(0.01, V.dot(V.sub(sharp, pos), f2)) : Math.max(0.01, dist - l[0].deep * 0.6);
      return [...pos, ...f2, ...up, tan, focus, Math.exp(p[10])].map((x) => Math.round(x * 1e6) / 1e6);
    });
    K.clear();
    return { cam, sub: [...new Set(l[0].sub.spot || !s.o.look || s.to.some((x) => x.look !== undefined) ? [] : l[0].sub.all.flatMap(K.leavesOf).flatMap((p) => p.ids ?? []))] };
  };

  K.shotEyes = () => {
    const [w, h] = cfg.size ?? [1280, 720];
    return engine.call("__bare", null) ? [] : shots.flatMap((s, i) => {
      try {
        return eyesOf(s, i + 1, 4, 4 / Math.max(s.secs, 0.1), w / h).cam.map((c) => K.sight(c, [w, h]));
      } catch {
        return [];
      }
    });
  };
  K.lens = (v, aspect) => {
    known(v, VIEW, "camera");
    return eyesOf({ o: v, to: [], start: 0 }, 1, 0, 24, aspect).cam[0];
  };
  K.eye = (v, aspect) => K.lens(v, aspect).slice(0, 10);
  Object.assign(K, { VIEW, known });

  K.film = () => {
    const web = engine.call("__asked", null).web;
    if (!shots.length || engine.call("__bare", null) || web && web !== "video") return;
    if (web && (cfg.hdr || cfg.sound || shots.some(s => s.fade))) throw new Error("Browser video supports SDR shots with hard cuts and no soundtrack. Remove hdr, sound and fade for this export.");
    K.season();
    const draft = engine.call("__draft", null), dir = (engine.call("__out", null) ?? ".").replace(/\\/g, "/");
    const [w, h] = cfg.size ?? [1280, 720], k = draft ? Math.min(1, 640 / Math.max(w, h)) : 1;
    const even = (x) => Math.max(64, Math.round(x * k / 2) * 2), fps = draft ? Math.min(12, cfg.fps ?? 24) : cfg.fps ?? 24;
    const size = [even(w), even(h)], quality = draft ? { spp: 8, denoise: 1, steps: 1, ai: false } : { spp: cfg.spp ?? 16, denoise: 0.7, steps: 4 };
    const total = shots.at(-1).end, issues = [], done = [], sim = K.simulate(total), air = K.burn(total), wet = K.flow(total, draft), only = engine.call("__only", null);
    if (sim && !draft && !sim.breaks.length && K.wantsBreak) issues.push("No fracture occurred. Impact was too weak; decrease tough");
    if (K.acting()) {
      const loose = new Set(K.all.filter((p) => p.through).flatMap((p) => p.ids ?? [])), tracks = K.tracks(0, total, 8).filter((x) => !x.ids.every((id) => loose.has(id))), many = Math.min(24, Math.ceil(total * 2));
      if (tracks.length) issues.push(...API.forge.call("film.clash", { tracks, times: Array.from({ length: many + 1 }, (_, i) => total * i / many) }).issues);
    }
    let device = "";
    shots.forEach((s, i) => {
      if (only && !only.includes(i + 1)) return;
      const n = Math.max(1, Math.round(s.secs * fps)), { cam, sub } = eyesOf(s, i + 1, n, fps, size[0] / size[1]);
      const r = API.forge.call("film.shot", { path: dir + "/.film/" + String(i + 1).padStart(2, "0") + ".mp4", size, fps, from: s.start, cam, tracks: K.tracks(s.start, s.end + 1 / fps, fps), subject: sub, thumb: shots.length > 2 ? 256 : 384, look: s.light, ...(wet.mark ? { shutter: 0.25, bounces: 3 } : {}), ...(cfg.shutter === undefined ? {} : { shutter: cfg.shutter }), hdr: !draft && !!cfg.hdr, sim: (sim?.hash ?? "") + air + wet.mark, ...quality });
      device = r.device;
      issues.push(...r.issues.map((x) => "Shot " + (i + 1) + ": " + x));
      done.push({ path: r.path, secs: r.secs, fade: only ? 0 : s.fade });
    });
    if (!done.length) {
      const drop = [...(sim?.shards ?? []), ...wet.drop];
      if (drop.length) API.forge.call("mesh.delete", { ids: drop });
      return;
    }
    API.forge.call("film.cut", { path: dir + "/film.mp4", fps, shots: done, issues, device, hdr: !draft && !!cfg.hdr, drop: [...(sim?.shards ?? []), ...wet.drop], sound: typeof cfg.sound === "string" ? { path: cfg.sound } : cfg.sound });
  };
})();

"use strict";
(() => {
  const { V } = K;
  const rgb = (c, k = 1) => (typeof c === "string" ? [1, 3, 5].map((i) => (parseInt(c.slice(i, i + 2), 16) / 255) ** 2.2) : c).map((x) => x * k);

  const snownight = (s) => {
    const moon = s.toward(s.key ?? { left: 142, up: 33 }), haze = [0.03, 0.046, 0.1];
    return {
      lamps: [{ to: moon, rgb: rgb([0.42, 0.58, 1], 0.2 * s.light), size: 1.5 }, { to: s.toward({ left: 38, up: 26 }), rgb: rgb([1, 0.8, 0.58], 0.34 * s.light), size: 30, focus: 0.35 }],
      sky: { top: rgb([0.026, 0.042, 0.1], s.light), rim: rgb([0.06, 0.08, 0.15], s.light), ground: rgb([0.04, 0.046, 0.07], s.light) },
      back: { top: [0.0032, 0.0075, 0.026], rim: haze, stars: 1, cloud: 0.34, moon, moon_rgb: [1.5, 1.62, 1.8], moon_size: 0.85 },
      fog: { density: Math.max(0.0018, 0.2 / s.wide) * s.fog, start: Math.max(s.far * 0.3, Math.min(s.far + s.wide * 0.4, s.wide * 6)), rgb: haze, low: 0.006 * s.fog, height: s.low, falloff: 2.6, patch: 0.4, air: 0.0014 * s.fog },
      floor: { at: [s.mid[0], s.low, s.mid[2]], reach: s.wide * 60, rgb: [0.3, 0.36, 0.5], rough: 0.85, spec: 0.25 },
      glow: { gain: 5.5 * s.glow },
      snow: { amount: 0.55 * s.snow, size: 0.011, wind: [0.42, -1.1, 0.16], sky: [0.03, 0.045, 0.085], moon: [0.03, 0.04, 0.07] },
      display: { exposure: 1.32, contrast: 1.24, white: 14, saturation: 1.14, bloom: 0.11, vignette: 0.3, grain: 0.05, auto: 0.12, auto_range: [0.85, 1.3] },
    };
  };

  const studio = (s) => {
    const back = rgb(s.back ?? "#d8d2c8"), lit = V.mul(back, 1.02);
    return {
      lamps: [
        { to: s.toward(s.key ?? { left: 48, up: 42 }), rgb: rgb([1, 0.95, 0.88], 1.7 * s.light), size: 17, focus: 0.4 },
        { to: s.toward({ right: 62, up: 20 }), rgb: rgb([0.78, 0.88, 1], 0.32 * s.light), size: 34 },
        { to: s.toward({ right: 152, up: 46 }), rgb: rgb([1, 0.97, 0.93], 0.9 * s.light), size: 13, aspect: 1.8 },
      ],
      sky: { top: rgb([0.5, 0.51, 0.53], s.light), rim: V.mul(back, 0.42 * s.light), ground: V.mul(back, 0.24 * s.light) },
      back: { top: V.mul(back, 0.7), rim: lit },
      floor: { at: [s.mid[0], s.low, s.mid[2]], reach: s.wide * 60, rgb: V.mul(back, 0.86), rough: 0.5, spec: 0.7 },
      fog: { density: 0.75 / s.wide * s.fog, start: s.far + s.wide * 0.9, rgb: lit },
      glow: { gain: 3.2 * s.glow },
      display: { exposure: 0.8, contrast: 1.32, white: 9, saturation: 1.14, bloom: 0.035, vignette: 0.24, grain: 0.04 },
    };
  };

  const ground = (s, c, more) => ({ at: [s.mid[0], s.low, s.mid[2]], reach: s.wide * 60, rgb: c, rough: 0.6, spec: 0.5, ...more });
  const isometric = (s) => {
    const back = rgb(s.back ?? "#e4e9ee");
    return {
      lamps: [{ to: s.toward(s.key ?? { left: 38, up: 50 }), rgb: rgb([1, 0.96, 0.9], 1.9 * s.light), size: 7 }, { to: s.toward({ right: 60, up: 30 }), rgb: rgb([0.8, 0.88, 1], 0.4 * s.light), size: 40 }],
      sky: { top: rgb([0.74, 0.78, 0.84], s.light), rim: V.mul(back, 0.62 * s.light), ground: V.mul(back, 0.4 * s.light) },
      back: { top: back, rim: back }, floor: ground(s, V.mul(back, 0.94), { spec: 0 }), glow: { gain: 2.6 * s.glow },
      display: { exposure: 0.74, contrast: 1.24, white: 10, saturation: 1.24, bloom: 0.02 },
    };
  };
  const clay = (s) => {
    const back = rgb(s.back ?? "#d8cfc5");
    return {
      ...studio({ ...s, back: s.back ?? "#d8cfc5" }), mats: { rgb: rgb("#cdb9a4"), rough: 0.86 }, glow: { gain: 0 },
      lamps: [{ to: s.toward(s.key ?? { left: 55, up: 40 }), rgb: rgb([1, 0.96, 0.9], 1.5 * s.light), size: 24, focus: 0.3 }, { to: s.toward({ right: 120, up: 35 }), rgb: rgb([0.86, 0.92, 1], 0.6 * s.light), size: 30 }],
      sky: { top: rgb([0.62, 0.62, 0.64], s.light), rim: V.mul(back, 0.5 * s.light), ground: V.mul(back, 0.3 * s.light) },
      display: { exposure: 0.84, contrast: 1.28, white: 8, saturation: 0.96, bloom: 0.02, vignette: 0.2, grain: 0.03 },
    };
  };
  const miniature = (s) => {
    const back = rgb(s.back ?? "#c9d3cf");
    return {
      ...studio({ ...s, back: s.back ?? "#c9d3cf" }),
      lamps: [{ to: s.toward(s.key ?? { left: 52, up: 40 }), rgb: rgb([1, 0.9, 0.74], 2.4 * s.light), size: 5 }, { to: s.toward({ right: 70, up: 26 }), rgb: rgb([0.7, 0.85, 1], 0.36 * s.light), size: 34 }],
      sky: { top: rgb([0.5, 0.58, 0.7], s.light), rim: V.mul(back, 0.45 * s.light), ground: V.mul(back, 0.25 * s.light) },
      glow: { gain: 4 * s.glow }, display: { exposure: 0.8, contrast: 1.42, white: 9, saturation: 1.42, bloom: 0.06, vignette: 0.3, grain: 0.03 },
    };
  };
  const cinematic = (s) => {
    const haze = rgb(s.back ?? [0.062, 0.05, 0.052]);
    return {
      lamps: [{ to: s.toward(s.key ?? { left: 118, up: 15 }), rgb: rgb([1, 0.56, 0.26], 5.2 * s.light), size: 3 }, { to: s.toward({ right: 48, up: 34 }), rgb: rgb([0.26, 0.52, 0.8], 0.42 * s.light), size: 40 }],
      sky: { top: rgb([0.045, 0.085, 0.13], s.light), rim: rgb([0.17, 0.13, 0.12], s.light), ground: rgb([0.03, 0.03, 0.034], s.light) },
      back: { top: [0.01, 0.024, 0.042], rim: V.mul(haze, 1.6) }, floor: ground(s, [0.05, 0.052, 0.056], { rough: 0.4, spec: 1 }),
      fog: { density: 0.5 / s.wide * s.fog, start: s.far + s.wide * 0.5, rgb: haze, low: 0.12 / s.wide * s.fog, height: s.low, falloff: 2 / s.wide, patch: 0.3, air: 0.03 / s.wide * s.fog },
      glow: { gain: 6 * s.glow }, display: { exposure: 1.12, contrast: 1.46, white: 13, saturation: 1.12, bloom: 0.13, vignette: 0.42, grain: 0.1 },
    };
  };
  const architecture = (s) => {
    const rim = rgb(s.back ?? "#dfeaf3");
    return {
      lamps: [{ to: s.toward(s.key ?? { left: 48, up: 38 }), rgb: rgb([1, 0.92, 0.78], 4.8 * s.light), size: 0.7 }],
      sky: { top: rgb([0.3, 0.5, 0.9], 0.8 * s.light), rim: rgb([0.66, 0.78, 0.92], 0.66 * s.light), ground: rgb([0.34, 0.33, 0.3], s.light) },
      back: { top: rgb("#4f8fd0"), rim }, floor: ground(s, rgb("#a3a08f"), { rough: 0.9, spec: 0.3 }),
      fog: { density: 0.16 / s.wide * s.fog, start: s.far + s.wide * 3, rgb: rim }, glow: { gain: 2 * s.glow },
      display: { exposure: 0.62, contrast: 1.3, white: 12, saturation: 1.12, bloom: 0.03, vignette: 0.08 },
    };
  };
  const toon = (s) => {
    const back = rgb(s.back ?? "#cfe6ea");
    return {
      lamps: [{ to: s.toward(s.key ?? { left: 42, up: 46 }), rgb: rgb([1, 0.96, 0.86], 1.35 * s.light), size: 0.5 }],
      sky: { top: rgb([0.56, 0.6, 0.74], s.light), rim: rgb([0.56, 0.6, 0.74], s.light), ground: rgb([0.56, 0.6, 0.74], s.light) },
      back: { top: V.mul(back, 0.94), rim: back }, floor: ground(s, [0.8, 0.8, 0.8]), toon: { bands: 3, outline: 2.4, line: [0.016, 0.012, 0.022] }, display: { exposure: 1.14 },
    };
  };
  const blueprint = (s) => ({ lamps: [], sheet: { paper: rgb(s.back ?? "#17417c"), ink: [0.93, 0.965, 1], title: s.title, parts: K.names().length }, display: { exposure: 1 } });

  const soft = (part) => (cam, s, view) => {
    if (view.f !== undefined) return {};
    const c = [...cam], d = view.focus === undefined ? V.dot(V.sub(s.mid, c.slice(0, 3)), c.slice(3, 6)) : c[10], deep = s.wide * 0.6;
    [c[10], c[11]] = [d, part * c[9] * d * (d + deep) / deep];
    return { cam: c };
  };
  const flat = (cam, s) => {
    const c = [...cam], back = s.wide * 4;
    [0, 1, 2].forEach((k) => { c[k] -= c[k + 3] * back; });
    c[11] = 0;
    return { cam: c, ortho: cam[9] * cam[10] };
  };
  const upright = (cam) => {
    const c = [...cam], w = Math.hypot(c[3], c[5]);
    if (w < 0.5) return {};
    const lean = c[4] / w;
    [c[3], c[4], c[5], c[6], c[7], c[8]] = [c[3] / w, 0, c[5] / w, 0, 1, 0];
    return { cam: c, shift: [0, -lean / c[9]] };
  };
  K.LOOKS = {
    studio: { set: studio }, snownight: { set: snownight }, clay: { set: clay },
    miniature: { set: miniature, view: { from: { left: 30, up: 30 }, lens: 85 }, lens: soft(0.02) },
    isometric: { set: isometric, view: { from: { left: 45, up: 35.264 } }, lens: flat },
    cinematic: { set: cinematic, view: { from: { left: 28, up: 6 }, lens: 60 }, size: [1920, 804], lens: soft(0.006) },
    architecture: { set: architecture, view: { from: { left: 34, up: 5 }, lens: 28 }, lens: upright },
    toon: { set: toon }, blueprint: { set: blueprint },
  };
})();

"use strict";
(() => {
  const { V } = K;
  const OWN = ["name", "size", "spp", "key", "light", "glow", "fog", "snow", "back", "exposure", "sky"];

  const { LOOKS } = K;
  const list = [];
  API.render = (look, o = {}) => {
    if (!LOOKS[look]) throw new Error("Unknown preset " + look + ". Available: " + Object.keys(LOOKS).join(", "));
    K.known(o, [...K.VIEW, ...OWN], "render");
    list.push({ look, o });
  };
  const amount = (o, k) => {
    const v = o[k] ?? 1;
    if (!(v >= 0)) throw new Error("render " + k + " expects a multiplier: 1 leaves it unchanged, 0 disables it");
    return v;
  };
  const framed = ({ look, o }) => {
    const own = LOOKS[look], view = Object.fromEntries(K.VIEW.filter((k) => o[k] !== undefined).map((k) => [k, o[k]])), size = (o.size ?? own.size ?? [1280, 720]).map((x) => Math.round(x * (engine.call("__draft", null) ? 0.5 : 1) / 2) * 2);
    const [lo, hi] = engine.call("__feel", { op: "span" }) ?? [[-0.5, 0, -0.5], [0.5, 1, 0.5]], mid = V.mul(V.add(lo, hi), 0.5);
    if (view.look === undefined) view.look = K.make("全部", "box", { size: V.sub(hi, lo) }, {}).center(mid).guide();
    return { cam: K.lens({ lens: 50, ...own.view, ...(view.eye && { from: undefined }), ...view }, size[0] / size[1]), size, lo, hi, mid };
  };
  const photo = (o) => {
    if (o.sky === undefined) return null;
    const was = [K.photo, K.quiet];
    [K.photo, K.quiet] = [null, true];
    try {
      if (typeof o.sky === "function") o.sky();
      if (!K.photo) throw new Error("render sky expects an environment map: import dusk from \"asset:name\", then sky: dusk or sky: () => dusk({ turn: 90 })");
      if (o.key) throw new Error("Do not combine render sky with key. The map provides lighting; use turn to rotate it");
      return K.photo;
    } finally {
      [K.photo, K.quiet] = was;
    }
  };
  const shoot = ({ look, o }, i) => {
    const draft = engine.call("__draft", null), { cam, size, lo, hi, mid } = framed({ look, o }), own = LOOKS[look], fwd = cam.slice(3, 6), az = API.atan2d(-fwd[0], -fwd[2]);
    const toward = (a) => {
      const [l, up] = K.angles(a);
      return [API.sind(az + l) * API.cosd(up), API.sind(up), API.cosd(az + l) * API.cosd(up)];
    };
    const s = { toward, mid, low: lo[1], wide: V.len(V.sub(hi, lo)) / 2, far: V.len(V.sub(mid, cam.slice(0, 3))), key: o.key, back: o.back, title: K.roots().length === 1 ? K.roots()[0].name : o.name, ...Object.fromEntries(["light", "glow", "fog", "snow"].map((k) => [k, amount(o, k)])) };
    const set = { ...own.set(s), ...own.lens?.(cam, s, o) };
    set.display.exposure *= 2 ** (o.exposure ?? 0);
    if (engine.call("__preview", null)) {
      const dir = (engine.call("__out", null) ?? ".").replace(/\\/g, "/");
      return API.forge.call("film.still", { path: (/^([/\\]|\w:)/.test(o.name ?? "") ? "" : dir + "/") + (o.name ?? "render" + (i || "")) + ".png", size, cam: set.cam ?? cam, ortho: set.ortho, quick: true });
    }
    const env = photo(o);
    if (env) Object.assign(set, { photo: { ...env, gain: env.gain * s.light, low: s.low }, lamps: [], ...(env.show && { floor: undefined, fog: undefined, back: undefined }) });
    const dir = (engine.call("__out", null) ?? ".").replace(/\\/g, "/");
    API.forge.call("film.still", { path: (/^([/\\]|\w:)/.test(o.name ?? "") ? "" : dir + "/") + (o.name ?? "render" + (i || "")) + ".png", size, spp: draft ? 32 : o.spp ?? 256, cam, ...set });
  };
  K.sight = (cam, [w, h]) => [...cam.slice(0, 3), h / 2 / cam[9], ...cam.slice(3, 6), Math.atan(cam[9] * Math.hypot(1, w / h))];
  K.eyes = () => {
    const l = wanted().map((x) => { const { cam, size } = framed(x); return K.sight(cam, size); });
    return [...l, ...K.shotEyes()];
  };
  const wanted = () => {
    const want = engine.call("__asked", null).render, usual = engine.call("__project", null)?.render;
    const base = typeof usual === "string" ? { look: usual, o: {} } : usual ? { look: usual.look, o: Object.fromEntries(Object.entries(usual).filter(([k]) => k !== "look")) } : null;
    if (want === false || engine.call("__bare", null)) return [];
    if (!list.length && engine.call("__asked", null).web === "image") return [base ?? { look: "studio", o: {} }];
    const all = list.length ? list.map((x) => ({ look: want ?? x.look, o: { ...base?.o, ...x.o } })) : want ? [{ look: want, o: base?.o ?? {} }] : [];
    for (const x of all) if (!LOOKS[x.look]) throw new Error("Unknown preset " + x.look + ". Available: " + Object.keys(LOOKS).join(", "));
    return all;
  };
  K.develop = () => {
    const l = wanted();
    if (l.length) K.season();
    l.forEach(shoot);
  };
})();

"use strict";
(() => {
  const { V, Fr, Piece } = K;
  const call = (n, a) => API.forge.call(n, Object.fromEntries(Object.entries(a).filter(([, v]) => v !== undefined)));
  const small = (p) => Math.min(...p.extent);
  const { bevel, rings } = K;
  const arc = (cx, cy, r, a0, a1, n) => Array.from({ length: n + 1 }, (_, i) => {
    const a = a0 + (a1 - a0) * i / n;
    return [Math.max(0, cx + r * API.cosd(a)), cy + r * API.sind(a)];
  });
  const swell = (r) => {
    const at = (i) => r[API.clamp(i, 0, r.length - 1)];
    return Array.from({ length: (r.length - 1) * 6 + 1 }, (_, j) => {
      const i = Math.min(Math.floor(j / 6), r.length - 2), t = j / 6 - i, [a, b, c, d] = [at(i - 1), at(i), at(i + 1), at(i + 2)];
      return Math.max(0, b + 0.5 * t * (c - a + t * (2 * a - 5 * b + 4 * c - d + t * (3 * b - a - 3 * c + d))));
    });
  };

  const spared = (p) => (p.opts.keep ? [...(p.snug ?? []), ...p.opts.keep] : p.snug);
  const CRISP = {
    ball(p, id, s, call) {
      const [segs, tall] = rings.ball(p, Math.max(...p.spec.r));
      call("mesh.sphere", { id, mat: s.mat, r: p.spec.r, segs, rings: tall });
    },
    box(p, id, s, call) {
      const e = bevel(p);
      call("mesh.box", { id, mat: s.mat, size: p.spec.size });
      if (e > 1e-6) call("mesh.bevel", { id, width: e, segments: rings.edge(p, e), ...p.opts.edge, skip: spared(p) });
    },
    cylinder(p, id, s, call) {
      const { r, r_top: t, h } = p.spec, e = bevel(p), n = p.opts.segs ?? rings.ring(p, Math.max(r, t));
      const at = (d) => (!spared(p)?.some((s) => s[1] === d) && (!p.opts.edge || p.opts.edge.face.some((f) => f[1] * d > 0.5)) ? e : 0);
      const a = Math.min(at(-1), r * 0.9), b = Math.min(at(1), t * 0.9), y = h / 2;
      const profile = [[0, -y], ...(a > 1e-6 ? arc(r - a, -y + a, a, -90, 0, rings.edge(p, a)) : [[r, -y]]), ...(b > 1e-6 ? arc(t - b, y - b, b, 0, 90, rings.edge(p, b)) : [[t, y]]), ...(t > 1e-6 ? [[0, y]] : [])];
      call("mesh.lathe", { id, mat: s.mat, profile, segs: n, crease: p.opts.crease ?? (n > 16 ? 50 : 20) });
    },
    torus: (p, id, s, call) => call("mesh.torus", { id, mat: s.mat, r: p.spec.r, tube: p.spec.tube, segs: p.opts.segs ?? rings.ring(p, p.spec.r) * 2, sides: p.opts.segs ? Math.max(5, Math.round(p.opts.segs / 2)) : rings.tube() }),
    lathe: (p, id, s, call) => call("mesh.lathe", { id, mat: s.mat, profile: p.opts.curve ? rings.run(p, p.spec.profile).map((i) => p.spec.profile[i]) : p.spec.profile, caps: K.ringed(p.spec.profile) ? false : undefined, segs: rings.lathe(p, p.sup([1, 0, 0])), crease: p.opts.crease ?? 35 }),
    extrude(p, id, s, call) {
      const { outline, holes, depth } = p.spec;
      const e = bevel(p, depth * 0.3), segs = rings.edge(p, e), some = p.opts.edge ?? (spared(p) && { face: [[0, 0, 1], [0, 0, -1]] });
      call("mesh.extrude", { id, mat: s.mat, outline, holes, depth, ...(e > 1e-6 && !some ? { bevel: e, segs } : {}) });
      call("mesh.move", { id, rot: [-90, 0, 0] });
      call("mesh.move", { id, at: [0, 0, depth / 2] });
      if (e > 1e-6 && some) call("mesh.bevel", { id, width: e, segments: segs, ...some, skip: spared(p) });
    },
    limb(p, id, s, call) {
      let path = p.path();
      const r = [].concat(p.spec.r), rs = r.length > 2 ? swell(r) : r, big = Math.max(...rs), flat = p.spec.flat ?? 1;
      let scales = path.map((_, i) => {
        if (rs.length < 2) return 1;
        const q = i / Math.max(1, path.length - 1) * (rs.length - 1), k = Math.min(Math.floor(q), rs.length - 2);
        return API.lerp(rs[k], rs[k + 1], q - k) / big;
      });
      const kept = rings.run(p, path.map((q, i) => [...q, scales[i] * big]));
      [path, scales] = [path, scales].map((l) => kept.map((i) => l[i]));
      if (!p.opts.crisp) {
        const cap = (end, near, k) => rings.cap().map((a) => ({ p: V.add(end, V.mul(V.norm(V.sub(end, near)), big * k * API.sind(a) * (flat < 0.5 ? flat : 1))), k: k * API.cosd(a) }));
        const n = path.length - 1;
        const head = cap(path[0], path[1], scales[0]), tail = cap(path[n], path[n - 1], scales[n]).reverse();
        path = [...head.map((c) => c.p), ...path, ...tail.map((c) => c.p)];
        scales = [...head.map((c) => c.k), ...scales, ...tail.map((c) => c.k)];
      }
      const sides = rings.side(p, big);
      const w = p.opts.strip ? bevel(p, big * flat * 0.9) : 0;
      const section = flat < 1 ? (p.opts.strip ? [[-1, -1], [1, -1], [1, 1], [-1, 1]].flatMap(([x, y]) => (w ? (x * y > 0 ? [[x * big, y * (big * flat - w)], [x * (big - w), y * big * flat]] : [[x * (big - w), y * big * flat], [x * big, y * (big * flat - w)]]) : [[x * big, y * big * flat]])) : Array.from({ length: sides }, (_, i) => [big * API.cosd(i * 360 / sides), big * flat * API.sind(i * 360 / sides)])) : undefined;
      const across = p.spec.side && section ? section.map(([x, y]) => [-y, x]) : section;
      call("mesh.sweep", { id, mat: s.mat, path, ...(section ? { section: across, up: p.spec.side ?? K.lie(p) } : { radius: big, sides }), scales: scales.every((k) => k === 1) ? undefined : scales.map((k) => Math.max(k, 0.02)) });
    },
  };

  const bake = (p, id, mat, pose, plan, bare, move) => {
    const trace = bare ? {} : K.traceOf(p, pose, K.batch);
    const desc = toArgs(plan.map(([op, { id, mat, ...args }]) => [op, args]));
    const hit = engine.call("__unit", { op: "shape", id, mat, desc, ...trace });
    if (hit == null && move) return call(plan[0][0], { ...plan[0][1], ...move });
    if (hit !== true) {
      for (const [name, args] of plan) call(name, args);
      if (hit === false) engine.call("__unit", { op: "freeze", id });
    }
    if (move) call("mesh.move", { id, ...move });
  };
  const bypass = (p, id, mat, pose, reason, bare) => {
    if (!bare && K.tracing) engine.call("__unit", { op: "shape", id, mat, skip: reason, ...K.traceOf(p, pose) });
  };

  const organic = K.organic = (p) => p.opts.noise || p.opts.grow || p.opts.sym;
  const cellOf = (p, s) => {
    if (s.cell) return s.cell;
    const far = K.baring ? 1 : p.world().s, big = Math.max(...K.guessed(() => p.extent)) * far;
    const thin = K.leaves(p).reduce((m, k) => Math.min(m, k.thin * (K.baring ? 1 : k.world().s)), Infinity);
    const melt = s.blend > 0 ? s.blend * far / 4 : Infinity;
    return API.clamp(Math.min(thin / 2.2, melt), big / 260, big / 110) * rings.cell();
  };
  K.leaves = (p) => (p.kids.length ? K.grown(p).flatMap(K.leaves) : [p]);
  Object.defineProperty(Piece.prototype, "thin", { get() {
    if (this.kind === "limb") return Math.min(...[].concat(this.spec.r).filter((r) => r > 0)) * 2 * (this.spec.flat ?? 1);
    if (this.kind === "torus") return this.spec.tube * 2;
    return small(this);
  } });

  const nameOf = (p) => {
    const l = [];
    for (let q = p; q; q = q.parent) {
      const top = q === K.home?.top;
      if (top ? !q.husk || q === p : q.name !== "pair" && !q.husk) l.unshift(top ? "@" : q.key === undefined ? q.name : q.name.replace(/[.#|]/g, "_") + "#" + q.key);
      if (top) return K.home.tag + l.join(".");
    }
    return l.join(".");
  };

  const draped = (p, id, f) => {
    const o = K.layOf(p);
    if (!o) return false;
    const who = K.say(p) + " fabric", b = p.extent, { to = [0, 1, 2].map((i) => +(b[i] === Math.max(...b))), ...more } = o, d = Array.isArray(to) ? to : K.WORDS[to];
    if (!d) throw new Error(who + ": cut to must specify a direction like \"front\", \"up\" or [x, y, z]");
    const got = K.tellOff("uv.drape", { id, ...more, to: f ? Fr.dir(f, d) : d });
    if (got.closed) engine.call("__warn", who + ": this surface closes on itself and cannot be flattened without distorting the weave. Split it into panels or use grain: \"along\"");
    else if (got.pull > 0.12) engine.call("__warn", who + ": strong curvature distorts the weave by up to " + Math.round(got.pull * 100) + "%. Split into panels for a more even weave");
    return true;
  };
  const dotted = (id, mat) => {
    if (!K.speckled(mat) || !call("uv.facet", { id, from: [API.rand(K.turnCount * 31 + 7), API.rand(K.turnCount * 57 + 3)] }).bent) return false;
    K.turnCount++;
    return true;
  };
  const boxed = (p, id, mat, done) => {
    if (K.pictured(mat)) return call("uv.picture", { id });
    if (!K.grained(mat) || draped(p, id) || dotted(id, mat)) return;
    const b = p.extent, way = p.opts.grain, long = (way ? (Array.isArray(way) ? way : K.WORDS[way]).map(Math.abs) : b).reduce((m, x, i, l) => (x > l[m] ? i : m), 0), n = K.turnCount++, along = K.runs(mat) ?? b[1] <= Math.min(b[0], b[2]);
    call("uv.box", { id, into: "uv", grain: !way && (done && !K.runs(mat) || !along || Math.max(...b) < 1.15 * Math.min(...b)) ? undefined : ["x", "y", "z"][long], from: [API.rand(n * 31 + 7), API.rand(n * 57 + 3)] });
  };
  const form = (p, id, s = {}, parts = K.parts(p, p.world()), bare, pose) => {
    const mat = bare ? undefined : K.matOf(K.core(p));
    const plan = [["sculpt.form", { id, mat, parts, blend: s.blend, size: cellOf(p, s), relax: s.relax, crease: s.crease }]];
    if (K.detail > 1) plan.push(["clean.simplify", { id, ratio: 0.001, max_error: K.slackOf(p) / 2 }]);
    if (parts.some((q) => q.kind === "mesh" || q.mat !== undefined && q.mat !== mat)) {
      bypass(p, id, mat, pose, "composite-form", bare);
      for (const [name, args] of plan) call(name, args);
    } else {
      plan[0][1].parts = parts.map(({ mat, ...q }) => q);
      bake(p, id, mat, pose, plan, bare);
    }
    if (!bare) boxed(p, id, mat, true);
  };

  const shape = (p, id, bare) => {
    if (organic(p)) {
      const f = p.world(), was = Object.getOwnPropertyDescriptor(p, "world");
      p.world = () => Fr.ID;
      try {
        form(p, id, {}, undefined, bare, f);
      } finally {
        if (was) Object.defineProperty(p, "world", was);
        else delete p.world;
      }
      return call("mesh.move", { id, ...Fr.placed(f) });
    }
    if (p.kind === "csg") {
      K.weave(p, id);
      if (!bare && K.grained(K.matOf(p))) draped(p, id, p.world());
      return;
    }
    const mat = bare ? undefined : K.matOf(p);
    const s = { mat }, f = p.world();
    if (p.kind === "mesh") {
      if (p.own) {
        if (p.redo) {
          const [make, { cut, ...args }, single] = p.redo;
          if (cut === undefined && ["mesh.raw", "mesh.sweep", "mesh.loft", "mesh.plane"].includes(make)) {
            bake(p, id, mat, f, [[make, { ...args, id, mat }]], bare, Fr.placed(f, p.stretch));
          } else {
            bypass(p, id, mat, f, "special-mesh", bare);
            call(make, { id, mat, ...args, cut: K.cutOf(p, mat), ...Fr.placed(f, p.stretch) });
          }
          if (make === "mesh.plane" || single) call("mat.set", { name: mat, two_sided: true });
          if (!bare && K.grained(mat) && !draped(p, id, f) && (args.uv || !dotted(id, mat))) {
            const along = p.opts.grain === "along", path = ["mesh.loft", "mesh.sweep"].includes(make);
            if (along && !path && !args.uv) throw new Error(K.say(p) + " cannot use grain: \"along\". Use loft or tube with section. For a custom solid, supply uv in meters to follow the UV layout");
            if (args.uv || along) call("uv.fit", { id, plain: args.uv ? true : undefined });
            else call("uv.box", { id, into: "uv" });
          }
          if (!bare && !args.uv && K.pictured(mat)) call("uv.picture", { id });
          return;
        }
        bypass(p, id, mat, f, "source-mesh", bare);
        call("mesh.copy", { from: p.spec.id, id, ...Fr.placed(f, p.stretch) });
        if (!bare && p.opts.mat !== undefined) call("mat.assign", { id, mat, sel: {} });
        return;
      }
      bypass(p, id, mat, f, "external-mesh", bare);
      if (p.stretch.some((k) => k !== 1) || f !== Fr.ID && (V.len(f.t) > 0 || f.s !== 1 || f.flip || p.how)) call("mesh.move", { id: p.spec.id, ...Fr.placed(f, p.stretch) });
      if (!bare && p.opts.mat !== undefined) call("mat.assign", { id: p.spec.id, mat, sel: {} });
      return;
    }
    const plan = [], add = (n, a) => plan.push([n, a]);
    CRISP[p.kind](p, id, s, add);
    if (p.stretch.some((k) => k !== 1)) add("mesh.move", { id, scale: p.stretch });
    if (["box", "cylinder"].includes(p.kind) || p.kind === "lathe" && !p.opts.curve) add("mesh.even", { id, crease: p.opts.crease ?? { cylinder: p.opts.segs <= 16 ? 20 : 50, lathe: 35 }[p.kind] ?? 32 });
    bake(p, id, mat, f, plan, bare);
    const round = !bare && K.fitted(mat) && { lathe: [1, 1], cylinder: [1, 1], limb: [1, 1], ball: p.spec.r && [2 * Math.PI * p.spec.r[0], Math.PI * p.spec.r[1]], torus: [2 * Math.PI * p.spec.r, 2 * Math.PI * p.spec.tube] }[p.kind];
    if (round && K.grained(mat) && !K.layOf(p) && !(p.kind !== "cylinder" && dotted(id, mat))) {
      const turned = ["lathe", "cylinder"].includes(p.kind), rim = turned && 2 * Math.PI * p.sup([1, 0, 0]), high = !turned || p.kind === "cylinder" ? p.spec.h : p.spec.profile.reduce((s, q, i, l) => s + (i ? Math.hypot(q[0] - l[i - 1][0], q[1] - l[i - 1][1]) : 0), 0);
      call("uv.fit", { id, span: round, caps: turned || undefined, cross: turned && K.runs(mat) && rim > high || undefined, from: API.rand(K.turnCount++ * 57 + 3) });
    } else if (!bare) boxed(p, id, mat);
    call("mesh.move", { id, ...Fr.placed(f) });
  };
  const one = (p, id, bare) => {
    try {
      shape(p, id, bare);
    } catch (e) {
      if (!(e.cause instanceof EngineError)) throw e;
      throw new Error(K.say(p) + " could not be built: " + e.cause.detail, { cause: e.cause });
    }
  };
  K.turnCount = 1;

  const build = (p) => {
    if (p.ids) return p.ids;
    if (p.kind === "group") p.ids = p.kids.flatMap(build);
    else {
      const id = p.kind === "mesh" && !p.own ? p.spec.id : K.unique(nameOf(p));
      p.world();
      one(p, id);
      K.spotted(p, id);
      p.ids = [id];
      p.refs = [[id, "", 0, 0]];
    }
    return p.ids;
  };

  const apart = engine.call("__asked", null).apart === true;
  const twins = (list) => {
    if (apart) return;
    const by = new Map(), mover = K.movers();
    for (const p of list) {
      if (p.kind === "mesh" || p.kids.length && p.kind !== "csg" || p.ids || p.opts.over || K.moves(p) || K.footed(p) || K.hewn(p)) continue;
      const f = p.world();
      const t = p.kids.length ? K.tell(p) : null;
      if (t?.objs.length) continue;
      const key = toArgs([p.kind, t ? t.desc : p.spec, p.stretch, p.soft, K.slackOf(p), K.layOf(p), { ...p.opts, mat: K.matOf(p) }, p.path && !p.pinned ? p.path() : p.pinned ? p.name + K.turnCount++ : 0, nameOf(p.twin ?? p), organic(p) ? f.s : 0, mover(p)]);
      by.set(key, [...(by.get(key) ?? []), p]);
    }
    for (const l of by.values()) {
      if (l.length < 6 && !(l.length > 1 && l.some((p) => p.twin))) continue;
      const proto = K.unique("_one_" + l[0].name), id = K.unique(nameOf(l[0]));
      const keep = l[0].world;
      l[0].world = () => Fr.ID;
      const was = K.batch;
      K.batch = l;
      try {
        one(l[0], proto);
      } finally {
        l[0].world = keep;
        K.batch = was;
      }
      call("mesh.place", { from: proto, id, list: l.map((p) => Fr.placed(p.world())) });
      call("mesh.delete", { ids: proto });
      l.forEach((p, i) => { p.ids = [id]; p.shared = true; p.refs = [[id, "", 0, i]]; });
    }
  };

  K.hands = { build, twins, nameOf, one, form };
  K.flush = () => {
    const was = K.tracing;
    try {
      K.tracing = !K.testing;
      if (K.tracing) K.indexPaths(K.roots());
      flush();
    } finally {
      K.tracing = was;
    }
  };
  const flush = () => {
    const roots = K.roots().filter((p) => !p.ids);
    K.ready(roots);
    if (!roots.length) return;
    K.crowded = roots.length > 9;
    const singles = K.wholes(roots);
    twins(roots.flatMap(function down(p) {
      return p.ids ? [] : p.kind === "group" ? p.kids.flatMap(down) : [p];
    }));
    roots.forEach((p) => build(p));
    K.saw();
    const up = (p) => {
      let q = p;
      while (q && !q.ids) q = q.parent;
      return q?.ids ?? [];
    };
    const mine = K.all.filter((p) => p.own && !K.sealed(p) && !p.redo), done = (p) => up(p).length > 0 || K.under(p)?.standin;
    const own = [...new Set(mine.filter((p) => done(p) && !p.gone && !mine.some((q) => !done(q) && q.spec === p.spec)).map((p) => p.spec.id))];
    K.clear(own);
    K.sweepUp();
    mine.forEach((p) => { if (done(p)) p.gone = true; });
    K.loaded.clear();
    engine.call("stage.names", { list: K.names() });
    const open = K.all.filter((p) => !K.under(p) && K.label(p)), shut = open.filter((p) => p.whole && K.sealed(p)), head = (p, l) => l.map((n) => K.label(p) + "." + n);
    for (const p of open) if (p.wires && !K.sealed(p)) K.links.push(...p.wires.splice(0));
    const pairs = [...K.links.splice(0).map((l) => l.map(K.label)).filter(([a, b]) => a && b && a !== b), ...shut.flatMap((p) => p.seal.links.map((l) => head(p, l)))];
    const marked = (k) => [...open.filter((p) => p[k]).map(K.label).filter(Boolean), ...shut.flatMap((p) => head(p, p.seal[k + "s"]))];
    engine.call("stage.links", { pairs, float: marked("afloat"), scans: open.filter((p) => p.scan).flatMap(up), through: marked("through"), crews: marked("crew"), zones: [...open.filter((p) => !(p.whole && K.sealed(p)) && p.zones).flatMap((p) => p.zones.map((z) => K.zoned(p.world(), z, K.label(p)))), ...shut.flatMap((p) => (p.seal.zones ?? []).map((z) => K.zoned(p.world(), z, [K.label(p), z.who].filter(Boolean).join("."))))] });
    K.finish(roots, singles);
    K.clear();
    if (K.worn.size && !engine.call("__asked", null).plain) (engine.call("stage.wear", { worn: [...K.worn].map(([mat, w]) => ({ mat, ...w })), eyes: K.eyes(), fine: K.fine }).told ?? []).forEach((t) => engine.call("__warn", t));
  };
  Piece.prototype.build = function () {
    const was = K.tracing;
    try {
      if (!this.ids && !was && !K.testing) {
        K.tracing = true;
        K.indexPaths(K.roots());
      }
      const ids = build(this);
      return ids.length === 1 ? ids[0] : ids;
    } finally {
      K.tracing = was;
    }
  };

  const FLUSH = /^(film\.(?!sky)|view|file|stage|print|clean|ref|bake\.grime)\b/;
  const swap = (v) => (v instanceof Piece ? v.build() : Array.isArray(v) ? v.flatMap((x) => (x instanceof Piece ? K.flat(x.build()) : [swap(x)])) : v && K.record(v) ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, swap(x)])) : v);
  K.before = (name, args) => {
    if (/^(light\.|film\.sky|render\.set)/.test(name)) K.lit = true;
    if (name === "film.sky") K.photo = null;
    if (K.quiet) return args;
    if (name === "file.save" && args?.live !== undefined) K.live = args.live, args = Object.fromEntries(Object.entries({ ...(args.live ? { bake: false } : {}), ...args }).filter(([k]) => k !== "live"));
    for (const w of K.watching) w.bad = true;
    if (typeof args?.id === "string") K.sites.set(args.id, new Error());
    if (name === "file.load" && args.id) K.files.add(args.id);
    if (!FLUSH.test(name)) K.ready(null, args);
    K.quiet = true;
    try {
      const a = swap(args);
      if (FLUSH.test(name)) K.flush();
      if (/^(film|view|print|clean|file\.save|bake\.grime)\b/.test(name)) K.season();
      return a;
    } finally {
      K.quiet = false;
    }
  };
  K.end = () => {
    const edits = engine.call("__unit", { op: "edits" });
    if (edits !== null) K.editScene(typeof edits === "string" ? JSON.parse(edits) : edits);
    K.tellNeeds();
    K.quiet = true;
    K.flush();
    if (engine.call("__out", null) || engine.call("__asked", null).render === false) K.season();
    K.sweepUp();
    K.tidy();
    K.sweepUp();
    if (!engine.call("__bare", null)) K.record0();
    K.clear();
    K.film();
    if (K.waiting()) API.settle();
    K.quiet = true;
    K.develop();
    K.quiet = false;
    K.over = true;
    K.stow();
    K.leftover();
  };
})();

"use strict";
(() => {
  const { Fr, V } = K;
  K.Piece.prototype.freeze = function () {
    if (this.ids) throw new Error(K.say(this) + " is already built; freeze it before rendering");
    K.touch(this.parent);
    this.frozen = true;
    return this;
  };
  const paths = new WeakMap();
  const index = K.indexPaths = (roots, head = "") => {
    for (const [p, n] of K.named(roots)) {
      const path = head + n;
      paths.set(p, path);
      if (p.kind === "group" && !K.sealed(p)) index(p.kids, path + ".");
    }
  };
  const pathOf = (p) => {
    for (let q = p.real ?? p; q; q = q.parent) if (paths.has(q)) return paths.get(q);
  };
  K.traceOf = (p, pose, list) => {
    if (!K.tracing || K.feeling || K.baring) return {};
    const path = pathOf(p);
    if (!path) return {};
    const part = [];
    for (let q = p.real ?? p; q && !paths.has(q) && q.parent; q = q.parent) part.unshift(q.parent.kids.indexOf(q));
    return { path, kind: p.kind, pose, operand: part.length ? part : undefined, paths: list?.length > 1 ? list.slice(0, 64).map(pathOf) : undefined };
  };
  const locate = (path, loose) => {
    let kids = K.roots(), p;
    for (const name of path.split(".")) {
      if (p) {
        if (p.kind !== "group") throw new Error("Cannot descend into " + K.say(p) + " in " + path);
        kids = p.kids;
      }
      const match = K.named(kids).find(([, label]) => label === name);
      if (!match) throw new Error("Unknown edit path: " + path + " (missing " + name + ")");
      p = match[0];
      if (!loose && p.key === undefined && name.includes("#")) throw new Error("Unstable edit path: " + path + ". Assign a key to same-named siblings");
      if (p.ids) throw new Error("Already built: " + path + ". Apply edits before build or rendering");
    }
    return p;
  };
  K.locate = locate;
  const fields = ["set", "color", "look", "shift", "spin", "scale"];
  K.editScene = (edits) => {
    if (!Array.isArray(edits)) throw new Error("Expected edits: [{ path, set, color, shift, spin, scale }]");
    const seen = new Set();
    const targets = edits.map((o) => {
      if (!K.isPlain(o) || typeof o.path !== "string" || !o.path || seen.has(o.path)) throw new Error("Each edit needs a unique path");
      const { path, kind, part, ...delta } = o, keys = Object.keys(delta);
      seen.add(path);
      const p = locate(path);
      if (kind !== undefined && p.kind !== kind || part !== undefined && p.unit?.id !== part) throw new Error("Edit target changed: " + path);
      const bad = keys.find((k) => !fields.includes(k));
      if (!keys.length || bad || keys.includes("color") && keys.includes("look")) throw new Error("Invalid edit at " + path + ": " + (bad ?? "use one of color or look"));
      if (keys.includes("shift") && (!K.isPlain(o.shift) || !Object.values(o.shift).every(Number.isFinite))) throw new Error(path + ": shift expects directions in meters");
      if (keys.includes("spin") && !Number.isFinite(o.spin) || keys.includes("scale") && !(Number.isFinite(o.scale) && o.scale > 0)) throw new Error(path + ": expected spin in degrees and positive scale");
      if (keys.includes("set")) {
        const b = K.core(p).born;
        if (!K.isPlain(o.set) || !Object.keys(o.set).length || !b || !["ball", "box", "cyl", "cone", "torus", "lathe", "plate", "limb", "tube", "rod", "ribbon"].includes(b.title) || p.kind === "mesh" || p.kind === "csg") throw new Error("Unsupported dimension edit at " + path);
        for (const k of Object.keys(o.set)) if (![K.first[b.title], ...b.own, "round", "segs", "crease"].includes(k) || k === "over" || k === "section") throw new Error(path + ": unsupported dimension " + k);
      }
      if (keys.includes("color") && !(/^#[0-9a-f]{6}$/i.test(String(o.color)) || Array.isArray(o.color) && o.color.length === 3 && o.color.every(Number.isFinite))) throw new Error(path + ": color expects #rrggbb or [r,g,b]");
      if (keys.includes("look") && !K.skin(o.look)) throw new Error(path + ": look expects numeric material settings");
      if (keys.some((k) => ["shift", "spin", "set", "scale"].includes(k))) p.open("edit " + path);
      return { p, delta, path, keys };
    });
    for (const { p, delta: o } of targets) {
      if (o.set) p.set(o.set);
      if (o.look) p.look(o.look);
      if (o.color !== undefined) p.adjust({ color: o.color });
      if (o.scale !== undefined) p.grow(o.scale);
      if (o.spin !== undefined) {
        K.touch(p.parent);
        const degrees = o.spin;
        p.nudges.push(Object.assign((f) => ({ ...f, m: f.m.map((v) => V.turn(v, K.Y, degrees)) }), { data: { spin: degrees } }));
      }
      if (o.shift) p.shift(o.shift);
    }
    engine.call("__unit", { op: "edited", edits: targets.map(({ path, keys }) => ({ path, fields: keys })) });
  };
  if (engine.call("__asked", null).plain) K.shading = false;
  const down = (p) => (p.whole ? [p] : p.kids.length && p.kind === "group" ? p.kids.flatMap(down) : [p]);
  const every = (p, top = p) => [p, ...(p !== top && K.sealed(p) ? [] : p.kids.flatMap((k) => every(k, top)))];
  K.unit = (p) => {
    let top = p;
    for (let q = p; q; q = q.parent) {
      if (q.unit || q.frozen) return q;
      top = q;
    }
    return top;
  };
  K.alone = (p, fn) => {
    const was = K.turnCount;
    K.turnCount = 1;
    try {
      return fn();
    } finally {
      K.turnCount = was;
    }
  };

  const free = (p) => {
    for (let q = p.parent; q; q = q.parent) if (q.kind !== "group") return false;
    return true;
  };
  const many = (p) => p.kind === "group" && p.kids.some((k) => k.kind === "group" || p.kids.length > 2);
  const apart = engine.call("__asked", null).apart === true;
  const safe = (p) => {
    if (K.sealed(p)) return true;
    if (p.stock || p.sim || p.scan || p.redo?.[2] || ["mesh.plane", "mesh.text"].includes(p.redo?.[0])) return false;
    return p.kind !== "mesh" || !!p.redo;
  };
  const fit = (p) => !apart && (p.unit || p.frozen || p.twin && p.kind === "group" || K.crowded && !K.home && many(p)) && !p.hidden && free(p) && (K.fixed(p) ? !p.ids : every(p).every((q) => safe(q) && !q.ids && (q === p || !K.stirs(q, p))));
  const tell = (u, cutting = false) => {
    const mats = new Set(), objs = [];
    let mono = cutting;
    const dress = (name) => {
      mats.add(name);
      return name;
    };
    const one = (p, f) => {
      if (p !== u || p.kind !== "csg") p.local();
      const key = p === u ? undefined : p.key;
      if (!cutting && K.fixed(p)) {
        Object.keys(K.sizes(p)).forEach(dress);
        return { key, seal: p.seal.key, slight: p.slight, game: p.game, f: p === u ? 0 : [f.m, f.t, f.s, f.flip], n: p === u ? "" : p.name };
      }
      const { mat, over, path, ...opts } = p.opts, { box, id, ...spec } = p.spec;
      if (p.kind === "mesh") {
        mono = false;
        if (!p.redo) objs.push(id);
      }
      for (const step of p.spec.steps ?? []) {
        if (step.skin) dress(K.paint(step.skin));
        if (step.how?.skin) dress(step.how.skin);
        if (step.skin || step.how?.skin || step.blend || K.work[step.op]) mono = false;
      }
      if (K.organic(p)) mono = false;
      const m = p.kids.length ? undefined : dress(K.matOf(p));
      if (m !== undefined && p.redo?.[1].cut !== undefined) dress(K.cutOf(p, m));
      return {
        k: p.kind, n: p === u ? "" : p.name, s: spec, o: opts, z: p.stretch, f: [f.m, f.t, f.s, f.flip], b: p.soft, g: p.redo, w: p.own && p.scan ? id : p.own, h: p !== u && !!p.how, l: p.husk, j: K.hinged(p) ? K.jointed(p).map(({ mine, base, ...j }) => j) : p.game,
        m, key, frozen: p.frozen, hidden: p.hidden, lay: m !== undefined ? K.layOf(p) : undefined, twin: !!p.twin,
        p: p.path ? p.path() : undefined,
        u: p.unit && [p.unit.id, p.unit.error, p.unit.game, K.bindingHash(p.unit)],
        y: p.slight,
        c: p.kids.map((k) => one(k, Fr.then(f, k.local()))),
      };
    };
    const d = one(u, Fr.ID), names = [...mats];
    const tint = mono && names.length === 1 && !K.grained(names[0]) && !K.pictured(names[0]) ? names[0] : undefined;
    const erase = (n) => { delete n.m; n.c.forEach(erase); };
    if (tint) erase(d);
    const looks = tint ? "mono" : names.map((m) => [m, K.grained(m), K.fitted(m), K.footAt(m), K.runs(m), K.pictured(m), K.speckled(m), K.specOf(m)]);
    const core = toArgs([d, looks, K.detail, K.facets]);
    return { core, tint, desc: core + toArgs([K.shading !== false, !!K.live, !!K.feeling, K.gaming(), K.moves(u)]), mats: names, objs };
  };
  K.tagsOf = (p) => {
    const out = [];
    for (const [q, n] of K.rels(p)) if (q.kind !== "group" || q.tags) for (const [ref, rel] of q.tags ?? (q.refs ?? []).map((r) => [r, ""])) out.push([ref, [n, rel].filter(Boolean).join(".")]);
    return out;
  };

  K.leaf = (p) => p.kind !== "group" || !!p.whole && K.sealed(p);

  let depth = 0;
  K.raise = (p, end) => {
    const keep = p.world, was = K.home, h = K.hands;
    p.world = () => Fr.ID;
    K.home = { top: p, tag: "_" + (K.sealed(p) ? p.seal.key.slice(0, 10) : "u" + ++depth) + "." };
    try {
      return K.scope(() => K.alone(p, () => {
        if (K.tracing && p.kind === "group" && paths.has(p) && K.sealed(p)) index(p.kids, paths.get(p) + ".");
        const singles = K.wholes(p.kids);
        h.twins(down(p).filter((q) => !q.ids));
        const ids = [...new Set(h.build(p))];
        return end({ ids, singles, tags: K.tagsOf(p) });
      }));
    } finally {
      p.world = keep;
      if (K.sealed(p)) every(p).slice(1).forEach((q) => Object.assign(q, { ids: null, gone: undefined, whole: undefined, shared: undefined, refs: undefined, tags: undefined, gear: undefined }));
      K.home = was;
      depth = was ? depth : 0;
    }
  };
  const thin = (l) => { const s = [...new Set(l.filter((q) => q.slight).flatMap((q) => q.ids ?? []))]; return s.length ? { skip: s } : {}; };
  const make = (p, key) => K.raise(p, ({ ids, singles, tags }) => {
    const l = every(p), skip = thin(l), own = [...new Set(down(p).filter((q) => !q.whole).flatMap((q) => q.ids))];
    if (!K.feeling) K.courses(down(p).filter((q) => !q.whole));
    if (K.shading !== false && !K.live && own.length) K.shade({ ids: own, among: ids, slack: K.slackOf(p), ...skip });
    if (K.shading !== false && singles.length && !K.gaming()) engine.call("stage.contact", { units: singles, among: ids, ...skip });
    const names = ids.map((id) => {
      const k = l.findIndex((q) => q.kind === "mesh" && !q.own && q.spec.id === id);
      return k < 0 ? id.slice(K.home.tag.length) : "=" + k;
    });
    const at = new Map(ids.map((id, i) => [id, i])), ref = ([id, ...r]) => [at.get(id), ...r];
    const map = { each: K.fixed(p) ? [] : l.map((q) => [(q.ids ?? []).map((id) => at.get(id)), (q.refs ?? []).map(ref)]), tags: tags.filter(([r]) => at.has(r[0])).map(([r, rel]) => [...ref(r), rel]) };
    if (K.gaming()) {
      const gear = K.gearOf(p, tags), part = (id) => at.get(id);
      gear.solids.forEach((s) => { s.id = part(s.id); });
      gear.joints.forEach((j) => { [j.ids, j.with] = [j.ids.map(part), part(j.with)]; });
      Object.assign(map, { gear, note: K.noteOf(p) });
    }
    return engine.call("__unit", { op: "keep", key, ids, names, map: JSON.stringify(map) });
  });
  const loose = (p) => (K.fixed(p) ? [] : every(p).filter((q) => q.kind === "mesh" && !q.own).map((q) => q.spec.id));
  const settle = (p, map, ids, names, at, nth) => {
    const shared = at !== undefined;
    const ref = ([i, s, c, n]) => (!shared ? [ids[i], s, c, n] : at[i][1] ? [at[i][0], names[i] + s.replace(/^@+/, ""), c + n, nth] : [at[i][0], s, c, nth * at[i][2] + n]);
    p.tags = map.tags.map((t) => [ref(t), t[4]]);
    if (map.gear && !shared) p.gear = { acts: map.gear.acts, solids: map.gear.solids.map((s) => ({ ...s, id: ids[s.id] })), joints: map.gear.joints.map((j) => ({ ...j, ids: j.ids.map((i) => ids[i]), with: ids[j.with] })) };
    if (K.fixed(p)) return Object.assign(p, { ids, whole: true, shared: shared || undefined });
    every(p).forEach((q, k) => {
      const [own, refs] = map.each[k];
      Object.assign(q, { ids: !own.length ? null : shared ? ids : own.map((i) => ids[i]), whole: true, shared: shared || undefined, refs: refs.map(ref) });
    });
    return p;
  };
  const lay = ({ list: l, t }) => {
    const h = K.hands, found = engine.call("__unit", { op: "find", id: l[0].unit?.id ?? l[0].name, ...t, ...K.traceOf(l[0], K.tracing && !K.feeling ? l[0].local() : undefined, l), frozen: !!l[0].frozen || K.fixed(l[0]) });
    const { key, names, map: raw } = found.names ? found : make(l[0], found.key), map = JSON.parse(raw);
    if (K.fixed(l[0]) && K.shading !== false && l[0].seal.unit !== key) {
      l[0].seal.query = t.desc;
      l[0].seal.unit = key;
      K.dirty(l[0].seal);
    }
    const one = l.length < 2 || K.moves(l[0]) || map.gear?.joints.length > 0 || K.gaming() && new Set(l.map(K.movers())).size > 1, out = [];
    const put = (more) => engine.call("__unit", { op: "put", key, ...more });
    const note = (p, ids) => {
      const n = p.unit || map.note ? { ...map.note, ...(p.unit ? K.noteOf({ unit: { ...p.unit, error: undefined, game: undefined }, kind: "" }) : {}), ...p.unit?.game } : null;
      if (n) K.bindNote(n, one || l.every((q) => K.bindingHash(q.unit) === K.bindingHash(p.unit)) ? p.unit : undefined);
      if (n && ids.length && !K.home) engine.call("stage.note", { id: ids[0], note: { ...n, ids: ids.length > 1 ? ids : undefined } });
    };
    for (const p of one ? l : []) {
      const full = h.nameOf(p), own = K.fixed(p) ? [] : every(p), root = names.some((n) => n[0] === "@") && K.unique(full);
      const ids = put({ drop: loose(p), names: names.map((n) => (n[0] === "=" ? own[n.slice(1)].spec.id : n[0] === "@" ? root + n.slice(1) : K.unique(full + (full ? "." : "") + n))), list: [Fr.placed(p.world())] }).ids;
      settle(p, map, ids, names);
      note(p, ids);
      out.push(ids);
    }
    if (!one) {
      const { ids, at } = put({ id: K.unique(h.nameOf(l[0]) || l[0].name), drop: l.flatMap(loose), list: l.map((p) => Fr.placed(p.world())) });
      l.forEach((p, i) => settle(p, map, ids, names, at, i));
      note(l[0], ids);
    }
    return out;
  };
  K.tell = tell;
  K.wholes = (roots) => {
    const by = new Map();
    const seek = (p) => {
      if (fit(p)) {
        const d = tell(p);
        const key = JSON.stringify([d.desc, d.objs.length ? engine.call("__marks", d.objs) : 0]);
        if (!by.has(key)) by.set(key, { list: [], t: d });
        by.get(key).list.push(p);
      } else if (!p.hidden && !p.ids) {
        if (K.tracing && (p.frozen || p.unit)) {
          const reason = apart ? "apart" : !free(p) ? "operand" : every(p).some((q) => !safe(q)) ? "external-or-stateful" : "moving-or-built";
          engine.call("__unit", { op: "bypass", reason, ...K.traceOf(p) });
        }
        if (p.kind === "group") p.kids.forEach(seek);
      }
    };
    roots.forEach(seek);
    return [...by.values()].flatMap(lay);
  };

  K.finish = (roots, singles) => {
    const game = K.gaming();
    const ids = [...new Set(roots.flatMap(down).filter((q) => !q.whole && !q.scan).flatMap((q) => q.ids ?? []))];
    if (!K.feeling) roots.forEach((p) => K.courses(down(p).filter((q) => !q.whole && !q.scan)));
    if (K.shading !== false && !K.live) {
      const skip = thin(roots.flatMap((p) => p.whole && K.sealed(p) ? [p] : every(p)));
      if (ids.length) K.shade({ ids, sparse: true, among: game ? ids : undefined, ...skip });
      if (singles.length && !game) engine.call("stage.contact", { units: singles, ...skip });
    }
    K.joints = [];
    if (game) K.gears(K.roots());
    const tell = (p) => {
      if (p.whole) return;
      const n = p.unit || !p.parent ? K.noteOf(p) : null, own = [...new Set(down(p).flatMap((q) => q.ids ?? []))];
      if (n) K.bindNote(n, p.unit);
      if (n && own.length) engine.call("stage.note", { id: own[0], note: { ...n, ids: own.length > 1 ? own : undefined } });
      if (p.kind === "group") p.kids.forEach(tell);
    };
    roots.forEach(tell);
  };
})();

"use strict";
(() => {
  const { V, Fr, X, Y, Z } = K;
  const neg = (v) => V.mul(v, -1);
  const SHAPE = { ball: "sphere", box: "box", cylinder: "cylinder", csg: "mesh" };
  const six = (x) => Math.round(x * 1e5) / 1e5;
  const acts = (q) => q.game && (q.game.hinge || q.game.rail || q.game.collide !== undefined);
  const deep = (p) => (p.kind === "group" ? [p, ...p.kids.flatMap(deep)] : [p]);
  const down = (p) => (p.kids.length && p.kind === "group" ? p.kids.flatMap(down) : [p]);
  const flat = (f) => f.m.every((c) => c.filter((x) => Math.abs(x) > 1e-4).length === 1);

  const collider = (p, root) => {
    const own = p.game?.collide;
    if (own === false) return null;
    const { at, rot } = Fr.placed(p.seen(root)), size = p.extent, mid = Fr.point(p.seen(root), p.mid);
    const shape = typeof own === "string" ? own : SHAPE[p.kind] ?? "hull";
    return { shape, at: (p.mid.some((x) => Math.abs(x) > 1e-9) ? mid : at).map(six), rot: rot.map(six), size: size.map(six) };
  };
  const localJoint = (p, what) => {
    const { side } = p.game[what], slide = what === "rail";
    const d = K.WORDS[side];
    const at = slide ? p.mid : V.add(V.add(V.flat(V.flat(p.mid, d), Z), V.mul(d, p.sup(d))), V.mul(Z, p.sup(Z)));
    const axis = slide ? d : { left: Y, right: neg(Y), top: neg(X), bottom: X }[side];
    return { at, axis, slide };
  };
  K.jointFrame = (p, f, value) => {
    for (let q = p; q; q = q.parent) {
      if (q.flip || q.held || q.guest || q.mated) throw new Error(K.say(p) + ": initial joint positions cannot be set on mirrored, assembled or borrowed parts");
    }
    if (!value) return f;
    if (p.game.rail) return Fr.then(f, { ...Fr.ID, t: V.mul(K.WORDS[p.game.rail.side], value) });
    const { at, axis } = localJoint(p, "hinge");
    const m = Fr.ID.m.map((c) => V.turn(c, axis, value));
    return Fr.then(f, { ...Fr.ID, m, t: V.sub(at, Fr.app(m, at)) });
  };
  const turn = (p, root, what) => {
    const joint = p.game[what], f = p.seen(root), { at, axis, slide } = localJoint(p, what);
    const range = joint.value === undefined ? joint.range : joint.range.map((x) => x - joint.value);
    return { of: p.name, at: Fr.point(f, at).map(six), axis: V.norm(Fr.dir(f, axis)).map(six), range: slide ? range.map((x) => six(x * f.s)) : range, slide: slide || undefined };
  };
  const turns = (l) => l.flatMap((q) => ["hinge", "rail"].filter((w) => q.game?.[w]).map((w) => [q, w]));
  K.describeJoints = (p, pathOf, children) => {
    const joints = [];
    let jointCount = 0, jointsDeferred = false;
    const collect = (q) => {
      if (!q.game) return;
      for (const [, kind] of turns([q])) {
        jointCount++;
        if (joints.length >= 32) continue;
        const { side, range, value } = q.game[kind];
        joints.push({ path: pathOf(q) ?? null, kind, side, range: [range[0], range[1]], ...(value !== undefined && { value }), unit: kind === "rail" ? "m" : "deg", space: "local" });
      }
    };
    for (let q = p; q; q = q.parent) collect(q);
    const pending = [p];
    while (pending.length) {
      const q = pending.pop();
      if (q !== p) collect(q);
      if (q.kind !== "group") continue;
      const kids = children(q);
      if (!kids) jointsDeferred = true;
      else for (let i = kids.length - 1; i >= 0; i--) pending.push(kids[i]);
    }
    return { joints, jointCount, jointsDeferred };
  };
  const mated = (l, root) => l.filter(K.hinged).flatMap((q) => { const f = q.seen(root); return K.jointed(q).map((j) => ({ ...j, asm: q, at: Fr.point(f, j.at).map(six), axis: V.norm(Fr.dir(f, j.axis)).map(six), range: j.slide ? j.range.map((x) => six(x * f.s)) : j.range.map(six) })); });
  const riding = (p, on) => {
    for (let q = K.carrier(p), i = 0; q && i < 64; q = K.carrier(q), i++) if (q === on) return true;
    return false;
  };
  const has = (p) => !!p.game || (K.sealed(p) ? p.seal.game : K.hinged(p) || p.kind === "group" && p.kids.some(has));
  K.games = has;
  K.gaming = () => K.all.some((p) => p.game || p.unit?.game || (K.sealed(p) ? p.seal.game : K.hinged(p)));

  K.bindNote = (note, unit) => {
    const hash = K.bindingHash(unit);
    if (hash) note.bindingHash = hash;
    else delete note.bindingHash;
  };
  K.noteOf = (p) => {
    const wants = p.unit?.game || p.unit?.error || has(p);
    if (!p.unit && !wants) return null;
    const out = {};
    if (p.unit) Object.assign(out, { part: p.unit.id, params: p.unit.params, hash: K.short(JSON.stringify([p.unit.id, p.unit.src, p.unit.params, p.unit.game])) }, p.unit.game);
    if (wants) {
      const l = deep(p), h = turns(l).map(([q, w]) => ({ ...turn(q, p, w), rides: l.filter((x) => x !== q && riding(x, q)).map((x) => x.name) })).concat(mated(l, p).map(({ name, mine, base, asm, ...j }) => ({ of: name, ...j, rides: mine.map((x) => x.name) })));
      out.colliders = down(p).map((q) => collider(q, p)).filter(Boolean);
      if (h.length) out.axes = h;
    }
    return JSON.parse(JSON.stringify(out));
  };

  K.gearOf = (p, tags) => {
    const ids = new Map(), names = K.rels(p), l = deep(p);
    for (const [[id], rel] of tags) ids.set(rel, [...(ids.get(rel) ?? []), id]);
    const own = (q) => (names.has(q) && ids.has(names.get(q)) ? ids.get(names.get(q)) : q.kind === "group" ? q.kids.flatMap(own) : []), called = (q) => (names.has(q) ? [names.get(q)] : q.kids.flatMap(called));
    const solids = l.filter((q) => q.kind !== "group" && q.game?.collide !== false && own(q).length).map((q) => ({ id: own(q)[0], own: typeof q.game?.collide === "string" ? q.game.collide : undefined, kind: q.kind, m: q.seen(p).m }));
    const joints = turns(l).map(([q, w]) => {
      const crew = [q, ...l.filter((x) => riding(x, q))], mine = new Set(crew.flatMap(own)), base = [K.carrier(q), ...l].find((x) => x && own(x).length && !own(x).some((id) => mine.has(id)));
      return { ...turn(q, p, w), ids: [...mine], with: base && own(base)[0], who: called(q)[0], names: [...new Set(crew.flatMap(called))] };
    });
    joints.push(...mated(l, p).map(({ name, mine, base, asm, ...j }) => ({ ...j, of: name, ids: [...new Set(mine.flatMap(own))], with: base.flatMap(own)[0], who: [names.get(asm), name].filter(Boolean).join("."), names: [...new Set(mine.flatMap(called))], asm: names.get(asm) ?? "" })));
    return { solids, joints, acts: l.some(acts) || joints.length > 0 };
  };
  const join = (p, n) => [K.label(p), n].filter(Boolean).join(".");
  K.placedGear = (p) => {
    const f = p.world(), g = p.gear;
    return {
      acts: g.acts,
      solids: g.solids.map(({ id, own, kind, m }) => {
        const w = Fr.then(f, { ...Fr.ID, m });
        return { id, shape: own ?? (kind === "ball" || kind === "csg" || flat(w) && (kind !== "cylinder" || Math.abs(w.m[1][1]) > 0.99) ? SHAPE[kind] : undefined) ?? "hull" };
      }),
      joints: g.joints.map((j) => ({ ...j, who: join(p, j.who), names: j.names.map((n) => join(p, n)), asm: j.asm === undefined ? undefined : join(p, j.asm), at: Fr.point(f, j.at).map(six), axis: V.norm(Fr.dir(f, j.axis)).map(six), range: j.slide ? j.range.map((x) => six(x * f.s)) : j.range })),
    };
  };
  const climb = function* (p) {
    for (let q = p, i = 0; q && i < 64; q = K.carrier(q), i++) yield q;
  };
  K.movers = () => {
    const seen = new Map(), crews = new Map(), id = (p) => (seen.has(p) || seen.set(p, seen.size), seen.get(p));
    return (p) => {
      for (const q of climb(p)) {
        if (q === K.home?.top) break;
        if (turns([q]).length) return "p" + id(q);
        const asm = q.parent;
        if (!asm || !K.hinged(asm)) continue;
        if (!crews.has(asm)) crews.set(asm, K.jointed(asm).map((j) => new Set(j.mine)));
        const on = crews.get(asm).flatMap((s, i) => (s.has(q) ? [i] : []));
        if (on.length) return "a" + id(asm) + ":" + on;
      }
      return "";
    };
  };
  const built = (p) => {
    const down = (q) => (q.ids?.length ? q.ids : q.kids.flatMap(down));
    for (let top = p; top; top = top.parent) if (top.ids?.length) {
      if (top === p) return p.ids;
      const rel = K.rels(top).get(p), own = (top.tags ?? []).filter(([, n]) => rel && (n === rel || n.startsWith(rel + "."))).map(([[id]]) => id);
      return own.length ? own : top.ids;
    }
    return down(p);
  };
  const across = (moving) => {
    const crew = new Map(moving.map(([q]) => [q, []]));
    if (crew.size) for (const x of K.all) if (!x.hidden) for (const q of climb(x)) if (q !== x) crew.get(q)?.push(x);
    return moving.map(([q, j]) => {
      const ids = new Set([...j.ids, ...crew.get(q).flatMap(built)]);
      const host = (p) => (p.base ? built(p.base).find((id) => !ids.has(id)) : undefined), above = (p) => p && (host(p) ?? above(p.parent));
      return Object.assign(j, { ids: [...ids], with: host(q) ?? j.with ?? above(q.parent), names: [...new Set([...j.names, ...crew.get(q).map(K.label).filter(Boolean)])] });
    });
  };
  K.joints = [];
  K.gears = (roots) => {
    const all = roots.map((r) => {
      const laid = [], loose = [];
      const seek = (p) => {
        if (p.whole) { if (p.gear && !p.shared) laid.push(p); }
        else if (p.kind === "group") {
          if (turns([p]).length || K.hinged(p)) loose.push(p);
          p.kids.forEach(seek);
        } else loose.push(p);
      };
      seek(r);
      if (!loose.length) return laid.map((p) => [p, K.placedGear(p)]);
      const tags = K.tagsOf(r), g = K.gearOf(r, tags);
      r.gear = g;
      return [[r, K.placedGear(r)]];
    });
    const moving = all.flat().flatMap(([p, g]) => turns(K.sealed(p) ? [p] : deep(p)).map(([q], i) => [q, g.joints[i]]).filter(([, j]) => j));
    const used = new Set(across(moving).flatMap((j) => [...j.ids, j.with]));
    const kept = all.filter((l) => l.some(([, g]) => g.acts || g.solids.some((s) => used.has(s.id)))).flat().map(([, g]) => g);
    const solids = kept.flatMap((g) => g.solids), joints = kept.flatMap((g) => g.joints);
    if (solids.length || joints.length) engine.call("stage.gear", { joints: joints.map(({ who, names, asm, led, ...j }) => j).sort((a, b) => a.ids.length - b.ids.length), solids });
    K.joints = joints;
  };
})();

"use strict";
(() => {
  const { V, Fr, Piece } = K;
  const HELD = ["kids", "stood", "spec", "opts", "spots", "path", "soft", "mated", "born", "redo", "raw", "pinned", "zones"];
  const kept = new Map(), fresh = new Set();
  K.watching = [];
  K.epoch = 0;
  K.sealed = (p) => p.seal !== undefined && !p.touched;
  K.touch = (p) => {
    K.epoch++;
    for (let q = p; q; q = q.parent) [q.touched, q.stamp, q.slack] = [true, (q.stamp ?? 0) + 1, undefined];
  };
  K.under = (p) => {
    let top = null;
    for (let q = p.parent; q; q = q.parent) if (K.sealed(q)) top = q;
    return top;
  };
  K.dirty = (r) => fresh.add(r);
  K.stow = () => {
    for (const { key, ...r } of fresh) engine.call("__unit", { op: "seal", key, data: JSON.stringify(r) });
    fresh.clear();
  };

  const inner = (p) => (p.kind === "group" && (p.husk || p.name === "pair") ? p.kids.flatMap(inner) : [p]);
  K.inner = inner;
  K.named = (kids) => {
    const flat = kids.flatMap(inner).filter((p) => !p.hidden), many = new Map(), at = new Map(), fixed = new Set(), clean = (p) => p.name.replace(/[.#|]/g, "_");
    for (const p of flat) {
      if (p.key === undefined) many.set(clean(p), (many.get(clean(p)) ?? 0) + 1);
      else if (fixed.has(clean(p) + "#" + p.key)) throw new Error(K.say(p) + " key “" + p.key + "” is used twice in the same group. Keys are stable identifiers and must differ for same-named siblings");
      else fixed.add(clean(p) + "#" + p.key);
    }
    return flat.map((p) => {
      if (p.key !== undefined) return [p, clean(p) + "#" + p.key];
      const n = clean(p);
      let k = (at.get(n) ?? 0) + 1;
      while (fixed.has(n + "#" + k)) k++;
      at.set(n, k);
      return [p, many.get(n) > 1 ? n + "#" + k : n];
    });
  };
  const rels = (top) => {
    const out = new Map([[top, ""]]);
    const walk = (p, head) => {
      if (p.kind === "group") for (const [q, n] of K.named(p.kids)) {
        out.set(q, head + n);
        if (!K.sealed(q) || q.seal.game) walk(q, head + n + ".");
      }
    };
    walk(top, "");
    return out;
  };
  K.rels = rels;

  const tidy = (v, seen = new Set()) => {
    if (v === undefined) return ["undefined"];
    if (v === null || ["string", "boolean"].includes(typeof v) || Number.isFinite(v)) return v;
    if (typeof v !== "object" || seen.has(v)) throw null;
    seen.add(v);
    if (Array.isArray(v)) {
      if (Object.keys(v).length !== v.length) throw null;
      return ["list", v.map((x) => tidy(x, seen))];
    }
    if (!K.record(v) || Object.getOwnPropertySymbols(v).length) throw null;
    if (typeof v.mat === "string" && v.spec && typeof v.with === "function") return ["look", v.mat, tidy(v.spec, seen)];
    return ["object", Object.getOwnPropertyNames(v).map((k) => {
      const d = Object.getOwnPropertyDescriptor(v, k);
      if (!d.enumerable || !Object.hasOwn(d, "value")) throw null;
      return [k, tidy(d.value, seen)];
    })];
  };
  const same = ([spec, over, id, own]) => (own ? K.assetOf(own, spec) : K.surface(spec, over ?? undefined).mat) === id;
  let bypass = false;
  K.seal = (unit, run, dynamic = false) => {
    if (bypass || dynamic || K.allVars || !unit.src) {
      for (const rec of K.watching) rec.dynamic = true;
      const was = bypass;
      bypass = true;
      try {
        return named(run(), unit);
      } finally {
        bypass = was;
      }
    }
    let desc;
    try {
      desc = toArgs([unit.id, unit.src, unit.error, tidy(unit.params), unit.context, K.detail, K.facets]);
    } catch (e) {
      if (e !== null) throw e;
      for (const w of K.watching) w.dynamic = true;
      return named(run(), unit);
    }
    let r = kept.get(desc);
    if (!r) {
      const { key, data } = engine.call("__unit", { op: "open", desc });
      kept.set(desc, r = { ...(data ? JSON.parse(data) : { tab: {} }), key });
    }
    if (r.ok === undefined) return watch(unit, r, run);
    if (r.ok && r.mats.every(same)) return shut(unit, r, run);
    for (const w of K.watching) w.dynamic = true;
    return named(run(), unit);
  };
  const named = (p, unit) => {
    if (p instanceof Piece) p.unit = unit;
    return p;
  };
  K.again = (p) => shut(p.unit, p.seal, p.run);
  const shut = (unit, r, run) => {
    const p = K.make(r.name, r.kind, {}, {});
    HELD.forEach((k) => Object.defineProperty(p, k, { configurable: true, enumerable: true, get: () => { open(p, run); return p[k]; }, set: (v) => { open(p, run); p[k] = v; } }));
    return Object.assign(p, { unit, seal: r, run, key: r.identity, own: r.own, asis: r.asis, slight: r.slight, locked: r.locked, afloat: r.afloat, through: r.through, crew: r.crew, tagged: r.tagged });
  };
  const open = (p, run) => {
    HELD.forEach((k) => delete p[k]);
    const links = K.links.length, q = run();
    K.all.splice(K.all.indexOf(q), 1);
    p.wires = K.links.splice(links).map((l) => l.map((x) => (x === q ? p : x)));
    HELD.forEach((k) => { p[k] = q[k]; });
    p.kids.forEach((k) => { k.parent = p; });
    for (const s of Object.values(p.spots ?? {})) if (s.piece === q) s.piece = p;
  };
  K.zoned = (f, z, who) => { const g = Fr.then(f, { ...Fr.ID, m: z.m, t: z.t }); return { ...z, who, m: g.m, t: g.t, size: V.mul(z.size, g.s) }; };
  const plain = (p) => !p.how && !p.nudges.length && p.size === 1 && !p.flip && p.stretch.every((k) => k === 1) && !p.husk && !p.game && !p.parent;
  const watch = (unit, r, run) => {
    const rec = { mats: new Map(), bad: false }, asked = K.asked.size, links = K.links.length, from = K.all.length;
    K.watching.push(rec);
    let p;
    try {
      p = run();
    } finally {
      K.watching.pop();
    }
    if (!(p instanceof Piece)) {
      for (const w of K.watching) w.dynamic = true;
      return p;
    }
    p.unit = unit;
    if (rec.dynamic) return p;
    const own = K.all.slice(from), wires = K.links.slice(links), mine = new Set(own);
    const safe = (q) => {
      if (q !== p && !q.parent && !q.hidden) return false;
      if (q.stock || q.sim || q.freed || q.clicks || K.stirs(q, null)) return false;
      if (K.sealed(q)) return true;
      return q.kind !== "mesh" || q.own && !q.scan && ["mesh.raw", "mesh.sweep", "mesh.loft"].includes(q.redo?.[0]) && !q.redo[2];
    };
    r.ok = !rec.bad && !K.allVars && K.asked.size === asked && mine.has(p) && plain(p) && own.every(safe) && wires.every((l) => l.every((x) => mine.has(x)));
    if (!r.ok) {
      for (const w of K.watching) w.dynamic = true;
      K.dirty(r);
      return p;
    }
    const at = rels(p), rel = (q) => { for (let x = q; x; x = x.parent) if (at.has(x)) return at.get(x); };
    Object.assign(r, { name: p.name, identity: p.key, own: p.own, asis: p.asis, slight: p.slight, locked: p.locked, kind: p.kind, afloat: p.afloat, through: p.through, crew: p.crew, tagged: p.tagged, mats: [...rec.mats].map(([id, m]) => [m[0], m[1], id, m[2]]) });
    r.game = own.some((q) => q !== p && (q.game || K.sealed(q) && q.seal.game)) || own.some((q) => !K.sealed(q) && K.hinged(q));
    if (!p.stood && p.kind !== "group" && p.kind !== "csg") r.drawn = !!(p.asis || p.path || p.kind === "lathe" || p.kind === "extrude" || p.kids.length);
    if (p.stood) r.rest = K.glance(() => p.stood.local());
    r.links = wires.map((l) => l.map(rel)).filter(([a, b]) => a && b && a !== b);
    for (const k of ["afloat", "through", "crew"]) r[k + "s"] = own.filter((q) => q !== p && q[k]).map(rel).filter(Boolean);
    r.zones = own.filter((q) => !K.sealed(q) && q.zones).flatMap((q) => q.zones.map((z) => K.zoned(q.seen(p), z, rel(q))));
    for (const q of own) if (q !== p && K.sealed(q)) {
      const head = rel(q);
      for (const k of ["afloats", "throughs", "crews"]) r[k].push(...q.seal[k].map((n) => head + "." + n));
      r.zones.push(...(q.seal.zones ?? []).map((z) => K.zoned(q.seen(p), z, [head, z.who].filter(Boolean).join("."))));
      r.links.push(...q.seal.links.map((l) => l.map((n) => head + "." + n)));
    }
    K.links.length = links;
    p.wires = wires;
    p.touched = false;
    [p.seal, p.run] = [r, run];
    K.dirty(r);
    return p;
  };

  K.sizes = (p) => {
    const r = p.seal;
    if (r.sizes) return r.sizes;
    const out = Object.create(null);
    const seek = (q) => {
      if (q !== p && K.sealed(q)) {
        const s = q.seen(p).s;
        for (const [m, x] of Object.entries(K.sizes(q))) out[m] = Math.max(out[m] ?? 0, x * s);
        if (q.seal.loose && !dressed(q)) r.loose = true;
        return;
      }
      if (q.kids.length && q.kind === "group") return q.kids.forEach(seek);
      if (!K.ends(q).every(dressed)) r.loose = true;
      for (const m of K.matsOf(q)) out[m] = Math.max(out[m] ?? 0, Math.max(...K.guessed(() => q.extent)) * (q === p ? 1 : q.seen(p).s));
    };
    const dressed = (q) => K.wornBy(q, p) != null;
    seek(p);
    for (const m of Object.keys(out)) if (K.selfOf(m) && !r.mats.some((x) => x[2] === m)) r.mats.push([...K.selfOf(m), m]);
    r.sizes = out;
    K.dirty(r);
    return out;
  };
  K.fixed = (p) => {
    if (!K.sealed(p)) return false;
    if (!p.seal.sizes || p.seal.loose) for (let q = p.parent; q; q = q.parent) if (q.opts.mat !== undefined) return false;
    K.sizes(p);
    return true;
  };
  const stand = (p) => {
    const r = p.seal;
    if (!r.rep) {
      Object.defineProperty(r, "rep", { value: K.again(p), enumerable: false });
      K.all.splice(K.all.indexOf(r.rep), 1);
      r.rep.standin = true;
    }
    return r.rep;
  };
  K.tab = (p, kind, ask, fn) => {
    if (!K.sealed(p) || p.stretch.some((k) => k !== 1)) return fn(p);
    const t = p.seal.tab, key = kind + JSON.stringify(ask);
    if (Object.hasOwn(t, key)) return t[key];
    const v = fn(stand(p));
    if (Object.keys(t).length < 400) {
      t[key] = v;
      K.dirty(p.seal);
    }
    return v;
  };
})();

"use strict";
(() => {
  const { V, Fr, Piece } = K;
  const SAY = { union: "union", subtract: "subtraction", intersect: "intersection" }, OWN = ["round", "chamfer", "skin", "keep", "spots"], MELT = ["blend", "cell", "relax", "crease"], MAKE = ["mat", "float", "through", "noise", "grain"];
  const BODY = ["kind", "spec", "opts", "stretch", "kids", "path", "raw", "pinned", "born", "redo", "own", "scan", "taken", "soft", "drawn", "husk"];
  const plain = (x) => !!x && K.record(x) && !x.each;
  const costs = new WeakMap(), temps = K.temps = [], WORK = K.work = {}, called = (op) => SAY[op] ?? WORK[op].say;
  let count = 0;
  const hush = (fn) => {
    const was = K.quiet;
    K.quiet = true;
    try {
      return fn();
    } finally {
      K.quiet = was;
    }
  };
  const call = (n, a) => API.forge.call(n, Object.fromEntries(Object.entries(a).filter(([, v]) => v !== undefined)));
  const start = (p, n) => p.spec.steps.slice(0, n).reduce((s, x) => s + x.n, 1);

  const stirs = (p) => p.busy || !K.sealed(p) && p.kids.some(stirs);
  const made = (p, more, parent) => Object.defineProperty(Object.assign(Object.create(Piece.prototype), p, { busy: false, bared: null, was: null, slack: undefined }, more), "parent", { get: parent, set() {} });
  const before = (p, n) => {
    if (p.was?.stamp !== (p.stamp ?? 0)) p.was = { stamp: p.stamp ?? 0 };
    return p.was[n] ??= made(p, { seal: undefined, real: p.real ?? p, spec: { ...p.spec, steps: p.spec.steps.slice(0, n) }, kids: p.kids.slice(0, start(p, n)) }, () => p.parent);
  };
  K.now = (p) => {
    if (p.kind !== "csg" || !p.spec.steps.length) return p;
    const i = p.kids.findIndex(stirs), n = p.spec.steps.findIndex((_, k) => i < start(p, k + 1));
    return i < 0 ? p : before(p, i ? n : 0);
  };
  K.grown = (p) => (p.kind === "csg" ? p.kids.filter((_, i) => !i || K.stepOf(p, i).op === "union") : p.kids);
  K.stepOf = (p, x) => {
    const i = typeof x === "number" ? x : p.kids.indexOf(x);
    return p.spec.steps.find((_, k) => i < start(p, k + 1));
  };
  K.core = (p) => (p.spec.chain ? K.core(p.kids[0]) : p);
  K.blendOf = (p) => p.spec.steps?.find((s) => s.blend)?.blend ?? 0;
  K.crisp = (p) => p.kind === "csg" && p.spec.steps.length > 0 && !K.blendOf(p);
  K.meltable = (p, op) => {
    if (p.kind !== "csg") return p.kids.map((k) => [k, op]);
    if (K.organic(p) || p.spec.steps.some((s) => s.op === "intersect" || WORK[s.op] || s.round || s.chamfer || op && s.op === "subtract")) return null;
    return p.kids.map((k, i) => [k, i && K.stepOf(p, i).op === "subtract" ? "cut" : op]);
  };
  K.warped = (p) => p.kind === "csg" && p.spec.steps.some((s) => WORK[s.op]);
  K.guessed = (fn) => {
    const was = K.guess;
    K.guess = true;
    try {
      return fn();
    } finally {
      K.guess = was;
    }
  };
  const all = K.ends = (p) => (p.kids.length ? p.kids.flatMap(all) : [p]);
  K.matsOf = (p) => (p.kind === "csg" ? [...new Set([...all(p).map(K.matOf), ...p.spec.steps.filter((s) => s.skin).map((s) => K.paint(s.skin))])] : [...new Set([K.matOf(p), K.cutOf(p, K.matOf(p))].filter(Boolean))]);

  const NEAR = 1e-5, sides = [0, 1, 2].flatMap((i) => [1, -1].map((s) => [0, 1, 2].map((k) => (k === i ? s : 0))));
  const inPoly = (l, x, y) => l.reduce((s, a, i) => {
    const b = l[(i + 1) % l.length], d = [b[0] - a[0], b[1] - a[1]], t = API.clamp(((x - a[0]) * d[0] + (y - a[1]) * d[1]) / (d[0] * d[0] + d[1] * d[1] || 1), 0, 1);
    if (Math.abs(a[0] + d[0] * t - x) + Math.abs(a[1] + d[1] * t - y) < NEAR) return { on: true };
    return s.on ? s : { in: a[1] > y !== b[1] > y && x < a[0] + (y - a[1]) / (b[1] - a[1]) * d[0] ? !s.in : s.in };
  }, { in: false });
  const HOLDS = {
    box: ({ size }, v) => v.every((x, i) => Math.abs(x) <= size[i] / 2 + NEAR),
    cylinder: ({ r, r_top, h }, [x, y, z]) => Math.abs(y) <= h / 2 + NEAR && Math.sqrt(x * x + z * z) <= API.lerp(r, r_top, y / h + 0.5) + NEAR,
    extrude({ outline, depth }, [x, y, z]) { const s = inPoly(outline, x, y); return Math.abs(z) <= depth / 2 + NEAR && !!(s.on || s.in); },
  };
  const third = (a, b) => [0.25, 0.5, 0.75].map((t) => V.mix(a, b, t));
  const EDGES = {
    box: ({ size }) => sides.flatMap((a, i) => sides.slice(i + 1).filter((b) => !V.dot(a, b)).map((b) => { const c = V.cross(a, b), m = V.had(V.add(a, b), size), at = (s) => V.mul(V.add(m, V.mul(V.had(c, size), s)), 0.5); return [[...a, ...b], third(at(-1), at(1))]; })),
    cylinder: ({ r, r_top, h }) => [1, -1].filter((s) => s < 0 || r_top > 0).map((s) => [[0, s, 0, 0, s, 0], Array.from({ length: 8 }, (_, i) => { const q = s > 0 ? r_top : r; return [q * API.cosd(i * 45), s * h / 2, q * API.sind(i * 45)]; })]),
    extrude({ outline, depth }) {
      const turn = outline.reduce((s, a, i) => { const b = outline[(i + 1) % outline.length]; return s + a[0] * b[1] - b[0] * a[1]; }, 0) < 0 ? -1 : 1;
      return outline.flatMap((a, i) => { const b = outline[(i + 1) % outline.length], n = V.norm([(b[1] - a[1]) * turn, (a[0] - b[0]) * turn, 0]); return [1, -1].map((s) => [[0, 0, s, ...n], third([...a, s * depth / 2], [...b, s * depth / 2])]); });
    },
  };
  const joints = (p) => {
    let top = p.real ?? p;
    while (top.parent?.kind === "csg") top = top.parent;
    if (top.met?.stamp === (top.stamp ?? 0)) return top.met.map;
    const l = K.leaves(top).filter((k) => HOLDS[k.kind] && k.stretch.every((x) => x === 1)).map((k) => [k, k.seen(top)]), map = new Map();
    if (l.length < 200) for (const [k, f] of l) {
      const met = EDGES[k.kind](k.spec).filter(([, pts]) => pts.filter((v) => { const w = Fr.point(f, v); return l.some(([q, g]) => q !== k && HOLDS[q.kind](q.spec, Fr.pointBack(g, w))); }).length * 2 > pts.length).map(([n]) => n);
      if (met.length) map.set(k, met);
    }
    top.met = { stamp: top.stamp ?? 0, map };
    return map;
  };

  const put = ({ key, tint }, id, f) => engine.call("__unit", { op: "put", key, mat: tint, names: [id], list: [Fr.placed(f)] });
  const many = (l) => [...l.reduce((m, k) => m.set(k.name, (m.get(k.name) ?? 0) + 1), new Map())].map(([n, c]) => n + (c > 1 ? "×" + c : "")).join(", ");
  const lay = (k, host, step, bare, whose) => {
    if (k.kind === "group") return k.kids.filter((q) => !q.hidden).flatMap((q) => lay(q, host, step, bare, whose));
    const id = "_csg" + ++count;
    whose.set(id, k);
    if (k.kind === "csg" && !K.organic(k)) {
      put(knit(k, bare), id, k.seen(host));
      return [id];
    }
    const opts = k.opts;
    k.world = () => k.seen(host);
    if (step && step.op !== "union") k.opts = { round: 0, ...opts };
    if (bare < 2) k.snug = joints(host).get(k);
    try {
      K.hands.one(k, id, bare);
    } finally {
      delete k.world;
      delete k.snug;
      k.opts = opts;
    }
    return [id];
  };
  const checked = (id) => {
    const r = engine.call("mesh.check", { ids: id, solid: true, selfhit: false }).objects[0];
    return { ...r, solid: r };
  };
  const cut = (p, whose, id, rest, more) => {
    if (!rest.length) return checked(id);
    const where = (v) => "[" + ((p.real ?? p).busy ? v : K.glance(() => Fr.point((p.real ?? p).world(), v))).map((x) => +x.toFixed(4)).join(", ") + "]", fail = (t) => { throw new Error(K.say(p) + " " + SAY[more.op] + " failed: " + t); };
    let r;
    try {
      r = engine.call("mesh.boolean", JSON.parse(JSON.stringify({ id, with: rest, ...more })));
    } catch (e) {
      if (!(e instanceof EngineError)) throw e;
      const at = /\[[-\d., ]+\]/, said = [...whose].reverse().reduce((s, [n, k]) => s.replace(new RegExp(n + "(?!\\d)", "g"), K.say(k)), e.detail);
      fail(said.replace(at, (m) => where(JSON.parse(m))) + (more.round || more.chamfer ? " (cutter: " + many(rest.map((x) => whose.get(x))) + ")" : "") + (e.hint ? ". " + e.hint : ""));
    }
    if (r.open) fail(K.say(whose.get(id)) + " is an open sheet with a boundary near " + where(r.open.at) + ". Give it thickness first");
    if (!r.tris) throw new Error(K.say(p) + " after " + SAY[more.op] + " has nothing left. Check the placement of " + many(rest.map((x) => whose.get(x))) + " in the scene");
    if (r.missed && !K.baring) engine.call("__warn", K.say(p) + " " + SAY[more.op] + ": " + many(r.missed.map((x) => whose.get(x))) + " did not intersect it; " + (more.op === "union" ? "the union still has separate pieces" : "nothing was removed"));
    call("mesh.delete", { ids: rest });
    return r;
  };
  const make = (p, key, bare) => K.alone(p, () => {
    const was = [K.baring, K.quiet], host = p.real ?? p, steps = p.spec.steps, i = steps.length - 1, s = steps[i], tools = p.kids.slice(start(p, i)), whose = new Map();
    K.baring = bare > 1 ? API.clamp(Math.max(...K.guessed(() => p.extent)) * 0.00025, 0.0001, 0.001) : undefined;
    K.quiet = true;
    try {
      const join = (l) => (l.length > 1 && cut(p, whose, l[0], l.slice(1), { op: "union" }), l[0]);
      const base = () => {
        if (!i) return join(lay(p.kids[0], host, null, bare, whose));
        const id = "_csg" + ++count;
        whose.set(id, host);
        put(knit(before(p, i), bare), id, Fr.ID);
        return id;
      };
      let id, r;
      if (s.blend) {
        const old = i ? base() : null, parts = [...(old ? [{ kind: "mesh", id: old }] : K.parts(p.kids[0], p.kids[0].local())), ...tools.flatMap((k) => K.parts(k, k.local()))];
        id = "_csg" + ++count;
        K.hands.form(p, id, s, parts, bare);
        if (old) call("mesh.delete", { ids: old });
        r = checked(id);
      } else if (WORK[s.op]) {
        const l = i ? [base()] : lay(p.kids[0], host, null, bare, whose);
        [id] = l;
        if (l.length > 1) call("mesh.join", { ids: l, id });
        WORK[s.op].run(id, s, bare);
        r = checked(id);
      } else {
        id = base();
        const rest = s.op === "intersect" ? tools.map((k) => join(lay(k, host, s, bare, whose))) : tools.flatMap((k) => lay(k, host, s, bare, whose));
        r = cut(p, whose, id, rest, { op: s.op, ...(bare < 2 && { round: s.round, chamfer: s.chamfer, segs: s.round && K.rings.edge(p, s.round), mat: s.skin && !bare ? K.paint(s.skin) : undefined }) });
      }
      const map = { tris: r.tris, volume: r.solid.volume, closed: r.solid.closed, touch: r.touch, box: bare ? engine.call("sculpt.probe", { ids: [id] }).bounds : undefined };
      return engine.call("__unit", { op: "keep", key, ids: [id], names: ["@"], map: JSON.stringify(map) });
    } finally {
      [K.baring, K.quiet] = was;
    }
  });
  const knit = (p, how, pose) => {
    const t = K.tell(p, true), woven = t.mats.filter(K.grained), bare = how === 1 && !woven.length ? 0 : how, s = p.spec.steps.at(-1), fine = bare > 1 ? 0 : [[...new Set(all(p).map(K.slackOf))], all(p).map((k) => joints(p).get(k) ?? 0)], id = (p.real ?? p).name + " " + called(s.op) + " " + many(p.kids.slice(start(p, p.spec.steps.length - 1)));
    const had = engine.call("__unit", { op: "find", id, ...K.traceOf(p, pose, K.batch), step: p.spec.steps.length, mat: t.tint, hush: bare > 0, desc: toArgs(["csg", bare, fine, t.core]), mats: bare ? [] : woven, objs: t.objs });
    const k = had.names ? had : make(p, had.key, bare);
    if (bare < 2 && !costs.has(s)) costs.set(s, { ms: k.ms, kept: !!had.names });
    return { key: k.key, tint: t.tint, ...JSON.parse(k.map) };
  };
  K.weave = (p, id) => {
    const f = p.world();
    put(knit(p, K.feeling ? 1 : 0, f), id, f);
  };
  K.bare = (p) => {
    if (p.bared?.stamp !== (p.stamp ?? 0) || !temps.includes(p.bared.id)) {
      const k = knit(p, 2), id = "_csg" + ++count;
      put(k, id, Fr.ID);
      temps.push(id);
      p.bared = { stamp: p.stamp ?? 0, id, box: k.box };
    }
    return p.bared.id;
  };
  K.clear = (own = []) => {
    const ids = [...own, ...temps.splice(0)];
    if (ids.length) engine.call("mesh.delete", { ids });
  };
  K.boxed = (p, d) => {
    K.bare(p);
    const [lo, hi] = p.bared.box;
    return d.reduce((s, x, k) => s + x * (x > 0 ? hi[k] : lo[k]), 0);
  };

  const read = (title, args, made) => {
    const l = [...args], o = plain(l.at(-1)) ? l.pop() : {}, own = [...OWN, ...(title === "union" ? MELT : []), ...(made ? MAKE : [])];
    const odd = Object.keys(o).find((k) => !own.includes(k));
    if (odd) throw new Error(title + " does not recognize " + odd + ". Options: " + own.join(", "));
    for (const k of ["round", "chamfer", "blend", "cell"]) if (o[k] !== undefined && !(Number.isFinite(o[k]) && o[k] > 0)) throw new Error(title + " " + k + " requires a positive number (meters)");
    if ([o.round, o.chamfer, o.blend].filter(Boolean).length > 1) throw new Error(title + ": round (fillet), chamfer (bevel)" + (title === "union" ? " and blend (smooth union)" : "") + " are mutually exclusive");
    if (!o.blend && MELT.some((k) => o[k] !== undefined)) throw new Error("cell, relax and crease apply only to blend. Specify blend too");
    const parts = K.flat(l), bad = parts.find((p) => !(p instanceof Piece));
    if (bad !== undefined) throw new Error(title + " accepts parts only, got " + String(bad));
    return [parts, o];
  };
  const seize = (p, spare) => {
    for (const m of all(p)) if (m.kind === "mesh" && !m.own) {
      const id = "_own" + ++count, was = m.spec.id;
      engine.call("mesh.copy", { from: was, id });
      Object.assign(m, { spec: { id }, own: true, taken: true });
      if (!spare && !K.all.some((x) => !K.sealed(x) && x.spec?.id === was)) engine.call("mesh.delete", { ids: was });
    }
  };
  K.seize = seize;
  const take = (n, list, title, keep, guest) => {
    for (const t of list) {
      if (t === n) throw new Error(K.say(t) + " cannot be combined with itself using " + SAY[title]);
      const copy = t.parent || t.ids || keep, q = copy ? t.clone() : t;
      if (copy) K.adoptRules(q, []);
      if (copy) Object.assign(q, { how: guest ? (me) => t.seen(me.parent) : () => t.seen(null), nudges: [] });
      seize(q, copy);
      q.hidden = false;
      n.adopt([q], title);
      if (guest) q.guest = guest;
    }
  };
  const step = (op, n, o) => ({ op, n, ...Object.fromEntries(["round", "chamfer", ...MELT].filter((k) => o[k] !== undefined).map((k) => [k, o[k]])), ...(o.skin === undefined ? {} : { skin: { mat: K.paint(o.skin) } }) });

  const stand = (g, me) => (g.size === me.size && g.flip === me.flip && g.parent === me.parent ? g : made(g, { size: me.size, flip: me.flip, fixed: null }, () => me.parent)).local();
  K.stand = (p, { s, flip }) => {
    if (!K.sealed(p)) return p.stood && stand(p.stood, p);
    const r = p.seal.rest;
    return r && { ...r, s, flip, t: V.mul(flip === r.flip ? r.t : [-r.t[0], r.t[1], r.t[2]], s / r.s) };
  };
  K.unmoved = (p) => (p.stood && (!p.how || p.how.of === p.stood) ? p.stood : null);
  const hold = K.hold = (p) => {
    if (p.kind === "csg" && K.unmoved(p) && !p.nudges.length) return p.stood;
    const g = made(p, { nudges: [...p.nudges], kids: [...p.kids], real: p.kind === "csg" ? p : undefined }, () => p.parent);
    if (p.kind !== "csg") {
      const core = K.make(p.name, p.kind, {}, {});
      for (const k of BODY) core[k] = p[k];
      for (const k of BODY) p[k] = undefined;
      Object.assign(p, { kind: "csg", spec: { steps: [], chain: true }, opts: {}, stretch: [1, 1, 1], kids: [core] });
      Object.assign(core, { parent: p, site: p.site, how: (_, f) => f });
      core.kids.forEach((k) => { k.parent = core; });
      if (K.longBoxes.has(p)) K.longBoxes.add(core).add(g);
      seize(core);
      if (core.raw) {
        K.pathOf(core, core.raw);
        g.path = () => core.path();
      }
    }
    Object.assign(p, { stood: g, nudges: [] });
    if (p.how) p.how = Object.assign((me) => stand(g, me), { of: g });
    return g;
  };
  const chain = (op) => function (...args) {
    const [parts, o] = read(op, args);
    if (this.ids) throw new Error(K.say(this) + " is already built. Call " + op + " before rendering or build()");
    if (!parts.length) throw new Error(K.say(this) + "." + op + " requires parts");
    const g = hold(this), n = this.kids.length;
    take(this, parts, op, o.keep, g);
    this.spec = { ...this.spec, steps: [...this.spec.steps, step(op, this.kids.length - n, o)] };
    K.touch(this);
    return K.hooks(this, o.spots);
  };
  const whole = (op) => (...args) => {
    const name = typeof args[0] === "string" ? args.shift() : null, [parts, o] = read(op, args, true);
    if (parts.length < (op === "union" ? 1 : 2)) throw new Error(op + " requires parts: " + op + "(\"name\", a, b)");
    const p = K.make(name ?? parts[0].name, "csg", { steps: [step(op, parts.length - 1, o)] }, Object.fromEntries(MAKE.filter((k) => o[k] !== undefined).map((k) => [k, o[k]])));
    if (typeof o.noise === "number") p.opts.noise = { amount: o.noise };
    take(p, parts, op, o.keep);
    return K.hooks(p, o.spots);
  };
  for (const op of Object.keys(SAY)) {
    Piece.prototype[op] = chain(op);
    API[op] = whole(op);
  }
  K.rimmed = (p, r, where) => {
    if (where !== undefined) throw new Error(K.say(p) + " has a Boolean operation. round(meters) rounds the last cut without face selection. To round original edges, call it before " + p.spec.steps[0].op + " instead");
    const steps = [...p.spec.steps], { chamfer, ...s } = steps.pop();
    if (WORK[s.op]) throw new Error(K.say(p) + " has already undergone " + called(s.op) + ". Call round first");
    p.spec = { ...p.spec, steps: [...steps, { ...s, round: r || undefined }] };
    return p;
  };

  WORK.fillet = { say: "round edges", run: (id, s) => { const { solid, ...r } = engine.call("mesh.fillet", { id, ...s.how }); return r; } };
  Piece.prototype.fillet = function (r, at, o = {}) {
    const who = K.say(this) + " fillet";
    if (this.ids) throw new Error(K.say(this) + " is already built. Call fillet before rendering or build()");
    if (![].concat(r).length || [].concat(r).some((x) => !(Number.isFinite(x) && x > 0))) throw new Error(who + " expects fillet(0.006, [x, y, z]): radius in meters (or a list for variable radius), then one or more points near the edge");
    const l = at === undefined ? undefined : Array.isArray(at) && typeof at[0] === "number" ? [at] : [].concat(at), f = this.world();
    const pts = l?.map((p) => { const v = p?.point ?? p; if (!Array.isArray(v) || v.length !== 3 || !v.every(Number.isFinite)) throw new Error(who + " needs a point [x, y, z] near the edge, got " + K.lit(p)); return Fr.point(Fr.inv(f), v); });
    K.hold(this);
    this.spec = { ...this.spec, steps: [...this.spec.steps, { op: "fillet", n: 0, how: { r: [].concat(r).map((x) => x / f.s), at: pts, crease: o.crease, skin: o.skin === undefined ? undefined : K.paint(o.skin) } }] };
    K.touch(this);
    return this;
  };

  const inside = (p) => {
    const l = [], walk = (q) => q.kids.flatMap(K.inner).forEach((k) => { l.push(k); walk(k); });
    walk(p);
    const seen = new Map(), total = new Map();
    l.forEach((k) => total.set(k.name, (total.get(k.name) ?? 0) + 1));
    return l.map((k) => { seen.set(k.name, (seen.get(k.name) ?? 0) + 1); return [k, k.name + (total.get(k.name) > 1 ? "#" + seen.get(k.name) : "")]; });
  };
  K.insides = inside;
  Piece.prototype.inner = function (name) {
    const l = inside(this), got = l.filter(([, n]) => n === name);
    if (got.length === 1) return got[0][0];
    throw new Error(K.say(this) + ": " + (l.some(([k]) => k.name === name) ? "multiple matches for " + name + ". Specify one of: " : "no match for " + name + ". Available: ") + l.map(([, n]) => n).filter((n) => got.length || !l.some(([k]) => k.name === name) || n.startsWith(name + "#")).join(", "));
  };
  const sized = (p) => {
    const q = K.core(p);
    if (q.born) return " " + q.born.title + q.born.args.map((x) => (plain(x) ? { ...x, mat: undefined } : x)).filter((x) => x !== undefined && !(plain(x) && Object.values(x).every((v) => v === undefined))).map((x) => " " + K.lit(x)).join("");
    return q.kids.length ? "" : " " + q.kind;
  };
  const how = (s) => {
    const c = costs.get(s);
    return called(s.op) + ["round", "chamfer", "blend"].filter((k) => s[k]).map((k) => " " + k + " " + s[k]).join("") + (s.skin ? " skin" : "") + (c && !c.kept ? "  recomputed in " + c.ms.toFixed(0) + " ms" : "  reused");
  };
  Piece.prototype.tree = function () {
    if (this.mated) return K.mateTree(this);
    const names = new Map(inside(this)), out = [], steps = (p) => (p.kind === "csg" ? p.spec.steps : []);
    const told = steps(this).length ? hush(() => K.glance(() => knit(this, 1))) : null;
    const row = (p) => ({ text: sized(p) + (steps(p).length === 1 && !p.spec.chain ? " = " + how(steps(p)[0]) : ""), name: names.get(p) ?? p.name, called: p.name, kids: under(p) });
    const pack = (l) => l.reduce((m, r) => {
      const last = m.at(-1);
      if (last && !r.kids.length && !last.kids.length && last.called === r.called && last.text === r.text) last.to = r.name;
      else m.push(r);
      return m;
    }, []);
    const under = (p) => {
      if (steps(p).length < 2 && !p.spec.chain) return pack(p.kids.flatMap(K.inner).map(row));
      return [...(p.spec.chain ? under(p.kids[0]) : K.inner(p.kids[0]).map(row)), ...steps(p).map((s, i) => ({ text: how(s), name: "", kids: pack(p.kids.slice(start(p, i), start(p, i + 1)).flatMap(K.inner).map(row)) }))];
    };
    const print = (r, head, tail) => {
      out.push(head + r.name + (r.to ? "…" + r.to : "") + r.text);
      r.kids.forEach((k, i) => { const end = i === r.kids.length - 1; print(k, tail + (end ? "└ " : "├ "), tail + (end ? "  " : "│ ")); });
    };
    print(row(this), "", "");
    if (told) out[0] += "  volume " + told.volume.toPrecision(5) + " m³, " + told.tris + " triangles, " + (told.closed ? "closed" : "open");
    return out.join("\n");
  };
})();

"use strict";
(() => {
  const { V, Fr, X, Y, Z, WORDS, Piece, Spot } = K;
  const neg = (v) => V.mul(v, -1), AXES = [Z, Y, X];
  const lift = (f, l) => ({ ...l, p: Fr.point(f, l.p), d: V.norm(Fr.dir(f, l.d)), r: (l.r ?? 0) * f.s });

  const axisOf = (p) => {
    const s = p.spec, big = (l) => Math.max(...l.map((q) => q[0]));
    if (p.spots?.axis) {
      const a = p.spots.axis, at = a.find(p);
      return { p: at.p, d: at.n, r: a.line?.().r ?? 0 };
    }
    if (p.spec.chain || p.husk) return lift(p.kids[0].local(), axisOf(p.kids[0]));
    if (p.kids.length) {
      const [a, ...l] = K.grown(p).map((k) => lift(k.local(), axisOf(k)));
      if (l.some((b) => V.len(V.cross(a.d, b.d)) > 1e-4 || V.len(V.cross(V.sub(a.p, b.p), a.d)) > 1e-5)) throw new Error(K.say(p) + " has multiple part axes. Specify the child part (" + p.name + ".inner(\"" + K.grown(p)[0].name + "\").axis) or define { spots: { axis: child.axis } } when grouping");
      return a;
    }
    if (p.kind === "cylinder") return { p: [0, 0, 0], d: Y, r: Math.max(s.r, s.r_top) };
    if (p.kind === "ball") return { p: [0, 0, 0], d: Y, r: Math.max(...s.r), round: true };
    if (p.kind === "lathe") return { p: [0, p.mid[1], 0], d: Y, r: big(s.profile) };
    if (p.kind === "torus") return { p: [0, 0, 0], d: Y, r: s.r };
    if (p.kind === "extrude") return { p: p.mid, d: Z, r: 0 };
    if (p.path) {
      const l = p.path(), a = l[0], b = l.at(-1);
      return { p: V.mix(a, b, 0.5), d: V.norm(V.sub(b, a)), r: [].concat(s.r)[0] };
    }
    return { p: p.mid, d: Y, r: 0 };
  };

  class Line extends Spot {
    constructor(piece, label, read, off = [0, 0, 0]) {
      super(piece, Y, {});
      Object.assign(this, { label, read, off });
    }
    line() {
      if (this.kept?.stamp !== (this.piece.stamp ?? 0) || !this.kept) this.kept = { stamp: this.piece.stamp ?? 0, l: this.read() };
      const l = this.kept.l;
      return { ...l, p: V.add(l.p, this.off), mouth: l.mouth && V.add(this.back ? l.other : l.mouth, this.off), out: l.out && (this.back && l.through ? neg(l.out) : l.out) };
    }
    find(space) {
      const f = this.piece.seen(space), l = this.line();
      return { p: Fr.point(f, l.mouth ?? l.p), n: V.norm(Fr.dir(f, l.out ?? l.d)), m: [X, Y, Z].map((a) => Fr.dir(f, a)), who: null };
    }
    slide(o) {
      return Object.assign(new Line(this.piece, this.label, this.read, V.add(this.off, K.offset(o, (a) => this.piece.sup(a), K.say(this.piece)))), { sides: this.sides });
    }
    turn() {
      throw new Error(K.say(this.piece) + " " + this.label + " is an axis or edge and does not support turn");
    }
    get far() {
      if (!this.line().mouth) throw new Error(K.say(this.piece) + " " + this.label + " is not a hole and has no far end");
      return Object.assign(new Line(this.piece, this.label, this.read, this.off), { back: !this.back });
    }
    get radius() {
      return this.line().r;
    }
    get size() {
      return this.line().size;
    }
    get depth() {
      return this.line().depth;
    }
    get through() {
      return this.line().through;
    }
  }

  class Corner extends Spot {
    constructor(piece, label, dirs) {
      super(piece, V.norm(dirs.reduce(V.add)), {});
      Object.assign(this, { label, dirs });
    }
    find(space) {
      const f = this.piece.seen(space);
      return { p: Fr.point(f, meet(this.piece, this.dirs)), n: V.norm(Fr.dir(f, this.d)), m: [X, Y, Z].map((a) => Fr.dir(f, a)), who: null };
    }
  }
  const meet = (p, dirs) => dirs.reduce((q, d) => V.add(q, V.mul(d, p.sup(d) - V.dot(q, d))), p.mid);
  const sides = (p, l, n, what) => {
    const dirs = l.map((w) => WORDS[w]);
    if (l.length !== n || dirs.some((d) => !d) || dirs.some((d, i) => dirs.some((e, k) => k > i && V.dot(d, e)))) throw new Error(K.say(p) + " " + what);
    return dirs;
  };

  const cutsOf = (p) => {
    const names = p.kind === "csg" ? new Map(K.insides(p)) : null, out = [], n = new Map();
    const walk = (q) => {
      if (q.kind === "csg") q.kids.forEach((k, i) => (i && K.stepOf(q, i).op === "subtract" ? K.ends(k).forEach((t) => out.push([t, q])) : i && K.stepOf(q, i).op !== "union" ? 0 : walk(k)));
      else if (q.kind === "group") q.kids.forEach(walk);
    };
    walk(p);
    out.forEach(([t]) => n.set(t.name, (n.get(t.name) ?? 0) + 1));
    const seen = new Map();
    return out.map(([tool, host]) => {
      seen.set(tool.name, (seen.get(tool.name) ?? 0) + 1);
      return { tool, host, name: names?.get(tool) ?? tool.name + (n.get(tool.name) > 1 ? "#" + seen.get(tool.name) : "") };
    });
  };
  const bore = (root, { tool, host }) => {
    const f = tool.seen(host), half = V.mul(tool.extent, 0.5 * f.s), at = Fr.point(f, tool.mid), step = K.stepOf(host, host.kids.find((k) => K.ends(k).includes(tool)));
    const round = tool.kind === "cylinder", r = round ? tool.spec.r * f.s : 0, ways = [X, Y, Z].map((a) => V.norm(Fr.dir(f, a))), rim = (step.round ?? step.chamfer ?? 0) * 1.5 + 5e-4, id = K.bare(host);
    const along = (k) => {
      const d = ways[k], [u, w] = [0, 1, 2].filter((i) => i !== k), wide = round ? [r, r] : [half[u], half[w]];
      const [a, b] = [1, -1].map((way) => {
        const dir = V.mul(d, way), rays = [1.02, 1.3].flatMap((g) => Array.from({ length: 8 }, (_, i) => {
          const [c, q] = [API.cosd(i * 45), API.sind(i * 45)], m = round ? 1 : 1 / Math.max(Math.abs(c), Math.abs(q));
          return [...V.add(V.add(at, V.mul(dir, half[k] + 1e-4)), V.add(V.mul(ways[u], (wide[0] * g + rim) * c * m), V.mul(ways[w], (wide[1] * g + rim) * q * m))), ...neg(dir)];
        }));
        const far = K.feel({ ids: [id], rays, raw: true }).filter((h) => h && V.dot(h.slice(3), dir) > 0.5).map((h) => V.dot(V.sub(h.slice(0, 3), at), dir)).filter((x) => x > -half[k]);
        const most = far.map((x) => far.filter((y) => Math.abs(x - y) < 1e-5).length), top = Math.max(...most);
        return { open: far.length > 0, at: !far.length ? half[k] : top * 3 >= far.length ? far[most.indexOf(top)] : Math.max(...far) };
      });
      return { d, wide, a, b, depth: a.at + b.at, sides: [u, w] };
    };
    const hug = ({ d, wide, a, b, sides }) => {
      const mid = V.add(at, V.mul(d, (a.at - b.at) / 2)), rays = [0, 1].flatMap((i) => [1, -1].flatMap((s) => [-0.6, 0, 0.6].map((t) => [...V.add(mid, V.mul(ways[sides[1 - i]], wide[1 - i] * t)), ...V.mul(ways[sides[i]], s)])));
      return K.feel({ ids: [id], rays, raw: true }).filter((h, k) => h && Math.abs(V.len(V.sub(h.slice(0, 3), rays[k].slice(0, 3))) - wide[k < 6 ? 0 : 1]) < wide[k < 6 ? 0 : 1] * 0.03 + 1e-4).length;
    };
    const { d, wide, a, b, depth } = round ? along(1) : [0, 1, 2].map(along).map((x) => ({ ...x, hug: x.a.open || x.b.open ? hug(x) : -1 })).sort((x, y) => y.hug - x.hug || x.depth - y.depth)[0];
    const g = host === root ? Fr.ID : host.seen(root), up = (a.open === b.open ? V.dot(Fr.dir(g, d), [0.01, 1, 0.1]) >= 0 : a.open) ? 1 : -1;
    const spot = (s) => Fr.point(g, V.add(at, V.mul(d, s * up > 0 ? a.at : -b.at))), way = V.norm(Fr.dir(g, V.mul(d, up)));
    return { p: Fr.point(g, V.add(at, V.mul(d, (a.at - b.at) / 2))), d: way, r: r * g.s, out: way, mouth: spot(1), other: spot(-1), depth: depth * g.s, through: a.open && b.open, size: wide.map((x) => 2 * x * g.s), ways: ways.filter((w) => w !== d).map((w) => V.norm(Fr.dir(g, w))) };
  };

  Object.defineProperty(Piece.prototype, "axis", { get() { return new Line(this, "axis", () => axisOf(this)); } });
  Object.assign(Piece.prototype, {
    holes(name) {
      const l = cutsOf(this).filter((c) => name === undefined || c.name === name || c.tool.name === name);
      return l.map((c) => new Line(this, c.name, () => bore(this, c)));
    },
    hole(name) {
      const l = this.holes(name);
      if (l.length === 1) return l[0];
      const all = cutsOf(this).map((c) => c.name);
      throw new Error(K.say(this) + (l.length ? ": " + (name === undefined ? "multiple holes. Specify one: " : "multiple holes named " + name + ". Specify one: ") + l.map((x) => x.label).join(", ") : all.length ? " has no hole named " + name + ". Available: " + all.join(", ") : " has no holes. Create holes with subtract"));
    },
    edge(...l) {
      if (l.length < 2) return K.rim(this, l[0]);
      const dirs = sides(this, l, 2, "Select an intersection with .edge(\"front\", \"left\"), a face with .edge(\"front\") or the nearest edge with .edge([x, y, z])"), c = V.cross(...dirs), d = V.dot(c, [1, 1, 1]) < 0 ? neg(c) : c;
      return Object.defineProperty(Object.assign(new Line(this, "edge(" + l.join(", ") + ")", () => ({ p: meet(this, dirs), d, r: 0 })), { sides: dirs }), "rim", { get: () => K.rim(this, l) });
    },
    corner(...l) {
      return new Corner(this, "corner(" + l.join(", ") + ")", sides(this, l, 3, "corner requires three intersecting faces: .corner(\"front\", \"left\", \"top\")"));
    },
  });
  Object.assign(K, { Line, Corner, axisOf });
  K.square = (a, b) => AXES.find((x) => [a, b].every((d) => V.len(V.flat(x, d)) > 0.5)) ?? null;
})();

"use strict";
(() => {
  const { V, Fr, X, Y, Z, WORDS, Piece, Spot, Point, Line, Corner } = K;
  const SAY = { mate: "mate", align: "align", coaxial: "coaxial", distance: "distance", angle: "angle", tangent: "tangent", on: "on", pin: "pin", hinge: "hinge", rail: "rail", even: "even spacing", gear: "gear", fix: "fix", fit: "fit", stair: "stairs", roof: "roof", route: "route" };
  const MORE = { mate: ["gap"], align: ["gap"], coaxial: ["spin"], distance: ["value"], angle: ["value"], tangent: ["gap", "inside"], on: ["gap"], pin: [], hinge: ["range", "value", "gap", "seat"], rail: ["range", "value"], even: ["between"], gear: ["ratio", "base"], fix: [], fit: ["gap", "range", "value"], stair: ["width", "run", "steps", "side", "turn", "guard", "mat", "make"], roof: ["pitch", "eave", "verge", "thick", "shape", "along", "wall", "gutter", "gable", "mat", "make"], route: ["radius", "bend", "clear", "avoid", "loose", "mat", "make"] };
  const MANY = ["even", "fix", "roof"], slid = (r) => r.kind === "rail" || r.kind === "fit";
  const HOW = "{ mate: [washer.bottom, flange.top] }";
  const plain = (x) => !!x && K.record(x);
  const mm = (v) => +(Math.abs(v) * 1000).toPrecision(3) + " mm", deg = (v) => +Math.abs(v).toPrecision(3) + " degrees";
  const worded = (d) => Object.entries({ "up-down": Y, "left-right": X, "front-back": Z }).find(([, a]) => Math.abs(V.dot(a, d)) > 0.9999)?.[0] ?? "[" + d.map((x) => +x.toFixed(2)).join(", ") + "]";

  const label = K.labelOf = (x) => {
    if (x instanceof Piece) return x.name;
    if (typeof x === "function") return "generated part";
    if (x?.tag) return x.piece.name + "." + x.tag;
    if (x instanceof Line || x instanceof Corner) return x.piece.name + "." + x.label + (x.back ? ".far" : "");
    if (x instanceof Spot) return x.piece.name + "." + (x.end !== undefined ? (x.end === 1 ? "tip" : x.end === 0 ? "root" : "along(" + x.end + ")") : x.sky ? "above" : ["top", "bottom", "left", "right", "front", "back"].find((w) => WORDS[w].every((v, i) => v === x.d[i])) ?? "point") + (x.turns?.length ? ".turn" : "") + (Object.keys(x.off ?? {}).length ? ".slide" : "");
    return Array.isArray(x) ? "[" + x.join(", ") + "]" : Array.isArray(x?.point) ? "[" + x.point.map((v) => +v.toFixed(3)).join(", ") + "]" : String(x);
  };
  const told = K.toldRule = (r) => SAY[r.say ?? r.kind] + " " + (r.kind === "gear" ? r.ends.join(" → ") : r.ends.map(label).join(r.kind === "roof" ? ", " : " ↔ ")) + (r.value !== undefined ? " " + r.value + (r.kind === "distance" || slid(r) ? " m" : " degrees") : "") + (r.gap > 0 || r.gap < 0 ? " gap " + r.gap + " m" : "");

  const read = (raw, i, who) => {
    if (!plain(raw)) throw new Error(who + " rule " + (i + 1) + " should look like " + HOW);
    const kinds = Object.keys(raw).filter((k) => SAY[k]);
    if (kinds.length !== 1) throw new Error(who + " rule " + (i + 1) + " requires exactly one relation (" + Object.keys(SAY).join(", ") + "). Example: " + HOW);
    const kind = kinds[0], { [kind]: ends, name, ...more } = raw, odd = Object.keys(more).find((k) => !MORE[kind].includes(k));
    if (odd) throw new Error(who + " " + kind + " does not recognize " + odd + (MORE[kind].length ? ". Options: name, " + MORE[kind].join(", ") : ""));
    const list = MANY.includes(kind) ? K.flat(ends) : ends;
    if (MANY.includes(kind) && (!list.length || list.some((p) => !(p instanceof Piece)))) throw new Error(who + " " + kind + " requires parts: { " + kind + ": [" + (kind === "roof" ? "walls" : "part, …") + "] }");
    if (!Array.isArray(list) || !MANY.includes(kind) && list.length !== 2) throw new Error(who + " " + kind + " needs two ends: { " + kind + ": [first, second] }");
    if (["distance", "angle"].includes(kind) && !Number.isFinite(more.value)) throw new Error(who + " " + kind + " requires value (" + (kind === "angle" ? "degrees" : "meters") + ")");
    if (more.range && !(Array.isArray(more.range) && more.range.length === 2 && more.range[0] <= more.range[1])) throw new Error(who + " " + kind + " range must be [min, max]");
    if (kind === "gear" && !Number.isFinite(more.ratio)) throw new Error(who + " gear should look like { gear: [\"large\", \"small\"], ratio: -2.5 }: one unit of motion on the first moves the second by -2.5");
    return { kind, ends: list, name, ...more };
  };

  const bodyOf = (asm, p) => {
    let q = p;
    while (q && q.parent !== asm) q = q.parent;
    if (!q) throw new Error(K.say(p) + " is not in " + K.say(asm) + ". List all parts in the second argument to assemble");
    return q;
  };
  const rough = (k) => ({ ...Fr.ID, s: k.size, flip: k.flip });
  const turned = (p, d) => { try { const a = K.axisOf(p); return a.r > 0 && !a.round && Math.abs(V.dot(a.d, d)) < 1e-3 && !(K.core(p).opts?.segs < 12); } catch { return false; } };
  const NEED = { mate: "face", hinge: "line", coaxial: "line", rail: "way", tangent: "round" };
  const port = (asm, r, x) => {
    const need = NEED[r.kind], piece = x instanceof Piece ? x : x instanceof Spot ? x.piece : x?.of?.piece, body = piece ? bodyOf(asm, piece) : null, i = body ? asm.kids.indexOf(body) : undefined;
    const put = (kind, p, d, more) => {
      const f = body ? rough(body) : Fr.ID;
      return { body: i, kind, p: Fr.point(f, p), d: V.norm(Fr.dir(f, d ?? Y)), r: 0, ...more, ...(more?.r ? { r: more.r * f.s } : {}) };
    };
    const line = (l, o) => { const g = l.piece.seen(body), q = l.line(); return put(q.round && o ? "point" : "line", Fr.point(g, q.p), Fr.dir(g, q.d), o ? { r: q.r * g.s } : {}); };
    if (x instanceof Piece) {
      if (need === "line" || need === "round" || r.kind === "align") return line(x.axis, need === "round");
      if (r.kind === "on" || r.kind === "distance" && K.axisOf(x).r) return line(x.axis, r.kind === "on");
      throw new Error(K.say(asm) + " " + told(r) + ": specify a face or axis, not just " + x.name + "(" + x.name + ".top, .axis, .hole(\"hole#1\"), .edge, .corner)");
    }
    if (x instanceof Line && (need === "face" || need === "way" || r.kind === "align" && r.ends.some((e) => e !== x && !(e instanceof Line))) && x.line().mouth) { const a = x.find(body); return put("face", a.p, a.n); }
    if (x instanceof Line && r.kind === "pin") { const a = x.find(body); return put("point", a.p, a.n); }
    if (x instanceof Line) return line(x, need === "round");
    if (x instanceof Corner) { const a = x.find(body); return put("point", a.p, a.n); }
    if (x instanceof Spot) {
      const a = x.find(body), flat = !x.turns.length && !x.sky && x.end === undefined && x.at === undefined, g = piece.seen(body), n = V.norm(Fr.dir(g, x.d));
      if (x.end !== undefined && r.kind === "mate" && (x.end <= 0 || x.end >= 1)) return put("face", a.p, a.n);
      if (x.end !== undefined || r.kind === "pin") return put("point", a.p, a.n);
      if (flat && V.dot(a.n, n) > 0.9 && turned(piece, x.d)) a.n = n;
      if (flat && V.dot(a.n, n) > 0.9999) a.p = V.add(a.p, V.mul(n, V.dot(g.t, n) + g.s * piece.sup(x.d) - V.dot(a.p, n)));
      return put(r.kind === "on" && x === r.ends[0] ? "point" : "face", a.p, a.n);
    }
    const a = Array.isArray(x) ? { p: x, n: Y } : Array.isArray(x?.point) && !piece ? { p: x.point, n: x.normal ?? Y } : x === API.ground ? { p: [0, 0, 0], n: Y } : K.spot(x, "above").find(body ?? asm);
    return put(Array.isArray(x) ? "point" : "face", a.p, a.n);
  };
  const fits = (asm, r, a, b) => {
    const bad = (t) => { throw new Error(K.say(asm) + " " + told(r) + ": " + t); };
    if (a.body === b.body) bad("Both ends belong to the same part");
    if (r.kind === "mate" && (a.kind !== "face" || b.kind !== "face")) bad("mate joins faces. Use .top, .bottom, .left, .right, .front or .back");
    if (["coaxial", "hinge"].includes(r.kind) && (a.kind !== "line" || b.kind !== "line")) bad(r.kind + " needs two axes: a part (its own axis), .axis, .hole(name) or .edge(face1, face2)");
    if (r.kind === "align" && a.kind !== b.kind) bad("align requires matching features: two faces, two axes or two corners");
    if (r.kind === "tangent" && a.kind !== "face" && !a.r || r.kind === "tangent" && b.kind !== "face" && !b.r) bad("tangent requires a round feature (cyl, ball, rod or hole) against a face or another round feature");
    if (r.kind === "rail" && (a.kind === "point" || b.kind === "point")) bad("rail requires two faces or two axes and slides along the second");
  };

  const checkPins = (asm, pins, rules, from) => {
    if (pins.length < 2) return;
    const moving = new Set(), pairs = new Map();
    rules.forEach(({ a, b }, i) => {
      if (from[i].joint) {
        moving.add(a.body);
        moving.add(b.body);
      }
    });
    const valid = (e) => e.kind === "point" && Number.isInteger(e.body) && !moving.has(e.body) && e.p.every(Number.isFinite);
    const near = 2e-6, limit = Math.SQRT2 * near;
    const pitch = (d) => +((d * 1000).toPrecision(9)) + " mm";
    for (const [one, two] of pins) {
      if (!valid(one) || !valid(two)) continue;
      const [a, b] = one.body < two.body ? [one, two] : [two, one];
      const key = a.body + ":" + b.body, prior = pairs.get(key) ?? [];
      for (const [p, q] of prior) {
        const left = V.len(V.sub(a.p, p)), right = V.len(V.sub(b.p, q)), delta = Math.abs(left - right);
        const scale = Math.max(1, V.len(a.p), V.len(b.p), V.len(p), V.len(q));
        if (delta > limit + 32 * Number.EPSILON * scale) {
          throw new Error(K.say(asm) + " cannot be assembled: mounting hole spacing differs. " + K.say(asm.kids[a.body]) + " spacing " + pitch(left) + ", " + K.say(asm.kids[b.body]) + " spacing " + pitch(right) + ", difference " + pitch(delta));
        }
      }
      prior.push([a.p, b.p]);
      pairs.set(key, prior);
    }
  };

  const pack = (asm, w) => {
    const pins = [];
    const rules = [], from = [], gears = [], add = (r, a, b, o) => {
      fits(asm, r, a, b);
      const near = (e) => (e.body === undefined ? null : e.d), ref = K.square(...[a, b].map((e) => near(e) ?? e.d)), own = (e) => ref ?? K.square(e.d, e.d) ?? X;
      for (const e of [a, b]) e.x = V.norm(V.flat(own(e), e.d));
      rules.push({ what: r.kind, a, b, gap: r.gap, range: r.range, spin: r.spin, inside: r.inside, sense: asm.mated.sense?.[rules.length], ...o });
      from.push(r);
    };
    for (const r of asm.mated.rules) {
      if (r.kind === "fix" || K.planned(r)) continue;
      if (r.kind === "fit") {
        const [a, b] = K.fitSeat(asm, r, bodyOf, rough), own = { ...r, gap: 0, say: "fit" };
        add({ ...own, kind: "rail" }, a, b, { value: r.joint ? w.values[r.name] : undefined });
        if (!r.joint) add({ ...own, kind: "align" }, { ...a }, { ...b });
        continue;
      }
      if (r.kind === "gear") {
        const [a, b] = r.ends.map((n) => { const i = from.findIndex((q) => q.name === n && q.joint); if (i < 0) throw new Error(K.say(asm) + " gear references unknown joint " + n + ". Available joints: " + from.filter((q) => q.joint).map((q) => q.name).join(", ")); return i; });
        gears.push({ a, b, ratio: r.ratio, base: r.base ?? 0 });
        continue;
      }
      if (r.kind === "even") {
        if (!Array.isArray(r.between) || r.between.length !== 2) throw new Error(K.say(asm) + " even requires between: [firstFace, lastFace]");
        const [a, b] = r.between.map((x) => port(asm, { ...r, kind: "mate" }, x));
        if (a.body !== b.body) throw new Error(K.say(asm) + " even: both faces in between must belong to the same part");
        const d = V.dot(V.sub(b.p, a.p), a.d) < 0 ? V.mul(a.d, -1) : a.d, room = V.dot(V.sub(b.p, a.p), d), thick = r.ends.map((p) => { const q = rough(bodyOf(asm, p)); return (p.sup(Fr.dirBack(q, d)) + p.sup(Fr.dirBack(q, V.mul(d, -1)))) * q.s; }), gap = (room - thick.reduce((s, x) => s + x, 0)) / (r.ends.length + 1);
        if (gap < 0) throw new Error(K.say(asm) + " even: insufficient space. Required: " + mm(thick.reduce((s, x) => s + x, 0)) + ", available: " + mm(room));
        let at = 0;
        r.ends.forEach((p, i) => {
          const q = rough(p), n = V.mul(d, -1), side = Fr.dirBack(q, n);
          at += gap;
          add({ ...r, kind: "align", gap: at, ends: [p, r.between[0]] }, { body: asm.kids.indexOf(bodyOf(asm, p)), kind: "face", p: Fr.point(q, V.mul(side, p.sup(side))), d, r: 0 }, { ...a, d });
          at += thick[i];
        });
        continue;
      }
      const [a, b] = r.ends.map((x) => port(asm, r, x));
      if (r.kind === "pin" && !r.gap && !r.joint) pins.push([a, b]);
      const kind = r.kind === "align" && a.kind === "point" ? "pin" : r.kind;
      if (r.seat && !(Array.isArray(r.seat) && r.seat.length === 2)) throw new Error(K.say(asm) + " hinge seat must be [rotatingEndFace, supportingFace]");
      add({ ...r, kind }, a, b, { value: r.joint ? w.values[r.name] ?? undefined : r.value, ...(r.seat && { inside: true }) });
      if (r.seat) {
        const l = r.seat.map((x) => port(asm, { ...r, kind: "mate" }, x));
        l.forEach((e, i) => { if (Math.abs(V.dot(e.d, [a, b][i].d)) < 0.98) throw new Error(K.say(asm) + " hinge seat face " + (i + 1) + " is not perpendicular to the axis. On a tilted axis .top faces up; use .tip (upper end) or .root (lower end)"); });
        add({ ...r, kind: "on", joint: false, name: undefined, range: undefined, ends: r.seat }, { ...l[0], kind: "point" }, l[1]);
      }
    }
    if (!w.soft) checkPins(asm, pins, rules, from);
    return { rules, from, gears };
  };

  const guess = (asm, me) => {
    const seen = asm.mated.seen;
    if (seen.has(me)) return seen.get(me);
    seen.set(me, rough(me));
    const free = () => {
      let f = me.first.how ? me.first.how(me, rough(me)) : K.origin.rest(me, rough(me));
      for (const n of me.first.nudges) f = n(f);
      return f;
    };
    let f;
    if (me === asm.kids[0] || asm.mated.fixed.has(me)) f = free();
    else try { f = free(); } catch { f = rough(me); }
    seen.set(me, f);
    return f;
  };
  const sizeOf = (asm) => Math.max(...asm.kids.map((k) => Math.max(...K.guessed(() => k.extent)) * k.size));
  const run = (asm, w, more = {}) => {
    const m = asm.mated, { rules, from, gears } = w.packed ?? pack(asm, w), size = w.size ?? sizeOf(asm);
    if (w.packed) rules.forEach((r, i) => { if (from[i].joint) r.value = w.values[from[i].name]; });
    const out = engine.call("__mate", { bodies: w.from.map((f, i) => ({ m: f.m, t: f.t, still: i === 0 || m.fixed.has(asm.kids[i]) })), rules, gears, size, ...more });
    if (out.clash) {
      if (w.soft) return null;
      const off = (g, r) => (g.turn !== undefined ? "off by " + deg(g.turn) : g.far !== undefined ? (["coaxial", "hinge"].includes(r.kind) ? "axes differ by " : "off by ") + mm(g.far) : "") + (g.is !== undefined && g.is !== null && r.value !== undefined ? " (actual " + +g.is.toFixed(4) + ", expected " + r.value + ")" : "");
      const l = out.clash.map(({ rule, off: g }) => "  " + told(from[rule]) + (g ? ": with all other constraints satisfied, this one is " + off(g, from[rule]) : ""));
      throw new Error(K.say(asm) + " cannot be assembled: " + (l.length === 1 ? "this constraint cannot be satisfied" : "these " + l.length + " constraints conflict. Remove or change one of them") + ":\n" + l.join("\n"));
    }
    return { ...out, from };
  };
  const solve = (asm) => {
    const m = asm.mated;
    if (m.now && m.now.stamp === (asm.stamp ?? 0)) return m.now;
    m.seen = new Map();
    let start;
    try {
      start = K.glance(() => asm.kids.map((k) => guess(asm, k)));
    } finally {
      m.seen = null;
    }
    m.sense ??= run(asm, { from: start, values: m.first }).sense;
    const goal = m.goal, values = goal ? Object.fromEntries(goal.hold.map((n) => [n, m.values[n]])) : m.values, w = { from: start, values };
    const pull = goal && [{ body: asm.kids.indexOf(bodyOf(asm, goal.spot.piece ?? goal.spot)), p: Fr.point(rough(bodyOf(asm, goal.spot.piece ?? goal.spot)), K.spot(goal.spot, "mid0").find(bodyOf(asm, goal.spot.piece ?? goal.spot)).p), to: goal.to }];
    if (goal) w.from = run(asm, { from: start, values: m.values }).bodies.map((b, i) => ({ ...start[i], ...b }));
    const out = run(asm, w, pull ? { pull } : {}), at = new Map(out.from.map((r, i) => [r.name, out.values[i]]).filter(([n, v]) => n !== undefined && v !== null));
    return m.now = { stamp: asm.stamp ?? 0, start: w, frames: asm.kids.map((k, i) => ({ ...rough(k), ...out.bodies[i] })), at, miss: out.pull?.[0] ?? 0 };
  };

  const need = (p, what) => {
    if (!p.mated) throw new Error(K.say(p) + " was not built with assemble and has no " + what);
    return p.mated;
  };
  const jointsOf = (m) => m.rules.filter((r) => r.joint);
  const calm = (fn) => K.glance(fn);
  API.assemble = (name, parts, rules, o = {}) => {
    if (typeof name !== "string" || !Array.isArray(rules)) throw new Error("Use assemble(name, [part, …], [rule, …]). The first part stays fixed; rules place the others. Example: " + HOW);
    const list = K.flat(parts), asm = K.make(name, "group", {}, o), l = K.flat(rules).map((r, i) => read(r, i, K.say(asm)));
    for (const r of l) if (r.kind === "fit" && typeof r.ends[0] === "function") list.push(r.ends[0] = K.fitMade(asm, r));
    asm.adopt(list, "assemble");
    return bind(asm, l);
  };
  K.assembleOn = (asm, rules) => bind(asm, rules.map((r, i) => read(r, i, K.say(asm))));
  const bind = (asm, l) => {
    const used = new Set(), fixed = new Set(l.filter((r) => r.kind === "fix").flatMap((r) => r.ends.map((p) => bodyOf(asm, p)))), values = {};
    for (const r of l) {
      if (!["hinge", "rail"].includes(r.kind) && !(r.kind === "fit" && r.range)) continue;
      r.joint = true;
      const first = r.name ?? label(r.ends[0]).split(".")[0];
      let n = first;
      for (let k = 2; used.has(n); k++) n = first + "#" + k;
      r.name = n;
      used.add(n);
      if (r.value !== undefined || r.kind === "fit") values[n] = r.value ?? API.clamp(0, ...r.range);
      delete r.value;
    }
    Object.assign(asm, { mated: { rules: l, fixed, values, first: { ...values }, made: new Map() }, crew: true });
    for (const r of l) if (r.gap < 0) bodyOf(asm, r.ends[0] instanceof Piece ? r.ends[0] : r.ends[0].piece).through = true;
    for (const r of l) if (r.kind === "fit") r.ends[0].afloat = true;
    for (const k of asm.kids) {
      Object.assign(k, { held: asm, first: { how: k.how, nudges: k.nudges }, nudges: [] });
      k.how = (me) => (asm.mated.seen ? guess(asm, me) : solve(me.parent).frames[me.parent.kids.indexOf(me)]);
    }
    for (const r of l) if (!K.planned(r) && r.ends.every((x) => typeof x !== "string")) { const q = r.ends.map((x) => (x instanceof Piece ? x : x?.piece)).filter(Boolean); if (q.length === 2) K.links.push(q); }
    const shy = l.filter((r) => r.joint && r.range && values[r.name] === undefined && !l.some((g) => g.kind === "gear" && g.ends[1] === r.name));
    if (shy.length) calm(() => {
      const now = solve(asm), packed = pack(asm, now.start), size = sizeOf(asm);
      for (const r of shy) {
        const zero = API.clamp(0, ...r.range);
        if (Math.abs(now.at.get(r.name) - zero) < 1e-6) continue;
        try { if (run(asm, { from: now.frames, values: { ...values, [r.name]: zero }, soft: true, packed, size })) values[r.name] = zero; } catch { continue; }
      }
      Object.assign(asm.mated.first, values);
      K.touch(asm);
    });
    if (l.some(K.planned)) K.plan(asm);
    return asm;
  };
  const move = (asm, fn) => {
    if (asm.ids) throw new Error(K.say(asm) + " is already built. Use pose or drag before rendering or build()");
    fn(asm.mated);
    K.touch(asm);
    asm.kids.forEach((k) => { k.fixed = null; });
    if (asm.mated.made.size) K.plan(asm, true);
  };
  Object.assign(Piece.prototype, {
    pose(o) {
      const m = need(this, "pose"), l = jointsOf(m);
      for (const [n, v] of Object.entries(o)) {
        const r = l.find((x) => x.name === n);
        if (!r) throw new Error(K.say(this) + " has no joint named " + n + ". Available joints: " + l.map((x) => x.name).join(", "));
        if (!Number.isFinite(v) || r.range && (v < r.range[0] - 1e-9 || v > r.range[1] + 1e-9)) throw new Error(K.say(this) + " " + n + " requires " + (r.range ?? ["any finite value in"]).join(" … ") + (slid(r) ? " m" : " degrees") + ", got " + v);
      }
      move(this, () => { Object.assign(m.values, o); m.goal = null; });
      return this;
    },
    drag(spot, to, { hold = [] } = {}) {
      const m = need(this, "drag"), p = K.glance(() => Fr.pointBack(this.world(), K.spot(to, "mid0").find(null).p));
      if (!(spot instanceof Spot || spot instanceof Piece)) throw new Error(K.say(this) + ": use .drag(lamp.front, [x, y, z]) to specify the point to drag and its destination");
      move(this, () => { m.goal = { spot, to: p, hold: [].concat(hold) }; });
      const now = calm(() => solve(this));
      return { reached: now.miss < 1e-4, miss: now.miss, joints: this.joints() };
    },
    joints() {
      const m = need(this, "joints"), now = calm(() => solve(this));
      return Object.fromEntries(jointsOf(m).map((r) => [r.name, +now.at.get(r.name).toFixed(4)]));
    },
    free() {
      const m = need(this, "free"), now = calm(() => solve(this)), out = calm(() => run(this, now.start, { free: true })).free;
      const say = (e) => (!e ? null : e.turn ? "rotate around the " + worded(e.turn) + " axis" : e.slide ? "slide along the " + worded(e.slide) + " axis" : [e.turns && (e.axis ? "rotate around the " + worded(e.axis) + " axis" : "rotate in " + e.turns + " directions"), e.slides && "slide in " + e.slides + " directions"].filter(Boolean).join(", "));
      const by = new Map();
      this.kids.forEach((k, i) => { const s = say(out.each[i]); if (s) by.set(s + "|" + k.name, [...(by.get(s + "|" + k.name) ?? []), k]); });
      return { count: out.count, loose: out.loose, parts: [...by].map(([s, l]) => ({ part: l[0].name + (l.length > 1 ? "×" + l.length : ""), can: s.split("|")[0] })) };
    },
  });

  K.mateTree = (asm) => {
    const m = asm.mated, now = calm(() => solve(asm)), f = asm.free(), out = [asm.name + "  " + asm.kids.length + " parts, " + m.rules.length + " constraints, " + f.count + " remaining degrees of freedom" + (f.count > f.loose ? " (joints: " + (f.count - f.loose) + " total" + (f.loose ? ", unconstrained: " + f.loose + " free)" : ")") : "") + (m.goal && now.miss >= 1e-4 ? ", target is " + mm(now.miss) + " out of reach" : "")];
    const pack2 = (l) => [...l.reduce((s, t) => s.set(t, (s.get(t) ?? 0) + 1), new Map())].map(([t, n]) => t + (n > 1 ? "  ×" + n : ""));
    const bare = (t) => t.replace(/#[^.\s]+/g, "");
    const rows = [...jointsOf(m).map((r) => told({ ...r, value: undefined }) + "  " + r.name + " = " + (+now.at.get(r.name).toFixed(slid(r) ? 4 : 2) || 0) + (slid(r) ? " m" : " degrees") + (r.range ? "(" + r.range.join(" … ") + ")" : "")), ...pack2(m.rules.filter((r) => !r.joint).map((r) => bare(told(r)) + (r.note ? "  " + m.made.get(r).name + ":" + r.note : ""))), ...f.parts.map((p) => "Still free: " + p.part + ":" + p.can)];
    rows.forEach((t, i) => out.push((i === rows.length - 1 ? "└ " : "├ ") + t));
    return out.join("\n");
  };

  K.mateChecks = (asm) => {
    const now = calm(() => solve(asm)), { rules, from } = calm(() => pack(asm, now.start)), out = [];
    from.forEach((rule, i) => {
      const { a, b, gap = 0, what, value, inside } = rules[i];
      const at = (e) => (e.body === undefined ? { p: e.p, d: e.d } : { p: Fr.point({ ...now.frames[e.body], s: 1, flip: false }, e.p), d: Fr.app(now.frames[e.body].m, e.d) });
      const check = (what, actual, unit, expected = 0) => ({ what, expected, actual, error: Math.abs(actual - expected), unit, tolerance: unit === "deg" ? 0.01 : 1e-5 });
      const checks = () => {
        const x = at(a), y = at(b), d = V.sub(x.p, y.p), turn = API.acosd(API.clamp(Math.abs(V.dot(x.d, y.d)), 0, 1)), list = [];
        if (["coaxial", "hinge"].includes(what)) list.push(check("axis angle", turn, "deg"), check("axis offset", V.len(V.flat(d, y.d)), "m"));
        else if (what === "mate") list.push(check("face angle", turn, "deg"), check("face gap", V.dot(d, y.d), "m", gap));
        else if (what === "pin") list.push(check("point offset", V.len(d), "m"));
        else if (what === "on") list.push(check("seat gap", V.dot(d, y.d), "m", gap));
        else if (what === "align") list.push(check("angle", turn, "deg"), a.kind === "line" ? check("axis offset", V.len(V.flat(d, y.d)), "m") : check("flush offset", Math.abs(V.dot(d, y.d)), "m", Math.abs(gap)));
        else if (what === "angle") list.push(check("angle", API.acosd(API.clamp(V.dot(x.d, y.d), -1, 1)), "deg", Math.abs(((value + 180) % 360 + 360) % 360 - 180)));
        else if (what === "distance") list.push(check("distance", b.kind === "face" ? Math.abs(V.dot(d, y.d)) : a.kind === "face" ? Math.abs(V.dot(d, x.d)) : a.kind === "line" && b.kind === "line" ? V.len(V.flat(d, y.d)) : b.kind === "line" ? V.len(V.flat(d, y.d)) : a.kind === "line" ? V.len(V.flat(d, x.d)) : V.len(d), "m", Math.abs(value)));
        else if (what === "tangent") {
          const flat = a.kind === "face" ? x : b.kind === "face" ? y : null, far = flat ? Math.abs(V.dot(d, flat.d)) : V.len(a.kind === "line" ? V.flat(d, x.d) : b.kind === "line" ? V.flat(d, y.d) : d);
          list.push(check("touching distance", far, "m", (inside ? Math.abs(a.r - b.r) : (a.r ?? 0) + (b.r ?? 0)) + gap));
        } else if (what === "rail" && a.kind === "line" && b.kind === "line") list.push(check("axis angle", turn, "deg"), check("axis offset", V.len(V.flat(d, y.d)), "m"));
        if (rule.joint && rule.range) list.push({ ...K.rangeCheck(now.at.get(rule.name), ...rule.range, slid(rule) ? "m" : "deg"), tolerance: 1e-6 });
        return list;
      };
      out.push({ rule, checks });
    });
    return out;
  };
  K.hinged = (p) => !!p.mated?.rules.some((r) => r.joint);
  K.jointed = (asm) => {
    const m = asm.mated, now = solve(asm), up = asm.kids.map((_, i) => i), root = (i) => (up[i] === i ? i : up[i] = root(up[i]));
    const { rules, from } = calm(() => pack(asm, now.start)), { tied } = calm(() => run(asm, { ...now.start, from: now.frames }, { free: true })).free, crew = (i) => asm.kids.filter((_, k) => root(k) === root(i));
    rules.forEach(({ a, b }, i) => { if (tied[i] && !from[i].joint && a.body !== undefined && b.body !== undefined) up[root(a.body)] = root(b.body); });
    const pair = ({ a, b }) => [a, b].map((e) => (e.body === undefined ? -1 : root(e.body))).sort().join(), have = new Set(rules.filter((_, i) => from[i].joint).map(pair));
    return from.flatMap((r, i) => {
      const { a, b } = rules[i], shut = !r.joint && r.kind === "coaxial" && !tied[i] && !have.has(pair(rules[i]));
      if (shut) have.add(pair(rules[i]));
      if (!r.joint && !shut) return [];
      const f = b.body === undefined ? Fr.ID : now.frames[b.body], at = V.add(f.t, Fr.app(f.m, b.p)), axis = Fr.app(f.m, b.d), v = shut ? 0 : now.at.get(r.name), [lo, hi] = r.range ?? (r.kind === "rail" ? [-1, 1] : [-180, 180]);
      return [{ name: r.name ?? label(r.ends[0]), at, axis, range: [lo - v, hi - v], slide: r.kind === "rail" || undefined, led: !r.range || m.rules.some((g) => g.kind === "gear" && g.ends[1] === r.name) || undefined, mine: crew(a.body), base: b.body === undefined ? [] : crew(b.body) }];
    });
  };
  K.poser = (asm) => {
    const m = asm.mated, now = solve(asm), was = asm.world(), home = Fr.inv(was), back = now.frames.map(Fr.inv), set = m.goal ? {} : m.values, packed = calm(() => pack(asm, now.start)), size = sizeOf(asm);
    const go = (values, from) => { try { return run(asm, { from, values, soft: true, packed, size }); } catch { return null; } };
    return {
      pieces: asm.kids, frames: now.frames, lines: [...m.made].filter(([r]) => r.tied?.length).map(([r, k]) => ({ piece: k, ends: r.tied.map((e) => asm.kids.indexOf(e)) })), value: (n) => now.at.get(n), range: (n) => { const r = jointsOf(m).find((x) => x.name === n); return r.range ?? (slid(r) ? [-1, 1] : [-180, 180]); },
      at(values, from) { const out = go({ ...set, ...values }, from) ?? go(values, from); return out && now.frames.map((f, i) => ({ ...f, ...out.bodies[i] })); },
      move: (frames) => frames.map((f, i) => Fr.then(Fr.then(was, Fr.then(f, back[i])), home)),
    };
  };
})();

"use strict";
(() => {
  const { V, Fr, X, Y, WORDS, Piece, Spot, Line } = K;
  const neg = (v) => V.mul(v, -1), cm = (v) => +(v * 100).toFixed(1) + " cm", m2 = (v) => +v.toFixed(2) + " m";
  const WOOD = { color: "#a67c4f", rough: 0.55 }, WALL = { color: "#e6dfd2", rough: 0.85 }, IRON = { color: "#8f979c", metal: 0.9, rough: 0.4 };
  const lie = (p, at = [0, 0, 0], m) => Object.assign(p, { how: (_, f) => ({ ...f, t: at, ...(m && { m }) }) });
  const CLEAR = 0.9, TALL = 2, GAP = 0.06;

  const flight = (n, { riser: h, tread: g, width: w, guard, body, top }) => {
    const rise = n * h, t = 0.035, nose = 0.02, thick = 0.13, slope = h / g, low = rise - h - t, drop = low - thick * Math.sqrt(1 + slope * slope), saw = [];
    if (n < 2) return [];
    for (let i = 0; i < n - 1; i++) saw.push([i * g, low - i * h], [(i + 1) * g, low - i * h]);
    const foot = drop / slope, end = (n - 1) * g, line = [...saw, [end, 0], ...(foot > 0 ? [[Math.min(foot, end), 0], [0, drop]] : [[0, 0]])];
    const parts = [lie(API.plate("梯段", line, { depth: w, round: 0 }).look(body)), ...Array.from({ length: n - 1 }, (_, i) => lie(API.box("踏板", [g + nose, t, w]).look(top), [i * g + (g + nose) / 2, rise - (i + 1) * h - t / 2, 0]))];
    for (const s of !guard ? [] : guard === "both" ? [1, -1] : [guard === "left" ? 1 : -1]) {
      const z = s * (w / 2 - 0.045), up = 0.88, at = (i) => [(i + 0.5) * g, rise - (i + 1) * h, z];
      parts.push(...Array.from({ length: n - 1 }, (_, i) => lie(API.rod("栏杆", { radius: 0.009, height: up }).look(IRON), at(i))));
      parts.push(lie(API.tube("扶手", [V.add(at(n - 1.6), [0, up, 0]), V.add(at(-0.4), [0, up, 0])], { radius: 0.024 }).look(top)));
    }
    return parts;
  };
  const facing = ([x, z]) => [[x, 0, z], Y, [-z, 0, x]];
  K.stairs = ({ name, plan, riser, tread, width, guard, mat = [WALL, WOOD] }) => {
    const [body, top] = [].concat(mat, mat), how = { riser, tread, width, guard, body, top };
    if (!plan.landing) return API.group(name, flight(plan.flights[0].n, how));
    const l = plan.landing, thick = riser + 0.13, parts = plan.flights.map((f, i) => lie(API.group(i ? "下段" : "上段", flight(f.n, how)), [f.at[0], f.top - f.n * riser, f.at[1]], facing(f.dir)));
    const posts = l.posts.map(([x, z]) => lie(API.box("柱", [0.09, l.y - thick, 0.09], { round: 0.004 }).look(body), [x, (l.y - thick) / 2, z]));
    return API.group(name, [...parts, lie(API.box("平台", [l.size[0], thick - 0.035, l.size[1]], { round: 0 }).look(body), [l.at[0], l.y - 0.035 - (thick - 0.035) / 2, l.at[1]]), lie(API.box("平台面", [l.size[0], 0.035, l.size[1]], { round: 0 }).look(top), [l.at[0], l.y - 0.0175, l.at[1]]), ...(l.y > thick + 0.05 ? posts : [])]);
  };

  const draw = ({ kind, n, up = n, h, g, w, side = 1, z = 0 }) => {
    const low = n - up, run = (up - 1) * g, y = low * h, one = [{ at: [0, z], dir: [1, 0], n: up, top: n * h }];
    if (kind === "直") return { kind, flights: one, foot: { at: [run, z], dir: [1, 0] } };
    if (kind === "L") return { kind, flights: [...one, { at: [run + w / 2, z + side * w / 2], dir: [0, side], n: low, top: y }], landing: { at: [run + w / 2, z], size: [w, w], y, posts: [[run + w - 0.05, z - side * (w / 2 - 0.05)], [run + 0.05, z - side * (w / 2 - 0.05)]] }, foot: { at: [run + w / 2, z + side * (w / 2 + (low - 1) * g)], dir: [0, side] } };
    const off = w + GAP;
    return { kind, flights: [...one, { at: [run, z + side * off], dir: [-1, 0], n: low, top: y }], landing: { at: [run + w / 2, z + side * off / 2], size: [w, w * 2 + GAP], y, posts: [[run + w - 0.05, z - side * (w / 2 - 0.05)], [run + w - 0.05, z + side * (off + w / 2 - 0.05)]] }, foot: { at: [run - (low - 1) * g, z + side * off], dir: [-1, 0] } };
  };
  const zonesOf = (p, { n, h, g, w, z = 0 }) => {
    const out = [];
    let k = n;
    for (const f of p.flights) {
      for (let i = 0; i < f.n - 1; i++) out.push({ what: "Step " + (k - 1 - i), up: true, at: [f.at[0] + f.dir[0] * (i + 0.5) * g, f.at[1] + f.dir[1] * (i + 0.5) * g], y: f.top - (i + 1) * h, size: [w, TALL, g], mid: true, dir: f.dir });
      k -= f.n;
    }
    if (p.landing) out.push({ what: "landing", up: true, at: p.landing.at, y: p.landing.y, size: [p.landing.size[1], TALL, p.landing.size[0]], mid: true, dir: [1, 0] });
    out.push({ what: "before first step", at: p.foot.at, y: 0, size: [w, TALL, CLEAR], dir: p.foot.dir }, { what: "after last step", at: [0, z], y: n * h, size: [w, TALL, CLEAR], dir: [-1, 0] });
    return out.map(({ mid, dir, at, y, ...o }) => ({ ...o, m: [[dir[1], 0, -dir[0]], Y, [dir[0], 0, dir[1]]], t: mid ? [at[0] - dir[0] * o.size[2] / 2, y, at[1] - dir[1] * o.size[2] / 2] : [at[0], y, at[1]] }));
  };

  const highOf = (asm, r, x) => {
    if (x === API.ground) return 0;
    if (Array.isArray(x)) return x[1];
    const p = x instanceof Piece ? x : x instanceof Spot && x.d === WORDS.top && !x.turns.length ? x.piece : null;
    if (p) { const f = p.seen(asm); return f.t[1] + f.s * p.sup(Fr.dirBack(f, Y)); }
    if (x instanceof Spot) return x.find(asm).p[1];
    K.badRule(asm, r, "First endpoint must be the lower floor, its .top or ground");
  };
  const spread = (asm, x) => {
    const p = x instanceof Piece ? x : x instanceof Spot ? x.piece : null, f = p?.seen(asm);
    return f && ((d) => V.dot(f.t, d) + f.s * p.sup(Fr.dirBack(f, d)));
  };

  const ends = (asm, r) => {
    const [, b] = r.ends, bad = (t) => K.badRule(asm, r, t);
    if (!(b instanceof Line)) bad("Second endpoint must be an upper floor stairwell like upper.hole(\"stairwell\") or an edge like upper.edge(\"top\", \"front\")");
    const g = b.piece.seen(asm), l = b.line();
    if (!l.mouth) {
      const d = (b.sides ?? []).map((s) => V.norm(Fr.dir(g, s))), out = d.find((s) => Math.abs(s[1]) < 0.01);
      if (!out || !d.some((s) => s[1] > 0.99)) bad("Use the upper edge: .edge(\"top\", \"front\")");
      return [{ at: Fr.point(g, l.p), u: out }];
    }
    if (Math.abs(Fr.dir(g, l.out)[1]) < 0.99) bad("The stairwell must cut vertically through the floor");
    const ways = l.ways.map((w) => V.norm(Fr.dir(g, w))), size = l.size.map((v) => v * g.s), side = r.side === undefined ? null : WORDS[r.side], top = [l.mouth, l.other].map((p) => Fr.point(g, p)).sort((p, q) => q[1] - p[1])[0];
    if (r.side !== undefined && (!side || side[1])) bad("side specifies the arrival side: left, right, front or back");
    if (side && !ways.some((w) => Math.abs(V.dot(w, side)) > 0.99)) bad("side must be parallel to a stairwell edge");
    const long = size[0] >= size[1] ? 0 : 1;
    return (side ? [side] : [ways[long], neg(ways[long]), ways[1 - long], neg(ways[1 - long])]).map((s) => { const i = ways.findIndex((w) => Math.abs(V.dot(w, s)) > 0.99); return { at: V.add(top, V.mul(s, size[i] / 2)), u: neg(s), across: size[1 - i], long: size[i] }; });
  };

  K.stair = (asm, r) => {
    const bad = (t) => K.badRule(asm, r, t), num = (k, dflt, least) => K.numOf(asm, r, k, dflt, least), low = highOf(asm, r, r.ends[0]), name = r.name ?? "楼梯", rims = ends(asm, r), rise = rims[0].at[1] - low, floor = spread(asm, r.ends[0]);
    if (rise < 0.25) bad("Rise is only " + cm(rise) + ". No stairs needed. Specify the lower floor first and upper floor second");
    if (r.turn !== undefined && !["none", "L", "U"].includes(r.turn)) bad("turn must be \"L\" (one turn), \"U\" (switchback) or \"none\" (straight). Omit for automatic selection");
    const cross = Math.min(...rims.map((x) => x.across ?? Infinity)), width = num("width", cross === Infinity || cross >= 1.86 ? 0.9 : Math.min(cross - 0.04, 1.2), 0.2);
    if (rims.every((x) => width > (x.across ?? Infinity) + 1e-6)) bad("Stair width " + cm(width) + " exceeds stairwell width " + cm(Math.max(...rims.map((x) => x.across))));
    const best = Math.max(2, Math.round(rise / 0.17)), counts = r.steps ? [r.steps] : [best, best - 1, best - 2].filter((n) => n > 1 && rise / n <= 0.19 + 1e-6 || n === best), kinds = r.turn === "none" ? ["直"] : r.turn ? [r.turn] : ["直", "L", "U"];
    const kids = asm.kids.filter((k) => !k.hidden), on = kids.map((k) => { const f = k.seen(asm); return { key: K.bodyOf(k).key, frame: { m: f.m, t: f.t, s: f.s, flip: f.flip } }; });
    const tries = [];
    for (const [ri, rim] of rims.entries()) if (!(width > rim.across + 1e-6)) for (const [ni, n] of counts.entries()) {
      const h = rise / n, easy = API.clamp(0.63 - 2 * h, 0.24, 0.32);
      for (const kind of kinds) {
        const slack = Math.max(0, ((rim.across ?? width) - width) / 2 - 0.02), shifts = kind === "直" || slack < 0.05 ? [0] : [slack, -slack];
        if (n < 6 && kind !== "直") continue;
        for (const g of r.run ? [r.run / (n - 1)] : (kind === "直" ? [0, 0.25, 0.5, 0.75, 1] : [0, 1]).map((k) => API.lerp(easy, 0.24, k)).filter((v, i, l) => !i || l[i - 1] - v > 0.004)) for (const z of shifts) for (const side of kind === "直" ? [1] : [1, -1]) {
          const ups = kind === "直" ? [n] : kind === "U" ? [Math.floor(n / 2), Math.ceil(n / 2) + 1] : Array.from({ length: n - 5 }, (_, i) => i + 3);
          for (const up of ups) tries.push({ rim, kind, n, up, h, g, w: width, side, z, cost: ri * 0.05 + ni * 0.04 + { 直: 0, U: 0.3, L: 0.38 }[kind] + (easy - g) * 2 + Math.abs(up - n / 2) * 0.004 });
        }
      }
    }
    const frame = ({ rim }) => ({ ...Fr.ID, m: [rim.u, Y, V.cross(rim.u, Y)], t: [rim.at[0], low, rim.at[2]] });
    const weigh = (l) => {
      for (const t of l) {
        const f = frame(t);
        t.plan = draw(t);
        t.zones = zonesOf(t.plan, t).map((z) => K.zoned(f, z, ""));
        t.out = floor ? Math.max(0, Math.max(0, ...t.zones.filter((z) => z.what !== "after last step").flatMap((z) => [-1, 1].flatMap((s) => [0.02, z.size[2] - 0.02].map((d) => { const p = V.add(V.add(z.t, V.mul(z.m[0], s * (z.size[0] / 2 - 0.02))), V.mul(z.m[2], z.what === "before first step" ? Math.min(d, 0.3) : d)); return Math.max(...[X, [0, 0, 1], neg(X), [0, 0, -1]].map((q) => V.dot(p, q) - floor(q))); })))) - 0.02) : 0;
      }
      if (l.some((t) => !t.out)) l = l.filter((t) => !t.out);
      const sets = l.map((t) => t.zones), got = K.tellOff("__feel", { op: "room", on, zones: sets.flat() });
      let k = 0;
      l.forEach((t, i) => {
        t.stops = sets[i].map((z) => [z, got[k++]]);
        t.score = t.cost + (t.out > 0 ? 9 + t.out * 8 : 0) + t.stops.reduce((s, [z, g]) => s + (g ? 1 + (z.up ? TALL - g[0] : CLEAR - g[0]) : 0), 0);
      });
      return l;
    };
    const first = tries.filter((t) => t.kind === kinds[0]), clean = (l) => l.filter((t) => t.score < 1).sort((a, b) => a.score - b.score)[0], all = weigh(first);
    const pick = clean(all) ?? (kinds.length > 1 ? clean(weigh(tries.filter((t) => t.kind !== kinds[0]))) : null) ?? tries.filter((t) => t.score !== undefined).sort((a, b) => a.score - b.score || a.cost - b.cost)[0];
    const { n: steps, h: riser, g: tread, kind, plan, up } = pick, run = plan.flights.reduce((s, f) => s + (f.n - 1) * tread, 0), told = [], straight = all[0], block = (t) => t.stops.find(([, g]) => g);
    if (kind !== "直" && !r.turn) { const [z, g] = block(straight) ?? []; told.push("A straight flight requires a horizontal run of " + m2((straight.n - 1) * straight.g) + "; " + (z ? z.what + " is blocked by " + kids[g[1]].name : "it extends beyond " + K.labelOf(r.ends[0])) + ". Switched to " + kind + " shape: upper flight " + (up - 1) + " steps, landing, lower flight " + (steps - up - 1) + " steps"); }
    if (pick.out > 0) told.push("Stair foot extends beyond " + K.labelOf(r.ends[0]) + " " + m2(pick.out + 0.02) + ". Set run, change side to the opposite end or let turn be selected automatically");
    if (riser > 0.2) told.push("Riser height " + cm(riser) + " exceeds the 20 cm step limit. Use at least " + Math.ceil(rise / 0.2) + " steps");
    if (riser < 0.12) told.push("Riser height is only " + cm(riser) + ", a trip hazard. Use at most " + Math.floor(rise / 0.12) + " steps");
    if (tread < 0.22) told.push("Tread depth " + cm(tread) + " leaves too little footing. Minimum horizontal run: " + m2(0.22 * (steps - 1)));
    if (tread > 0.36) told.push("Tread depth " + cm(tread) + " is too long for one step. Maximum horizontal run: " + m2(0.36 * (steps - 1)));
    const s = { name, plan, rise, run, width, steps, riser, tread, turn: kind === "直" ? "none" : kind, guard: r.guard, ...(r.mat && { mat: r.mat }) }, piece = r.make ? r.make(s) : K.stairs(s);
    if (piece instanceof Piece) piece.zones = zonesOf(plan, pick);
    return { piece, frame: frame(pick), told, note: (kind === "直" ? "" : kind + " shape, ") + steps + " steps, rise " + cm(riser) + ", tread depth " + cm(tread) + ", horizontal run " + m2(run) };
  };
})();

"use strict";
(() => {
  const { V, Fr, X, Y, Z } = K;
  const neg = (v) => V.mul(v, -1), m2 = (v) => +v.toFixed(2) + " m";
  const lie = (p, at = [0, 0, 0], m) => Object.assign(p, { how: (_, f) => ({ ...f, t: at, ...(m && { m }) }) });
  const WALL = { color: "#e6dfd2", rough: 0.85 }, TILE = { color: "#8c4634", rough: 0.8 }, ZINC = { color: "#8f979c", metal: 0.9, rough: 0.4 };
  const near = (a, b) => Math.abs(a - b) < 2e-3;

  const outline = (asm, r, box) => {
    const w = asm.world(), loops = r.ends.flatMap((p) => {
      const f = p.seen(asm), top = f.t[1] + f.s * p.sup(Fr.dirBack(f, Y)), low = f.t[1] - f.s * p.sup(Fr.dirBack(f, neg(Y)));
      return p.section({ axis: "y", at: Fr.point(w, [0, top - Math.min(0.02, (top - low) * 0.2), 0])[1] }).loops.map((l) => l.map(([x, z]) => { const q = Fr.pointBack(w, [x, 0, z]); return [q[0], q[2]]; }));
    }).filter((l) => l.length > 2);
    const flat = loops.every((l) => l.every((p, i) => { const q = l[(i + 1) % l.length], d = [Math.abs(p[0] - q[0]), Math.abs(p[1] - q[1])]; return Math.min(...d) < 2e-3 || Math.max(...d) < 0.03; }));
    const grid = [0, 1].map((k) => loops.flatMap((l) => l.map((p) => p[k])).sort((a, b) => a - b).filter((v, i, l) => !i || v - l[i - 1] > 2e-3)), n = grid.map((g) => g.length - 1);
    if (!flat || n.some((c) => c < 1 || c > 60)) return { odd: !flat, rects: [box] };
    const inside = (x, y) => loops.reduce((s, l) => s !== l.reduce((t, a, i) => { const b = l[(i + 1) % l.length]; return a[1] > y !== b[1] > y && x < a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) ? !t : t; }, false) , false);
    const wall = Array.from({ length: n[0] }, (_, i) => Array.from({ length: n[1] }, (_, j) => loops.some((l) => l.reduce((t, a, k) => { const b = l[(k + 1) % l.length], x = (grid[0][i] + grid[0][i + 1]) / 2, y = (grid[1][j] + grid[1][j + 1]) / 2; return a[1] > y !== b[1] > y && x < a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) ? !t : t; }, false)) && (r.ends.length > 1 || inside((grid[0][i] + grid[0][i + 1]) / 2, (grid[1][j] + grid[1][j + 1]) / 2))));
    const out = wall.map((c) => c.map(() => false)), todo = [];
    const visit = (i, j) => { if (i >= 0 && j >= 0 && i < n[0] && j < n[1] && !wall[i][j] && !out[i][j]) { out[i][j] = true; todo.push([i, j]); } };
    for (let i = 0; i < n[0]; i++) { visit(i, 0); visit(i, n[1] - 1); }
    for (let j = 0; j < n[1]; j++) { visit(0, j); visit(n[0] - 1, j); }
    while (todo.length) { const [i, j] = todo.pop(); [[i + 1, j], [i - 1, j], [i, j + 1], [i, j - 1]].forEach(([a, b]) => visit(a, b)); }
    const full = out.map((c) => c.map((v) => !v)), area = (i, j) => (grid[0][i + 1] - grid[0][i]) * (grid[1][j + 1] - grid[1][j]);
    let sum = 0, thin = 0;
    full.forEach((c, i) => c.forEach((v, j) => { if (v) { sum += area(i, j); thin += wall[i][j] ? area(i, j) : 0; } }));
    if (thin > sum * 0.98 && sum < (box[1] - box[0]) * (box[3] - box[2]) * 0.45) return { rects: [box] };
    const big = [];
    for (let i0 = 0; i0 < n[0]; i0++) for (let j0 = 0; j0 < n[1]; j0++) if (full[i0][j0]) {
      let j1 = n[1];
      for (let i1 = i0; i1 < n[0] && full[i1][j0]; i1++) {
        let j = j0;
        while (j < j1 && full[i1][j]) j++;
        j1 = j;
        big.push({ cells: [i0, i1 + 1, j0, j1], rect: [grid[0][i0], grid[0][i1 + 1], grid[1][j0], grid[1][j1]] });
      }
    }
    const size = ({ rect: [a, b, c, d] }) => (b - a) * (d - c), left = full.map((c) => [...c]), rects = [];
    const fresh = ({ cells: [a, b, c, d] }) => { let s = 0; for (let i = a; i < b; i++) for (let j = c; j < d; j++) s += left[i][j] ? area(i, j) : 0; return s; };
    while (rects.length < 8) {
      const best = big.map((q) => [fresh(q), q]).sort((p, q) => q[0] - p[0] || size(q[1]) - size(p[1]))[0];
      if (!best || best[0] < sum * 0.01) break;
      const own = big.filter((q) => fresh(q) >= best[0] - 1e-9).sort((p, q) => size(q) - size(p))[0], [a, b, c, d] = own.cells;
      rects.push(own.rect);
      for (let i = a; i < b; i++) for (let j = c; j < d; j++) left[i][j] = false;
    }
    return { rects };
  };

  const shed = ({ half, a, z, ends, eave, verge, k, tall, low, deep = 0, more = 0 }) => {
    const b = half + eave, zs = ends.map((g, i) => { const s = i ? 1 : -1; return z[i] + s * (g ? verge + more : eave); }), top = -eave * k + tall, peak = half * k + tall, rx = ends.map((g, i) => zs[i] + (g ? 0 : (i ? -1 : 1) * b));
    if (rx[0] > rx[1]) rx.fill(ends[0] === ends[1] ? (rx[0] + rx[1]) / 2 : ends[0] ? zs[0] : zs[1]);
    const rim = (y) => [[-b, y, zs[0]], [b, y, zs[0]], [b, y, zs[1]], [-b, y, zs[1]]], pos = [...rim(low - deep), ...rim(top), [0, peak, rx[0]], [0, peak, rx[1]]], quad = (p, q, r, s) => [p, q, r, p, r, s];
    const tris = [...quad(0, 1, 2, 3), ...quad(0, 4, 5, 1), ...quad(1, 5, 6, 2), ...quad(2, 6, 7, 3), ...quad(3, 7, 4, 0), 4, 8, 5, 6, 9, 7, ...quad(5, 8, 9, 6), ...quad(7, 9, 8, 4)];
    return lie(API.solid("坡", { pos, tris }), a.t, a.m);
  };
  const cups = (seg, { low, r, mat }) => {
    const long = V.len(V.sub(seg.b, seg.a)), z = V.norm(V.sub(seg.b, seg.a)), x = V.cross(Y, z), s = V.dot(x, seg.out) > 0 ? 1 : -1, mid = V.mul(V.add(seg.a, seg.b), 0.5);
    const arc = (q, from, to) => Array.from({ length: 13 }, (_, i) => { const a = from + (to - from) * i / 12; return [s * r + q * API.cosd(a), q * API.sind(a)]; });
    const parts = [lie(API.plate("槽" + "一二三四五六七八九十"[seg.nth % 10], [...arc(r, 180, 360), ...arc(r - 0.003, 360, 180)], { depth: long, round: 0 }).look(mat)), ...[1, -1].map((e) => lie(API.plate("堵头", arc(r, 180, 360), { depth: 0.003, round: 0 }).look(mat), [0, 0, e * (long / 2 + 0.0015)])), ...(long > 0.8 ? [1, -1] : [0]).map((e) => Object.assign(API.cyl("落水斗", { radius: r * 0.62, height: 0.07 }).look(mat).center([s * r, -r - 0.03, e * (long / 2 - 0.16)]), { mouth: true }))];
    return lie(API.group("檐沟", parts), [mid[0], low, mid[2]], [x, Y, z]);
  };
  const valley = ({ at, dir, long, y, k, mat }) => {
    const s = 0.09, lift = 0.004, row = (t) => [[t, 0, 0], [t + s, s, 0], [t, s, 1]].map(([u, more, side], i) => { const [a, b] = i === 1 ? [t + s, t] : i === 2 ? [t, t + s] : [t, t]; return [at[0] + dir[0] * a, y + k * (i ? t + s : t) + lift, at[1] + dir[1] * b]; });
    const [p, q] = [row(0), row(long)], up = [...p, ...q], pos = [...up.map((v) => V.sub(v, [0, 0.003, 0])), ...up], flip = dir[0] * dir[1] < 0, tris = [];
    const quad = (a, b, c, d) => tris.push(...(flip ? [a, c, b, a, d, c] : [a, b, c, a, c, d]));
    quad(6, 9, 10, 7); quad(6, 8, 11, 9); quad(0, 1, 4, 3); quad(0, 3, 5, 2); quad(1, 7, 10, 4); quad(2, 5, 11, 8);
    quad(0, 6, 7, 1); quad(0, 2, 8, 6); quad(3, 4, 10, 9); quad(3, 9, 11, 5);
    return lie(API.solid("斜沟", { pos, tris }).look(mat));
  };

  K.roofs = ({ name, rects, along, pitch, eave, verge, thick, shape, wall, gutter, mat = TILE, gable = WALL }) => {
    const k = API.tand(pitch), tall = thick / API.cosd(pitch), parts = [], hip = shape === "hip", low = hip ? 0 : -eave * k, soffit = hip ? thick - (-eave * k + tall) : 0, valleys = [];
    if (shape === "flat") {
      parts.push(...rects.map(([a, b, c, d]) => lie(API.box("屋面", [b - a + eave * 2, thick, d - c + eave * 2]), [(a + b) / 2, thick / 2, (c + d) / 2])));
      const all = parts.length > 1 ? API.union("屋面", parts.splice(0)) : parts.pop();
      return { piece: API.group(name, [all.look(mat)]), ridges: 0, valleys: 0, peak: thick };
    }
    const bars = rects.map((q) => { const [w, d] = [q[1] - q[0], q[3] - q[2]], x = rects.length > 1 || along === undefined ? w > d + 1e-6 || Math.abs(w - d) <= 1e-6 && along !== "front" && along !== "back" : hip ? w >= d : along === "left" || along === "right"; return { q, x, half: (x ? d : w) / 2, a: { m: x ? Fr.basis(Y, X) : Fr.ID.m, t: [(q[0] + q[1]) / 2, 0, (q[2] + q[3]) / 2] }, z: [-(x ? w : d) / 2, (x ? w : d) / 2] }; });
    const covers = (q, x, z) => x > q[0] + 1e-3 && x < q[1] - 1e-3 && z > q[2] + 1e-3 && z < q[3] - 1e-3;
    for (const b of bars) b.ends = [0, 1].map((i) => { const s = i ? 1 : -1, p = V.add(b.a.t, V.mul(b.a.m[2], b.z[i] - s * Math.min(0.3, b.half / 2))), side = V.mul(b.a.m[0], b.half * 0.98); return !hip && !bars.some((o) => o !== b && [1, 0, -1].some((e) => { const c = V.add(p, V.mul(side, e)); return covers(o.q, c[0], c[2]); })); });
    const how = { eave, verge, k, tall, low };
    const peel = (b, more) => shed({ ...b, ...how, ...more });
    if (hip) parts.push((bars.length > 1 ? API.union("屋面", bars.map((b) => peel(b, { tall: thick + eave * k }))) : peel(bars[0], { tall: thick + eave * k }).named("屋面")).look(mat));
    else {
      parts.push(API.subtract("屋面", bars.length > 1 ? API.union("外", bars.map((b) => peel(b))) : peel(bars[0]), bars.map((b) => peel(b, { tall: 0, deep: 1, more: 0.1 }))).look(mat));
      for (const b of bars) b.ends.forEach((g, i) => g && parts.push(lie(API.plate("山墙", [[-b.half, 0], [b.half, 0], [0, b.half * k]], { depth: wall, round: 0 }).look(gable), V.add(b.a.t, V.mul(b.a.m[2], b.z[i] - (i ? 1 : -1) * wall / 2)), b.a.m)));
    }
    const rise = hip ? thick : -eave * k + tall, lip = hip ? thick * 0.5 : -eave * k + tall * 0.35, xs = [...new Set(rects.flatMap((q) => [q[0], q[1]]))].sort((a, b) => a - b), zs = [...new Set(rects.flatMap((q) => [q[2], q[3]]))].sort((a, b) => a - b), solidAt = (x, z) => rects.some((q) => covers(q, x, z));
    const eps = 0.01, corner = (x, z) => [[1, 1], [1, -1], [-1, 1], [-1, -1]].filter(([i, j]) => solidAt(x + i * eps, z + j * eps));
    for (const x of xs) for (const z of zs) {
      const c = corner(x, z);
      if (c.length !== 3) continue;
      const gone = [[1, 1], [1, -1], [-1, 1], [-1, -1]].find((q) => !c.some((p) => p[0] === q[0] && p[1] === q[1])), dir = [-gone[0], -gone[1]], reach = Math.min(...bars.filter((b) => covers([b.q[0] - 1e-2, b.q[1] + 1e-2, b.q[2] - 1e-2, b.q[3] + 1e-2], x, z)).map((b) => b.half));
      valleys.push(valley({ at: [x + gone[0] * eave, z + gone[1] * eave], dir, long: eave + reach - 0.09, y: rise, k, mat: ZINC }));
    }
    parts.push(...valleys);
    if (gutter) {
      const segs = [], ended = (x, z, d) => !hip && bars.some((b) => b.ends.some((g, i) => { if (!g) return false; const c = V.add(b.a.t, V.mul(b.a.m[2], b.z[i])), n = V.mul(b.a.m[2], i ? 1 : -1); return V.dot(n, d) > 0.9 && near(V.dot([x, 0, z], n), V.dot(c, n)) && Math.abs(V.dot(V.sub([x, 0, z], c), b.a.m[0])) < b.half; }));
      const scan = (us, vs, put, d) => us.forEach((u) => { let from = null; for (let i = 0; i < vs.length; i++) { const mid = i < vs.length - 1 && (vs[i] + vs[i + 1]) / 2, p = mid !== false && put(u, mid), on = p && solidAt(p[0] - d[0] * eps, p[2] - d[2] * eps) && !solidAt(p[0] + d[0] * eps, p[2] + d[2] * eps) && !ended(p[0], p[2], d); if (on && from === null) from = vs[i]; if (!on && from !== null) { segs.push({ from: put(u, from), to: put(u, vs[i]), d }); from = null; } } });
      for (const s of [1, -1]) { scan(xs, zs, (u, v) => [u, 0, v], [s, 0, 0]); scan(zs, xs, (u, v) => [v, 0, u], [0, 0, s]); }
      for (const [nth, { from, to, d }] of segs.entries()) {
        const t = V.norm(V.sub(to, from)), grow = (p, o) => { const c = corner(p[0], p[2]).length, side = V.add(p, V.mul(d, -0.05)); return c === 3 ? -eave - gutter * 2 - 0.004 : ended(side[0], side[2], o) ? verge : eave; };
        const [a, b] = [V.add(from, V.mul(t, -grow(from, neg(t)))), V.add(to, V.mul(t, grow(to, t)))];
        if (V.dot(V.sub(b, a), t) > 0.3) parts.push(cups({ a: V.add(a, V.mul(d, eave)), b: V.add(b, V.mul(d, eave)), out: d, nth }, { low: lip, r: gutter, mat: ZINC }));
      }
    }
    const mouths = parts.filter((p) => p.name === "檐沟").flatMap((g) => g.kids.filter((c) => c.mouth));
    return { piece: API.group(name, parts, mouths.length ? { spots: Object.fromEntries(mouths.map((p, i) => ["落水口#" + (i + 1), p.bottom])) } : {}), ridges: bars.length, valleys: valleys.length, peak: Math.max(...bars.map((b) => b.half)) * k + (hip ? thick + eave * k : tall) };
  };

  K.roof = (asm, r) => {
    const bad = (t) => K.badRule(asm, r, t), num = (k, dflt, least) => K.numOf(asm, r, k, dflt, least), told = [];
    const size = [X, Y, Z].map((d) => [neg(d), d].map((e) => Math.max(...r.ends.map((p) => { const f = p.seen(asm); return V.dot(f.t, e) + f.s * p.sup(Fr.dirBack(f, e)); })))), box = [-size[0][0], size[0][1], -size[2][0], size[2][1]], top = size[1][1];
    if (r.along !== undefined && !["left", "right", "front", "back"].includes(r.along)) bad("along specifies the ridge direction: left, right, front or back");
    const shape = r.shape ?? "gable", pitch = shape === "flat" ? 0 : num("pitch", 32, 1), eave = num("eave", 0.4), thick = num("thick", 0.14, 0.001);
    if (!["gable", "hip", "flat"].includes(shape)) bad("shape must be gable, hip or flat");
    if (pitch > 75) bad("pitch cannot exceed 75 degrees");
    const { rects, odd } = outline(asm, r, box);
    if (odd) told.push("Only axis-aligned plans are supported. Using a single roof over the bounding rectangle");
    const s = { name: r.name ?? "屋顶", rects, along: r.along, pitch, eave, verge: num("verge", shape === "gable" ? 0.25 : eave), thick, shape, wall: num("wall", 0.2, 0.01), gutter: r.gutter, ...(r.mat && { mat: r.mat }), ...(r.gable && { gable: r.gable }) };
    const got = r.make ? { piece: r.make({ ...s, span: Math.min(box[1] - box[0], box[3] - box[2]), long: Math.max(box[1] - box[0], box[3] - box[2]) }) } : K.roofs(s), k = API.tand(pitch);
    return { piece: got.piece, frame: { ...Fr.ID, t: [0, top, 0] }, told, note: (rects.length > 1 ? rects.length + " ridges, " + (got.valleys ?? 0) + " valleys, " : "") + "eave height " + m2(top - (shape === "gable" ? eave * k : 0)) + (pitch && got.peak ? ", ridge height " + m2(top + got.peak) + ", pitch " + pitch + " degrees" : "") };
  };
})();

"use strict";
(() => {
  const { V, Fr, X, Y, Z, WORDS, Piece, Spot, Line } = K;
  const neg = (v) => V.mul(v, -1), cm = (v) => +(v * 100).toFixed(1) + " cm", m2 = (v) => +v.toFixed(2) + " m", spot = (p) => "[" + p.map((x) => +x.toFixed(3)).join(", ") + "]";
  const bad = (asm, r, t) => { throw new Error(K.say(asm) + " " + K.toldRule(r) + ": " + t); };
  const num = (asm, r, k, dflt, least = 0) => {
    const v = r[k] ?? dflt;
    if (!Number.isFinite(v) || v < least) bad(asm, r, k + " requires a " + (least > 0 ? "positive " : "") + "number, got " + r[k]);
    return v;
  };

  Object.assign(K, { badRule: bad, numOf: num });

  const slot = (asm, r) => {
    const x = r.ends[1], q = x instanceof Line ? x.line() : null;
    if (!q?.mouth) bad(asm, r, "Second endpoint must be a hole made by subtract, e.g. wall.hole(\"window\")");
    const up = Math.abs(q.out[1]) > 0.9, ax = up ? [X, Z] : [V.norm(V.cross(Y, q.out)), Y], round = q.size[0] === q.size[1] && q.r > 0;
    const size = ax.map((a) => { const i = q.ways.findIndex((w) => Math.abs(V.dot(w, a)) > 0.999); return round ? q.size[0] : i < 0 ? bad(asm, r, "fit requires an axis-aligned hole, not a slanted cut") : q.size[i]; });
    const out = up ? (q.out[1] > 0 ? "top" : "bottom") : "front", pairs = up ? [["left", "right"], ["front", "back"]] : [["left", "right"], ["top", "bottom"]], deep = up ? (q.out[1] > 0 ? ["top", "bottom"] : ["bottom", "top"]) : ["front", "back"];
    const g = r.gap ?? 0, some = typeof g === "object", words = [...pairs.flat(), ...deep], odd = some && Object.keys(g).find((k) => !words.includes(k));
    if (odd) bad(asm, r, "Unknown gap key " + odd + ". For this hole use " + words.join(", ") + " (relative to the inserted part)");
    return { q, up, ax, size, out, pairs, deep, some, g, of: (w) => (some ? g[w] : pairs.flat().includes(w) ? g : undefined) };
  };
  K.fitMade = (asm, r) => {
    const s = slot(asm, r), k = r.ends[1].piece.size, room = s.size.map((v, i) => (v - s.pairs[i].reduce((t, w) => t + (s.of(w) ?? 0), 0)) * k), deep = (s.q.depth - s.deep.reduce((t, w) => t + (s.of(w) ?? 0), 0)) * k;
    if (Math.min(...room, deep) <= 0) bad(asm, r, "Gaps exceed the hole size");
    const p = r.ends[0](s.up ? { width: room[0], depth: room[1], height: deep } : { width: room[0], height: room[1], depth: deep });
    if (!(p instanceof Piece)) bad(asm, r, "A function as the first argument must return a part: ({ width, height, depth }) => …");
    return p;
  };
  K.fitSeat = (asm, r, body, rough) => {
    const s = slot(asm, r), p = r.ends[0], host = body(asm, r.ends[1].piece), me = body(asm, p), g = p.seen(me), f = r.ends[1].piece.seen(host), k = p.size * (me === p ? 1 : me.size), big = me === p ? me.size : me.size * g.s, unit = f.s * host.size;
    const wide = (d) => (p.sup(d) + p.sup(neg(d))) * big, near = 5e-4;
    const off = s.size.map((z, i) => {
      const [a, b] = s.pairs[i], e = wide(WORDS[a]), all = z * unit, [ga, gb] = [s.of(a), s.of(b)], what = i ? (s.up ? "depth" : "height") : "width", free = all - e - (ga ?? 0) - (gb ?? 0);
      if (free < -near) bad(asm, r, "Part does not fit: " + p.name + " " + what + " " + cm(e) + ", opening " + cm(all) + (ga || gb ? ", available after both gaps " + cm(all - (ga ?? 0) - (gb ?? 0)) : "") + ", excess " + cm(-free));
      if (s.some && ga !== undefined && gb !== undefined && free > near) bad(asm, r, "Inconsistent gaps: " + a + " gap " + cm(ga) + ", " + b + " gap " + cm(gb) + " leaves " + cm(free) + " unused. Set the " + what + " to " + cm(e + free) + " or specify only one side");
      return !s.some || ga === undefined && gb === undefined ? 0 : ga !== undefined ? all / 2 - ga - e / 2 : gb + e / 2 - all / 2;
    });
    const thick = wide(WORDS[s.out]), hole = s.q.depth * unit, [fa, fb] = s.deep.map((w) => (s.some ? s.g[w] : undefined)), set = fa !== undefined ? fa : fb !== undefined ? hole - fb - thick : s.q.through ? (hole - thick) / 2 : 0;
    if (!s.q.through && set + thick > hole + near) bad(asm, r, "Too deep: " + p.name + " depth " + cm(thick) + (set ? ", inset " + cm(set) : "") + ", hole depth only " + cm(hole));
    const d = WORDS[s.out], face = V.add(p.mid, V.mul(d, p.sup(d) - V.dot(p.mid, d))), at = s.ax.reduce((t, a, i) => V.add(t, V.mul(a, off[i] / unit)), V.add(s.q.mouth, V.mul(s.q.out, -set / unit)));
    const put = (b, h, pt, dir) => { const w = rough(b), l = Fr.point(h, pt); return { body: asm.kids.indexOf(b), kind: "face", p: Fr.point(w, l), d: V.norm(Fr.dir(w, Fr.dir(h, dir))), r: 0 }; };
    return [put(me, g, face, d), put(host, f, at, s.q.out)];
  };

  const ending = (asm, r, x, other) => {
    if (typeof x === "string") {
      const l = [...K.named(asm.kids)], [head, kid] = l.map(([p, n]) => [n, p]).filter(([n]) => x.startsWith(n + ".")).sort((a, b) => b[0].length - a[0].length)[0] ?? [];
      if (!kid) bad(asm, r, "No such endpoint: " + x + ". Use \"roof.drain\" (part name and port name). Parts: " + l.map(([, n]) => n).join(", "));
      const tail = x.slice(head.length + 1), have = Object.keys(kid.spots ?? {}).filter((n) => n === tail || n.replace(/#.*$/, "") === tail), got = have.length ? have.map((n) => kid.spot(n)) : WORDS[tail] ? [kid[tail]] : [];
      if (!got.length) bad(asm, r, head + " has no port named " + tail + (kid.spots ? ". Available: " + Object.keys(kid.spots).join(", ") : ""));
      const ends = got.map((s) => ending(asm, r, s)), to = typeof other === "string" ? null : ending(asm, r, other).p;
      return to ? ends.sort((a, b) => V.len(V.sub(a.p, to)) - V.len(V.sub(b.p, to)))[0] : ends[0];
    }
    if (Array.isArray(x)) return { p: x, name: spot(x) };
    if (x instanceof Piece || !(x instanceof Spot || x?.find)) bad(asm, r, "Specify a connection point: tank.hole(\"outlet\"), tank.top, .spot(name) or [x, y, z]");
    const a = x.find(asm);
    let q = x.piece;
    while (q && q.parent !== asm) q = q.parent;
    return { p: a.p, d: a.n, own: q, name: K.labelOf(x) };
  };
  const route = (asm, r) => {
    const [a, b] = [ending(asm, r, r.ends[0], r.ends[1]), ending(asm, r, r.ends[1], r.ends[0])], radius = num(asm, r, "radius", 0.01, 1e-4), bend = num(asm, r, "bend", radius * 3), clear = num(asm, r, "clear", 0.01), name = r.name ?? "管";
    if (bend < radius) bad(asm, r, "bend (bend radius) cannot be smaller than radius");
    r.tied = [a.own, b.own].filter(Boolean);
    const list = [...asm.kids.filter((k) => !k.hidden), ...K.flat(r.avoid)], lines = [[], [], []];
    const on = list.map((k) => { const f = k.seen(asm); return { key: K.bodyOf(k).key, frame: { m: f.m, t: f.t, s: f.s, flip: f.flip } }; });
    for (const k of list) for (const h of k.holes()) {
      const f = k.seen(asm), l = h.line(), at = Fr.point(f, l.p), d = Fr.dir(f, l.out), i = d.findIndex((v) => Math.abs(v) > 0.999);
      if (i >= 0) at.forEach((v, j) => { if (j !== i) lines[j].push(v); });
    }
    const out = K.tellOff("__feel", { op: "route", on, r: radius, bend, clear, loose: r.loose === true, lines, ends: [a, b].map(({ p, d, own }) => ({ p, d, own: own ? list.indexOf(own) : undefined })) }), who = (i) => list[i]?.name ?? "nearby object", both = radius * 2 + clear * 2;
    if (out.why === "buried") bad(asm, r, [a, b][out.end].name + " endpoint is buried in " + who(out.who));
    if (out.why === "mouth") bad(asm, r, "Outlet too close: after " + cm(out.have) + " the pipe hits " + who(out.who) + "(" + spot(out.at) + "). Straight run required: " + cm(out.want) + " before turning");
    if (out.why === "bend") bad(asm, r, "Cannot bend at " + spot(out.at) + ". Maximum radius " + cm(out.have) + ", required " + cm(out.want) + ", short by " + cm(out.want - out.have));
    if (out.why === "narrow") bad(asm, r, "Cannot pass: narrowest point at " + spot(out.at) + ", " + (out.with === null || out.with === undefined || out.with === out.who ? who(out.who) + ": " : who(out.who) + " and " + who(out.with) + ": ") + "clear width " + cm(out.have) + ", required " + cm(both) + " (pipe diameter " + cm(radius * 2) + ", clearance per side " + cm(clear) + "), short by " + cm(both - out.have));
    if (out.why) bad(asm, r, "Route blocked: from " + a.name + " the closest reachable point is " + spot(out.at) + ", distance to " + b.name + " is " + m2(out.have) + ", blocked by " + who(out.who));
    const s = { name, points: out.path, radius, mat: r.mat ?? { color: "#b9c0c4", metal: 0.9, rough: 0.35 } };
    return { piece: r.make ? r.make(s) : API.tube(name, out.path, { radius, curve: false, mat: s.mat }), frame: Fr.ID, told: [], note: "length " + m2(out.long) + "," + out.bends + " bends" + (out.least === null || out.least === undefined ? "" : ", minimum clearance " + cm(out.least) + "(" + who(out.who) + ")") };
  };

  const MAKE = { stair: K.stair, roof: K.roof, route };
  K.planned = (r) => !!MAKE[r.kind];
  K.plan = (asm, quiet) => {
    const m = asm.mated, l = m.rules.filter(K.planned);
    for (const [, k] of m.made) {
      asm.kids.splice(asm.kids.indexOf(k), 1);
      m.fixed.delete(k);
      const gone = (p) => { K.all.splice(K.all.indexOf(p), 1); p.kids.forEach(gone); };
      gone(k);
    }
    m.made.clear();
    for (const r of [...l.filter((r) => r.kind !== "route"), ...l.filter((r) => r.kind === "route")]) {
      const { piece, frame, told, note } = K.glance(() => MAKE[r.kind](asm, r));
      if (!(piece instanceof Piece)) bad(asm, r, "make must return a part");
      asm.adopt([piece], "assemble");
      if (r.kind === "route") piece.afloat = true;
      Object.assign(piece, { held: asm, first: { how: () => frame, nudges: [] }, nudges: [] });
      piece.how = () => frame;
      m.fixed.add(piece);
      m.made.set(r, piece);
      r.note = note;
      if (!quiet) for (const t of told) engine.call("__warn", K.say(asm) + " " + K.toldRule(r) + ": " + t);
      K.touch(asm);
    }
  };
})();

"use strict";
(() => {
  const cli = engine.call("__vars", null) ?? {};
  const asked = new Set(), known = new Set(), numeric = new Map();
  K.readInput = () => { for (const w of K.watching) w.bad = true; };
  const UNIT = /[((]\s*(米|m|厘米|cm|毫米|mm|度|°|秒|s|%|成|倍|个|根|层|块|条|片|圈|颗|只|级|帧)\s*[))]\s*$/;
  const OWN = Symbol("tune");
  const num = (v) => typeof v === "number" && Number.isFinite(v);
  const text = (v) => (typeof v === "function" ? "a function" : JSON.stringify(v) ?? String(v));
  const plain = (v) => v && typeof v === "object" && K.record(v);
  const FIELDS = ["value", "min", "max", "step", "unit", "of", "note", "role"];

  const read = (raw, who) => {
    const d = {};
    if (plain(raw) && "value" in raw) Object.assign(d, raw);
    else if (Array.isArray(raw)) {
      const nums = raw.slice(1).filter(num), o = { value: raw[0], min: nums[0], max: nums[1], step: nums[2], of: raw.slice(1).find(Array.isArray), note: raw.slice(1).find((x) => typeof x === "string"), ...raw.slice(1).find(plain) };
      throw new Error(who + " now uses named arguments. Use: " + who.split(" ").pop() + ": " + K.lit(o));
    } else d.value = raw;
    const odd = Object.keys(d).find((k) => !FIELDS.includes(k));
    if (odd) throw new Error(who + " definition has unknown key " + odd + ". Options: " + FIELDS.join(", "));
    d.unit ??= UNIT.exec(d.note ?? "")?.[1];
    if (d.unit) d.note = (d.note ?? "").replace(UNIT, "").trim();
    const v = d.value;
    d.type = d.of ? "enum" : typeof v === "number" ? (d.step >= 1 && [v, d.min ?? 0, d.max ?? 0, d.step].every(Number.isInteger) ? "int" : "number") : typeof v === "boolean" ? "bool" : typeof v === "string" ? (/^#[0-9a-f]{6}$/i.test(v) ? "color" : "text") : K.skin(v) ? "look" : "any";
    if (Object.hasOwn(d, "role")) {
      if (typeof d.role !== "string" || !d.role || d.role.trim() !== d.role || d.role.length > 64) throw new Error(who + ".role must be a nonempty string of at most 64 characters with no leading or trailing whitespace");
      if (d.type !== "look" && d.type !== "color") throw new Error(who + ".role is only valid for look or color parameters");
    }
    if (d.min !== undefined && d.max !== undefined && !(d.min < d.max)) throw new Error(who + " minimum " + d.min + " must be below maximum " + d.max);
    if (d.of !== undefined || d.min !== undefined || d.max !== undefined) check(d, v, who + " default value");
    return d;
  };
  const span = (d) => (d.min === undefined ? (d.max === undefined ? "" : "at most " + d.max) : d.max === undefined ? "at least " + d.min : d.min + " … " + d.max);
  const wants = (d) => ({
    enum: () => "expects one of " + d.of.map(text).join(", "),
    int: () => "expects an integer" + (span(d) ? " " + span(d) : "") + (d.step > 1 ? ", step " + d.step : ""),
    number: () => "expects" + (span(d) ? " " + span(d) + (d.unit ? " " + d.unit : "") : " a number" + (d.unit ? "(" + d.unit + ")" : "")),
    bool: () => "expects true or false",
    color: () => "expects a color like \"#rrggbb\"",
    text: () => "expects a string",
    look: () => "expects a look { color: \"#8a5a30\", rough: 0.6 } or color \"#8a5a30\"",
  })[d.type]();
  const fits = (d, v) => {
    if (d.type === "enum") return d.of.includes(v);
    if (d.type === "number" || d.type === "int") return num(v) && !(v < d.min || v > d.max) && (d.type === "number" || Math.abs((v - (d.min ?? 0)) / d.step - Math.round((v - (d.min ?? 0)) / d.step)) < 1e-6);
    if (d.type === "bool") return typeof v === "boolean";
    if (d.type === "color") return typeof v === "string" && (/^#[0-9a-f]{6}$/i.test(v));
    if (d.type === "look") return K.skin(v) || typeof v === "function" || typeof v?.mat === "string";
    if (d.type === "text") return typeof v === "string";
    return true;
  };
  function check(d, v, who) {
    if (fits(d, v)) return v;
    throw new Error(who + (d.note ? "(" + d.note + ")" : "") + " " + wants(d) + ", got " + text(v));
  }
  const tint = (d, v) => (d.type === "look" && typeof v === "string" && /^#[0-9a-f]{6}$/i.test(v) ? { ...d.value, color: v, ...(d.value.name ? { name: undefined } : {}) } : v);
  const parse = (d, v) => {
    if (d.type === "look") return typeof v === "string" && v.trim().startsWith("{") ? JSON.parse(v) : tint(d, v);
    if (d.type === "bool") return { true: true, 1: true, false: false, 0: false }[String(v)] ?? v;
    if (d.type === "enum") return d.of.find((x) => String(x) === String(v)) ?? v;
    return d.type === "text" || d.type === "color" ? String(v) : v;
  };
  const tuned = (name, d, v) => (num(v) && d.min !== undefined && d.max !== undefined ? engine.call("__tune", { name, value: v, lo: d.min, hi: d.max, step: d.step }) : v);
  const given = (name, d) => {
    K.readInput();
    const now = settled(name, d);
    if (num(now)) numeric.set(name, now);
    engine.call("__param", { name, ...d, now });
    return now;
  };
  const settled = (name, d) => {
    known.add(name);
    if (!Object.hasOwn(cli, name)) return tuned(name, d, d.value);
    asked.add(name);
    return tuned(name, d, check(d, parse(d, cli[name]), "--var " + name));
  };

  K.asked = asked;
  K.schema = (defs, who) => Object.fromEntries(Object.entries(defs ?? {}).map(([k, v]) => [k, read(v, who + ": " + k)]));
  API.params = (defs) => {
    if (!plain(defs)) throw new Error("Use params({ h: { value: 0.7, min: 0.4, max: 1.2, note: \"height (m)\" }, style: { value: \"round\", of: [\"round\", \"square\"] } }) to return { h, style }");
    return Object.fromEntries(Object.entries(K.schema(defs, "params")).map(([k, d]) => [k, given(k, d)]));
  };
  API.tune = (name, o, lo, hi, step) => {
    if (typeof name !== "string") {
      if (name !== undefined && !num(name)) throw new Error("For part parameters use h: tune or h: tune(0.7); otherwise use tune(\"name\", { value: 0.7, min: 0.4, max: 1.2 })");
      return { [OWN]: true, value: name };
    }
    if (num(o)) K.renamed("tune", name, { value: o, min: lo, max: hi, step });
    if (!plain(o) || ![o.value, o.min, o.max].every(num) || o.min >= o.max) throw new Error("tune(\"" + name + "\", { value, min, max }): supply three numbers with min below max");
    return given(name, { type: "number", value: o.value, min: o.min, max: o.max, step: o.step });
  };
  API.forge.tune = API.tune;
  const models = new WeakMap();
  const factories = new WeakMap();
  const hashes = new WeakMap();
  K.bindingHash = (unit) => hashes.get(unit);
  const fingerprint = (unit, replacements) => {
    let remaining = 1024, chars = 16384, providers = 32;
    const active = new Set();
    const string = (v) => {
      if (typeof v !== "string" || (chars -= v.length) < 0) throw null;
      return v;
    };
    const keys = (v) => {
      const names = Reflect.ownKeys(v);
      if (names.length > 128) throw null;
      return names.map(string).sort();
    };
    const field = (v, k) => {
      const d = Object.getOwnPropertyDescriptor(v, k);
      if (!d?.enumerable || !("value" in d)) throw null;
      return d.value;
    };
    const value = (v, depth = 0) => {
      if (--remaining < 0 || depth > 10 || active.has(v)) throw null;
      if (v === null || num(v) || typeof v === "boolean") return v;
      if (typeof v === "string") return string(v);
      active.add(v);
      let result;
      if (Array.isArray(v)) {
        if (v.length > 128 || Reflect.ownKeys(v).length !== v.length + 1) throw null;
        result = Array.from({ length: v.length }, (_, i) => value(field(v, i), depth + 1));
      } else {
        if (!v || typeof v !== "object" || ![null, Object.prototype].includes(Object.getPrototypeOf(v))) throw null;
        result = Object.fromEntries(keys(v).map((k) => [k, value(field(v, k), depth + 1)]));
      }
      active.delete(v);
      return result;
    };
    const slots = (bound, depth) => !bound ? [] : keys(bound).map((name) => {
      const fn = bound[name], info = factories.get(fn);
      if (!info || active.has(fn) || depth > 8 || --providers < 0) throw null;
      const { id, src, defaults, own, presets, schema } = info;
      if (!string(id).trim() || !/^[a-f0-9]{1,16}$/.test(string(src)) || src === "0") throw null;
      active.add(fn);
      const preset = defaults.preset;
      const set = preset === undefined ? null : field(presets, string(preset));
      if (preset !== undefined && !plain(set)) throw null;
      const params = Object.create(null);
      for (const k of keys(own)) {
        let v = set && Object.hasOwn(set, k) ? field(set, k) : own[k];
        if (k !== "preset" && Object.hasOwn(defaults, k)) {
          v = defaults[k];
          if (schema[k].type === "look" && typeof v === "string" && /^#[0-9a-f]{6}$/i.test(v))
            v = tint({ type: "look", value: value(own[k]) }, v);
        }
        params[k] = value(v);
      }
      if (keys(defaults).some((k) => k !== "preset" && !Object.hasOwn(own, k)) || set && keys(set).some((k) => !Object.hasOwn(own, k))) throw null;
      const nested = slots(info.bound, depth + 1);
      active.delete(fn);
      return [name, id, src, params, nested];
    });
    try {
      const entries = slots(replacements, 1);
      if (entries.length) hashes.set(unit, K.short(JSON.stringify(["bindings.v1", entries])));
    } catch {
      return;
    }
  };
  const contract = (type, who) => {
    if (typeof type !== "string" || !type.trim() || type.trim() !== type) throw new Error(who + ' requires an interface name string, e.g. "furniture.handle"');
    return type;
  };
  const showMatch = (v) => v !== null && ["object", "function"].includes(typeof v) ? "[" + typeof v + "]" : typeof v === "string" ? text(v) : String(v);
  const declarations = (defs = {}, who) => {
    if (!plain(defs)) throw new Error(who + ' expects slots: { handle: { type: "furniture.handle" } }');
    const slots = new Map(Object.entries(defs).map(([name, d]) => {
      const at = who + " slots." + name;
      if (!name.trim() || !plain(d)) throw new Error(at + ' expects handle: { type: "furniture.handle", note: "handle" }');
      if (d.note !== undefined && typeof d.note !== "string") throw new Error(at + ".note must be a string");
      const slot = { type: contract(d.type, at + ".type"), note: d.note };
      const fallback = d.fallback;
      if (fallback !== undefined) {
        if (typeof fallback !== "string" || !fallback.trim()) throw new Error(at + ".fallback must name a slot");
        slot.fallback = fallback;
      }
      const required = d.match;
      if (required !== undefined) {
        if (!plain(required)) throw new Error(at + ".match requires dimensions, e.g. { span: 0.128 }");
        const entries = Object.keys(required).map((key) => [key, Object.getOwnPropertyDescriptor(required, key)?.value]);
        for (const [key, v] of entries) {
          if (!key.trim() || key === "preset" || !num(v)) throw new Error(at + ".match." + key + " requires a public parameter name and a finite number, got " + showMatch(v));
        }
        if (entries.length) slot.match = Object.freeze(Object.fromEntries(entries));
      }
      return [name, slot];
    }));
    const checked = new Set();
    for (const [name, d] of slots) {
      if (!d.fallback) continue;
      const at = who + " slots." + name + ".fallback", target = slots.get(d.fallback);
      if (!target) throw new Error(at + " references undeclared slot " + d.fallback);
      if (target.type !== d.type) throw new Error(at + " and " + d.fallback + " have different types");
      const keys = Object.keys(d.match ?? {});
      if (keys.length !== Object.keys(target.match ?? {}).length || keys.some(k => !Object.hasOwn(target.match, k) || target.match[k] !== d.match[k]))
        throw new Error(at + " and " + d.fallback + " have different match constraints");
      const path = new Set();
      for (let key = name; key !== undefined && !checked.has(key); key = slots.get(key)?.fallback) {
        if (path.has(key)) throw new Error(at + " circular reference: " + [...path, key].join(" → "));
        path.add(key);
      }
      for (const key of path) checked.add(key);
    }
    return slots;
  };
  K.factoryModel = (fn) => factories.get(fn)?.describe();
  K.modelOf = (unit) => models.get(unit);
  K.part = (id, part, make, src, origin = null) => {
    if (factories.has(make)) return make;
    const context = [...new Set([...asked, ...known])].map((k) => [k, Object.hasOwn(cli, k), cli[k], numeric.get(k)]);
    if (!part || typeof part !== "object") throw new Error("Part " + id + " must export const part = {...}");
    const who = "Part " + id, s = K.schema(part.params, who), own = Object.fromEntries(Object.entries(s).map(([k, d]) => [k, d.value]));
    const { presets = {}, provide, provides } = part;
    if (provide !== undefined && provides !== undefined && provide !== provides) throw new Error(who + " can provide only one interface. Use provide alone");
    const type = provide === undefined ? provides : provide;
    if (type !== undefined) contract(type, who + " provide");
    const slots = declarations(part.slots, who), legacy = Object.hasOwn(s, "slots");
    if (legacy && slots.size) throw new Error(who + " params.slots conflicts with public slots. Rename the existing parameter first");
    for (const [n, set] of Object.entries(presets)) for (const [k, v] of Object.entries(set)) {
      if (!s[k]) throw new Error(who + " preset “" + n + "” has no parameter " + k + ". Options: " + Object.keys(s).join(", "));
      check(s[k], v, who + " preset “" + n + "” parameter " + k);
    }
    const resolve = (bound, name) => {
      while (name !== undefined && !bound?.[name]) name = slots.get(name).fallback;
      return name;
    };
    const bindings = (replacements) => Array.from(slots, ([name, d]) => {
      if (d.fallback && !replacements?.[name]) {
        const inheritedFrom = resolve(replacements, d.fallback);
        if (inheritedFrom !== undefined) return [name, { ...d, inheritedFrom }];
      }
      const replacement = factories.get(replacements?.[name]);
      return [name, { ...d, ...(replacement && { replacement: replacement.id, derived: replacement.derived }) }];
    });
    const build = ({ preset, ...o }, replacements, derived) => {
      if (preset !== undefined && !presets[preset]) throw new Error(who + " has no preset “" + preset + "”. " + (Object.keys(presets).length ? "Available: " + Object.keys(presets).join(", ") : "No presets declared"));
      const mine = { ...own, ...presets[preset] };
      for (const [k, v] of Object.entries(o)) {
        const d = s[k];
        if (!d) throw new Error(who + " has no parameter " + k + ". Options: " + Object.keys(s).join(", "));
        if (v === API.tune || v?.[OWN]) {
          if (d.min === undefined || d.max === undefined) throw new Error(who + ": " + k + " has no tuning range. Use " + k + ": { value, min, max }");
          mine[k] = given(id + "." + k, { ...d, value: check(d, v.value ?? d.value, who + ": " + k) });
        } else mine[k] = v === undefined ? v : check(d, tint(d, v), who + ": " + k);
      }
      const unit = { id, params: mine, game: part.game, error: part.error, src, context };
      if (Object.keys(replacements).length) fingerprint(unit, replacements);
      const entries = bindings(replacements);
      models.set(unit, { schema: s, origin, part, presets, preset, bindings: entries, provide: type });
      const piece = K.seal(unit, () => {
        const was = K.loose;
        K.loose = part.error ? part.error / 1000 : undefined;
        try {
          if (!slots.size) return make(mine);
          let effective = replacements;
          for (const [name, d] of entries) if (d.inheritedFrom !== undefined) {
            if (effective === replacements) effective = Object.assign(Object.create(null), replacements);
            effective[name] = replacements[d.inheritedFrom];
          }
          return make(mine, effective);
        } finally {
          K.loose = was;
        }
      }, derived || Object.keys(replacements).length > 0);
      if (piece instanceof K.Piece && piece.seal && piece.unit === unit) K.rememberShape(piece);
      return piece;
    };
    const factory = (defaults, bound, derived, locks) => {
      const match = (required, at) => {
        const next = new Map(locks);
        for (const [key, v] of Object.entries(required)) {
          const label = at + ".match." + key, target = label + " = " + v + "," + who;
          if (!Object.hasOwn(s, key)) throw new Error(target + " has no public parameter " + key + ". Options: " + Object.keys(s).join(", "));
          const d = s[key], prior = next.get(key);
          if (prior && prior.value !== v) throw new Error(target + " is constrained by " + prior.label + " to " + prior.value);
          if (!["number", "int", "enum"].includes(d.type)) throw new Error(target + ": " + key + " is " + d.type + "; a numeric parameter or numeric enum is required");
          if (d.type === "enum" && !fits(d, v)) throw new Error(target + " must be " + d.of.map(showMatch).join(", "));
          if (v < d.min || v > d.max || (d.type === "int" && (!Number.isInteger(v) || (v - (d.min ?? 0)) % d.step !== 0)))
            throw new Error(target + ": " + key + (d.type === "enum" ? " requires " + span(d) : " " + wants(d)));
          next.set(key, { label, value: v });
        }
        return factory({ ...defaults, ...required }, bound, true, next);
      };
      const merge = (options, derive) => {
        if (derive && !plain(options)) throw new Error(who + ".derive expects default parameters, e.g. .derive({ width: 1 })");
        const o = { ...defaults, ...options }, replacements = Object.assign(Object.create(null), bound);
        if (locks) for (const [key, lock] of locks) {
          if (o[key] !== lock.value) throw new Error(lock.label + " constrains " + who + ": " + key + " must be " + lock.value + ", got " + showMatch(o[key]));
        }
        if (!legacy && Object.hasOwn(o, "slots")) {
          const given = o.slots;
          delete o.slots;
          if (!plain(given)) throw new Error(who + " slots must map names to factories, e.g. slots: { handle: brass }");
          for (const [name, fn] of Object.entries(given)) {
            const d = slots.get(name), at = who + " slots." + name;
            if (!d) throw new Error(at + " is undeclared: " + (slots.size ? "replaceable slots: " + [...slots.keys()].join(", ") : "declare the slot in part.slots first"));
            const info = factories.get(fn);
            if (!info) throw new Error(at + " requires an imported " + d.type + " factory. Pass brass or brass.derive({...}), not brass(), a string or an ordinary function");
            if (info.type !== d.type) throw new Error(at + " requires " + d.type + ", " + info.id + (info.type ? " provides " + info.type : " does not declare an interface") + "; use a factory declaring part.provide: " + text(d.type) + " instead");
            replacements[name] = d.match ? info.match(d.match, at) : fn;
          }
        }
        return derive ? factory(o, replacements, true, locks) : build(o, replacements, derived);
      };
      const fn = (options = {}) => merge(options, false);
      const describe = () => {
        const { preset, ...overrides } = defaults;
        const set = typeof preset === "string" ? Object.getOwnPropertyDescriptor(presets, preset)?.value : undefined;
        if (preset !== undefined && !set) throw new Error(who + " preset must name a declared preset");
        const current = (k, selected = set) => {
          if (!Object.hasOwn(overrides, k)) return selected && Object.hasOwn(selected, k) ? Object.getOwnPropertyDescriptor(selected, k).value : own[k];
          const v = overrides[k];
          if (v === API.tune) return own[k];
          return v && Object.getOwnPropertyDescriptor(v, OWN)?.value ? v.value ?? own[k] : v;
        };
        const boundModel = (name) => {
          const source = resolve(bound, name);
          return source === undefined ? undefined : K.factoryModel(bound[source]);
        };
        return { id, derived, schema: s, part, presets, preset, current, bindings: bindings(bound), provide: type,
          boundModel, locked: (key) => locks?.has(key) === true };
      };
      factories.set(fn, { id, type, derived, describe, match, src, defaults, bound, own, presets, schema: s });
      const inSlot = (method, target, apply) => {
        const name = plain(target) && Object.hasOwn(target, "slot") && target.slot;
        if (typeof name !== "string" || !name.trim()) throw new Error(who + method + ' expects a second argument like { slot: "handle" }');
        const at = who + method + " slots." + name;
        if (!slots.has(name)) throw new Error(at + " is undeclared: " + (slots.size ? "Choose " + [...slots.keys()].join(", ") : "declare the slot in part.slots first"));
        const source = resolve(bound, name), child = source === undefined ? undefined : bound[source];
        if (!child) throw new Error(at + " has no explicit factory binding. Cannot read defaults inside a function body. First use .derive({ slots: { " + text(name) + ": Brass } })");
        return merge({ slots: { [name]: apply(child) } }, true);
      };
      const derive = (options, target = undefined) => target === undefined
        ? merge(options, true)
        : inSlot(".derive", target, child => child.derive(options));
      const theme = (roles, target = undefined) => {
        if (!plain(roles)) throw new Error(who + '.theme expects a material role map, e.g. .theme({ accent: "#884422" })');
        if (target !== undefined) return inSlot(".theme", target, child => child.theme(roles));
        const options = Object.create(null);
        for (const [k, d] of Object.entries(s)) {
          if (Object.hasOwn(d, "role") && Object.hasOwn(roles, d.role))
            options[k] = check(d, tint(d, roles[d.role]), who + ".theme key " + d.role + " maps to parameter " + k);
        }
        return merge({ ...options }, true);
      };
      return Object.defineProperties(fn, { derive: { value: derive }, theme: { value: theme } });
    };
    return factory({}, null, false);
  };
  K.meta = (meta, own) => {
    Object.defineProperty(meta, "make", { get: () => {
      if (!own.part) return own.default;
      const { id, src } = engine.call("__own", meta.path);
      return K.part(id, own.part, own.default, src);
    } });
  };
  K.solo = (make, part = {}) => {
    const model = K.factoryModel(make), o = {};
    const schema = model?.schema ?? K.schema(part.params, "part"), presets = model?.presets ?? part.presets ?? {};
    const names = Object.keys(presets);
    const preset = names.length ? given("preset", { type: "enum", value: model?.preset ?? "", of: ["", ...names], note: "Preset" }) : "";
    if (preset || model?.preset) o.preset = preset || undefined;
    const set = preset ? presets[preset] : null;
    for (const [k, d] of Object.entries(schema)) {
      const value = model ? model.current(k, set) : set && Object.hasOwn(set, k) ? set[k] : d.value;
      const base = typeof value === "function" ? showMatch(value) : value;
      const now = given(k, { ...d, value: base });
      if (asked.has(k) || now !== base) o[k] = now;
    }
    return make(o);
  };
  K.leftover = () => {
    if (K.allVars) return;
    const odd = Object.keys(cli).filter((k) => k !== "$edits" && !asked.has(k) && !(k === "off" && K.offs.size));
    if (odd.length) engine.call("__warn", "--var " + odd.join(", ") + " unused: " + (known.size ? "available script parameters: " + [...known].join(", ") : "no params(…), tune(…) or livwerk.var(…) declaration in the script"));
  };
})();

"use strict";
(() => {
  const { V, Fr, Piece, Spot, Point } = K;
  const SAVED = ["ids", "gone", "whole", "shared", "refs", "tags", "gear"];
  const deep = (p) => (K.sealed(p) ? [p] : [p, ...p.kids.flatMap(deep)]);
  K.tellOff = (name, a, who) => {
    try {
      return engine.call(name, a);
    } catch (e) {
      if (!(e instanceof EngineError)) throw e;
      throw new Error((who ? who + ": " : "") + e.detail + (e.hint ? ". " + e.hint : ""));
    }
  };
  K.glance = (fn) => {
    const was = K.fixing, l = K.fixing = [];
    try {
      return fn();
    } finally {
      K.fixing = was;
      l.forEach((p) => { p.fixed = null; });
    }
  };

  const raise = (p, key) => {
    const l = [p, ...p.kids.flatMap(deep)], was = l.map((q) => SAVED.map((k) => q[k])), copy = l.some((q) => q.kind === "mesh" && !q.own), put = l.filter((q) => q.kind === "mesh" && !q.own && q.ids).map((q) => [q, K.glance(() => q.world())]);
    const [quiet, shade, links, loaded, temps] = [K.quiet, K.shading, [...K.links], new Map(K.loaded), [...K.temps]];
    l.forEach((q) => SAVED.forEach((k) => { q[k] = undefined; }));
    if (copy) engine.call("__hold", "keep");
    [K.quiet, K.shading, K.feeling] = [true, false, true];
    try {
      for (const [q, f] of put) {
        const { id } = q.spec, turned = [0, 1, 2].map((i) => f.m.map((c) => c[i]));
        for (const step of [{ at: V.mul(f.t, -1) }, { rot: Fr.euler(turned) }, { scale: Fr.placed(f, q.stretch).scale.map((k) => 1 / k) }]) engine.call("mesh.move", { id, ...step });
      }
      K.raise(p, ({ ids, tags }) => engine.call("__feel", { op: "take", key, ids, names: tags.map(([r, rel]) => [r[0] + "|" + r[1] + "|" + r[2] + "#" + r[3], rel]), copy }));
    } finally {
      if (copy) {
        engine.call("__hold", "back");
        K.temps.splice(0, K.temps.length, ...temps);
      }
      [K.quiet, K.shading, K.loaded, K.feeling] = [quiet, shade, loaded, false];
      K.links.splice(0, K.links.length, ...links);
      l.forEach((q, i) => SAVED.forEach((k, j) => { q[k] = was[i][j]; }));
    }
  };
  const bodyOf = (p) => {
    if (p.body?.stamp !== (p.stamp ?? 0) || !p.body) {
      const t = K.glance(() => K.tell(p)), { key, ready } = engine.call("__feel", { op: "has", desc: t.desc, objs: t.objs, unit: K.sealed(p) && p.seal.query === t.desc ? p.seal.unit : undefined });
      if (!ready) K.glance(() => raise(p, key));
      p.body = { stamp: p.stamp ?? 0, key };
    }
    if (p.body.epoch !== K.epoch) {
      const f = K.glance(() => p.world());
      Object.assign(p.body, { epoch: K.epoch, frame: { m: f.m, t: f.t, s: f.s, flip: f.flip } });
    }
    return p.body;
  };
  const whole = { name: "" };
  const field = () => {
    if (whole.epoch !== K.epoch || whole.count !== K.all.length) Object.assign(whole, { epoch: K.epoch, count: K.all.length, body: { key: K.trial(() => engine.call("__feel", { op: "scene" }).key), frame: Fr.ID } });
    return whole.body;
  };

  const point = (x, who) => {
    if (Array.isArray(x) && x.length === 3 && x.every(Number.isFinite)) return x;
    if (Array.isArray(x?.point)) return x.point;
    if (x instanceof Spot || x instanceof Point) return K.glance(() => x.find(null).p);
    if (x instanceof Piece) return K.glance(() => x.mid0.find(null).p);
    throw new Error(who + " expects [x, y, z], a part location or a previous query result, got " + JSON.stringify(x));
  };
  const hit = (who, r, names, more) => {
    const f = who === whole ? null : who.body.frame, h = { point: r.slice(0, 3), normal: r.slice(3, 6), ...more, piece: [who.name, names[r[7]]].filter(Boolean).join(".") };
    return Object.defineProperty(h, "of", { value: f && { piece: who, p: Fr.pointBack(f, h.point), n: Fr.dirBack(f, h.normal) } });
  };
  const several = (x) => Array.isArray(x) && !(x.length === 3 && x.every(Number.isFinite));
  const ask = (who, op, x, read, pick = (h) => h) => {
    const { key, frame } = who === whole ? field() : bodyOf(who), many = several(x);
    const { list, names } = K.tellOff("__feel", { op, key, frame, list: (many ? x : [x]).map(read) });
    const out = list.map((r) => pick(Array.isArray(r) ? hit(who, r, names, { distance: r[6] }) : r));
    return many ? out : out[0];
  };
  const low = (p) => {
    const { key, frame } = bodyOf(p), [lo, hi] = K.tellOff("__feel", { op: "bounds", key, frame: Fr.ID }), size = (hi[1] - lo[1]) * frame.s;
    return { size, world: [lo[1], hi[1]].map((y) => Fr.point(frame, [0, y, 0])[1]), local: (y) => (Fr.pointBack(frame, [frame.t[0], y, frame.t[2]])[1] - lo[1]) * frame.s };
  };
  const lost = (p, given, { height, azimuth = 0 }, { size, world, local }) => {
    const m = (x) => +x.toFixed(3), inside = height >= 0 && height <= size, may = given.space !== "world" && typeof given.height === "number" && given.height >= Math.min(...world) && given.height <= Math.max(...world) ? local(given.height) : null;
    return "Surface query missed " + K.say(p) + ": height " + m(height) + ", local range 0 … " + m(size) + " m from the lowest point; world range " + world.map(m).join(" … ") + " m. " +
      (may !== null && !inside ? "This looks like a world height. Use surface({ height: " + m(may) + ", azimuth: " + m(azimuth) + " }) or add space: \"world\"" : inside ? "Height is in range but this direction crosses a gap. Add reach: " + m(size * 0.05) + " or change azimuth" : "Use a height in range or \"50%\"");
  };
  const other = (x, who) => {
    if (!(x instanceof Piece)) throw new Error(who + " expects a part");
    const { key, frame } = bodyOf(x);
    return { key, frame };
  };
  const plain = (who, op, more) => {
    const { key, frame } = who === whole ? field() : bodyOf(who);
    return K.tellOff("__feel", { op, key, frame, ...more });
  };
  const known = (o, l, who) => {
    if (!o || Array.isArray(o) || typeof o !== "object") throw new Error(who);
    const odd = Object.keys(o).find((k) => !l.includes(k));
    if (odd) throw new Error(who + "; unknown " + odd);
    return o;
  };
  const ways = (me) => ({
    bounds() {
      const [min, max] = plain(me(this), "bounds");
      return { min, max, size: V.sub(max, min), center: V.mul(V.add(min, max), 0.5) };
    },
    raycast(ray) {
      return ask(me(this), "ray", ray, (r) => {
        known(r, ["origin", "direction", "far"], "Use raycast with { origin: [x, y, z], direction: [x, y, z] }");
        return { origin: point(r.origin, "raycast origin"), direction: r.direction, far: r.far };
      });
    },
    closestPoint(p) {
      return ask(me(this), "near", p, (x) => point(x, "closestPoint"));
    },
    normalAt(p) {
      return ask(me(this), "near", p, (x) => point(x, "normalAt"), (h) => h && h.normal);
    },
    contains(p) {
      return ask(me(this), "inside", p, (x) => point(x, "contains"));
    },
    surface(o) {
      const who = me(this), many = several(o), list = many ? o : [o], tall = low(who);
      const asked = list.map((x) => {
        const { space, miss, height, ...more } = known(x, ["height", "azimuth", "offset", "reach", "axis", "space", "hit", "miss"], "Use surface with { height: 1.2, azimuth: 45 }. Height is meters above the lowest point or \"50%\". Azimuth starts at the front and increases to screen left in degrees");
        if (space !== undefined && space !== "local" && space !== "world") throw new Error("surface space must be \"local\" (default, from lowest point) or \"world\" (scene height)");
        if (![undefined, "outermost", "innermost", "all"].includes(more.hit)) throw new Error("surface hit must be \"outermost\" (default), \"innermost\" or \"all\"");
        const h = typeof height === "string" ? K.amount(height, tall.size, "surface height") : space === "world" ? tall.local(height) : height;
        return { ...more, height: h };
      });
      const { key, frame } = bodyOf(who), got = K.tellOff("__feel", { op: "surface", key, frame, list: asked });
      const out = got.list.map((r, i) => {
        if (r === null) {
          K.missed = () => lost(who, list[i], asked[i], tall);
          if (list[i].miss === "error") throw new Error(K.missed());
          return null;
        }
        return Array.isArray(r[0]) ? r.map((x) => hit(who, x, got.names, { distance: x[6] })) : hit(who, r, got.names, { distance: r[6] });
      });
      return many ? out : out[0];
    },
    sampleSurface(o) {
      const who = me(this);
      known(o, ["count", "spacing", "seed"], "Use sampleSurface with { count: 200, seed: 1 } or { spacing: 0.05 }");
      const { list, names } = plain(who, "sample", o);
      return list.map((r) => hit(who, r, names));
    },
    volume() {
      return plain(me(this), "volume");
    },
    section(o) {
      return plain(me(this), "section", known(o, ["axis", "at"], "Use section with { axis: \"y\", at: 1.2 } (meters or \"50%\")"));
    },
  });
  Object.assign(Piece.prototype, ways((p) => p), {
    select(q = {}) {
      return K.selectIn(this, q);
    },
    distanceTo(x) {
      if (!(x instanceof Piece)) {
        const h = this.closestPoint(x);
        return { distance: h.distance, from: h.point, to: point(x, "distanceTo"), pieces: [h.piece] };
      }
      const r = plain(this, "gap", { other: other(x, "distanceTo") });
      return { distance: r.distance, from: r.from, to: r.to, pieces: [this, x].map((p, i) => [p.name, r.names[i]].filter(Boolean).join(".")) };
    },
    overlaps(x) {
      return plain(this, "overlap", { other: other(x, "overlaps") });
    },
  });
  const describePath = (path, joints = false) => {
    let p;
    try {
      p = API.scene.get(path);
    } catch (e) {
      if (e.message === "No part named " + path + " in the scene") return;
      throw e;
    }
    const info = API.scene.describe(p, joints ? { source: true, joints: true } : { source: true });
    if (info.source?.path === path) return info;
  };
  K.preview = ({ view, cell, path, pixels }) => {
    const out = { view, cell };
    if (path) {
      API.forge.view.sheet({ path, views: view.split(","), cell, aa: 1 });
      out.path = path;
    }
    if (!pixels.length) return out;
    const at = pixels.map((pixel) => pixel.map((n) => (n + 0.5) / cell));
    const { hits } = API.forge.view.pick({ view, at });
    if (hits.length !== pixels.length) throw new Error("view.pick result count does not match pixel count");
    const pieces = new Set(hits.map((h) => h?.piece)), cache = new Map();
    const describe = (name) => {
      if (!cache.has(name)) cache.set(name, describePath(name, pieces.has(name)));
      return cache.get(name);
    };
    const picks = pixels.map((pixel, i) => picked({ pixel }, hits[i], describe));
    return picks.length === 1 ? Object.assign(out, picks[0]) : { ...out, picks };
  };
  const picked = (out, hit, describe) => {
    if (!hit) return { ...out, status: "background" };
    const { id, nth, mat, piece } = hit;
    Object.assign(out, { id, nth, mat, piece });
    if (!piece) return { ...out, status: "unlabeled" };
    const info = describe(piece);
    if (!info) return { ...out, status: "unresolved" };
    const { joints, jointCount, jointsDeferred } = info;
    if (jointCount || jointsDeferred) Object.assign(out, { joints, jointCount, jointsDeferred });
    const { site, owner } = info.source;
    Object.assign(out, { status: "piece", site, owner });
    if (info.source.slot) out.slot = info.source.slot;
    if (info.relations) out.relations = info.relations;
    if (!owner?.path || !owner.part) return out;
    const model = owner.path === piece ? info : describe(owner.path);
    if (!model?.params || model.source.owner?.part !== owner.part || model.source.owner.path !== owner.path) return out;
    out.paramCount = model.paramCount;
    out.editable = Object.fromEntries(Object.entries(model.params).map(([k, { value, min, max, step, unit, of }]) =>
      [k, { value, min, max, step, unit, of }]));
    return out;
  };
  K.bodyOf = bodyOf;
  K.boundsAt = (p, frame) => K.tellOff("__feel", { op: "bounds", key: bodyOf(p).key, frame });
  K.ways = ways(() => whole);
})();

"use strict";
(() => {
  const { Piece, Spot, Point } = K;
  const laws = new Map(), cells = new WeakMap(), outs = new WeakMap(), riders = new WeakMap(), rules = new WeakMap(), follows = new WeakMap();
  K.constructors = [];
  K.tick = 0;
  K.law = (kind, def) => { laws.set(kind, { kind, fields: [], ...def }); };
  K.lawOf = (kind) => laws.get(kind);
  const plain = (x) => x !== null && typeof x === "object" && (Object.getPrototypeOf(x) === null || K.record(x));
  const nodes = K.nodesOf = (x, out = new Set()) => {
    if (x === null || typeof x !== "object" && typeof x !== "function" || x === API.ground) return out;
    const cell = x instanceof Cell ? x : cells.get(x);
    if (cell) out.add(cell);
    else if (x instanceof Piece) out.add(x);
    else if (x instanceof Spot || x instanceof Point) [x.piece, x.a, x.b, x.how?.at].forEach((y) => nodes(y, out));
    else if (Array.isArray(x)) x.forEach((y) => nodes(y, out));
    else if (x.each && x.left) [x.left, x.right].forEach((y) => nodes(y, out));
    else if (x.axis instanceof Spot) nodes(x.axis, out);
    else if (typeof x === "object" && plain(x)) Object.values(x).forEach((y) => nodes(y, out));
    return out;
  };
  const list = (map, key) => {
    if (!map.has(key)) map.set(key, new Set());
    return map.get(key);
  };
  const watch = (p) => { for (let q = p; q && !q.watched; q = q.parent) q.watched = true; };
  const join = (n, cell) => {
    if (!(n instanceof Piece)) return n.outputs.add(cell);
    list(outs, n).add(cell);
    watch(n);
  };
  const told = (x) => (x instanceof Piece ? K.say(x) : x.piece ? x.kind + " of " + K.say(x.piece) : x.kind);
  const open = [];
  class Cell {
    constructor(kind, data, refs = {}, more) {
      const law = laws.get(kind);
      if (!law) throw new Error("Unknown design relation " + kind);
      Object.assign(this, { kind, law, data, refs, outputs: new Set(), tick: -1, kept: new Map(), ...more });
      for (const n of nodes(refs)) join(n, this);
    }
    get value() {
      return this.at(this.piece ? K.scaleOf(this.piece.parent) : 1);
    }
    at(unit, within = null) {
      if (this.piece?.due) K.settle(this.piece);
      const { piece, owner } = this, space = piece ? piece.parent : owner ?? (this.law.loose ? within : null), loose = piece || this.law.loose;
      if (this.tick !== K.tick || loose && this.epoch !== K.epoch) {
        this.kept.clear();
        Object.assign(this, { tick: K.tick, epoch: K.epoch });
      }
      if (!this.kept.has(space)) this.kept.set(space, new Map());
      const kept = this.kept.get(space), key = Math.round(unit * 1e9);
      if (kept.has(key)) return kept.get(key);
      if (open.includes(this)) throw new Error("Circular design dependency: " + [...open.slice(open.indexOf(this)), this].map(told).join(" → "));
      open.push(this);
      try {
        const made = K.glance(() => this.law.solve(this.data, this.refs, { unit, cell: this, piece, space, of: (x) => K.cellOf(x).at(unit, space) }));
        kept.set(key, made);
        return made;
      } finally { open.pop(); }
    }
    run() {
      this.tick = -1;
      this.running = true;
      try {
        if (this.law.solve) this.value;
        this.law.apply?.(this.piece, this);
      } finally { this.running = false; }
    }
  }
  K.scaleOf = (p) => {
    let s = 1;
    for (let q = p; q; q = q.parent) s *= q.fixed?.s ?? q.rest ?? q.size;
    return s;
  };
  K.Cell = Cell;
  K.cellOf = (x) => (x instanceof Cell ? x : x !== null && typeof x === "object" || typeof x === "function" ? cells.get(x) : undefined);
  K.bindCell = (x, cell) => { cells.set(x, cell); return x; };
  K.relations = (p) => rules.get(p) ?? [];
  K.adoptRules = (p, l) => rules.set(p, l);
  K.relate = (p, kind, data, refs, more) => {
    for (const rec of K.watching) rec.dynamic = true;
    const op = new Cell(kind, data, refs, { ...more, piece: p });
    if (!rules.has(p)) rules.set(p, []);
    rules.get(p).push(op);
    const { pose, apply } = op.law;
    if (apply) op.run();
    if (pose && !more?.still) p.place(Object.assign((me, rough) => pose(me, rough, op), { op }), "place by " + kind);
    return op;
  };
  const ridden = (n) => (n instanceof Cell ? n.outputs : list(riders, n));
  K.depend = (p, x) => {
    const l = [...nodes(x)].filter((n) => n !== p);
    l.forEach((n) => ridden(n).add(p));
    return l;
  };
  K.follow = (p, x) => {
    for (const n of follows.get(p) ?? []) ridden(n).delete(p);
    follows.set(p, K.depend(p, x));
  };
  const sources = K.sourcesOf = (x, seen = new Set()) => {
    if (x instanceof Piece) return [x];
    if (seen.has(x)) return [];
    seen.add(x);
    return [...nodes(x instanceof Cell ? x.refs : x)].flatMap((n) => (n instanceof Cell && n.piece ? [n.piece] : sources(n, seen)));
  };
  K.followed = (p) => follows.get(p) ?? [];

  const reset = (p) => {
    Object.assign(p, { fixed: null, bared: null, was: null, slack: undefined, stamp: (p.stamp ?? 0) + 1 });
    p.resetPath?.();
  };
  const drop = (p) => {
    reset(p);
    for (let g = p.stood; !K.sealed(p) && g; g = g.stood) reset(g);
    if (!K.sealed(p) && p.kind === "csg") p.kids.forEach(drop);
  };
  const within = (p, top) => {
    for (let q = p; q; q = q.parent) if (q === top) return true;
    return false;
  };
  const leaves = (cell, top) => (cell.piece ? !within(cell.piece, top) : [...cell.outputs].some((q) => (q instanceof Cell ? leaves(q, top) : !within(q, top))));
  K.affected = (starts) => {
    const shape = new Set(), pose = new Map(), met = new Set(), queue = [], moved = (p) => queue.push([p, "pose", p]), changed = (p) => { queue.push([p, "shape"]); moved(p); };
    const start = (x) => (x instanceof Piece ? changed(x) : queue.push([x]));
    starts.forEach(start);
    while (queue.length) {
      const [n, how, top] = queue.pop();
      if (n instanceof Cell) {
        if (met.has(n)) continue;
        met.add(n);
        for (const q of n.outputs) if (q instanceof Cell) queue.push([q]); else moved(q);
        if (n.piece) changed(n.piece);
        (n.law.also?.(n) ?? []).forEach(start);
        continue;
      }
      if (n.hidden && n.gone) continue;
      const near = [...(outs.get(n) ?? [])], on = [...(riders.get(n) ?? [])], group = n.kind === "group" && !K.sealed(n);
      if (how === "shape") {
        if (shape.has(n)) continue;
        shape.add(n);
        near.forEach((c) => queue.push([c]));
        on.forEach(moved);
        if (group && n.mated) n.kids.forEach(moved);
        if (n.how || n.mated) moved(n);
        if (n.parent) queue.push([n.parent, "shape"]);
        continue;
      }
      if (!pose.has(n)) pose.set(n, new Set());
      if (pose.get(n).has(top)) continue;
      pose.get(n).add(top);
      near.filter((c) => leaves(c, top)).forEach((c) => queue.push([c]));
      on.filter((q) => !within(q, top)).forEach(moved);
      if (n !== top) for (const op of rules.get(n) ?? []) if (op.law.pose && sources(op.refs).some((q) => !within(q, top))) queue.push([op]);
      if (group) n.kids.forEach((k) => queue.push([k, "pose", top]));
      if (n === top && n.parent) queue.push([n.parent, "shape"]);
    }
    return { pieces: new Set([...shape, ...pose.keys()]), cells: met };
  };

  const held = (o) => {
    const keys = Object.keys(o).filter((k) => "value" in Object.getOwnPropertyDescriptor(o, k) && k !== "parent");
    const was = keys.map((k) => {
      const v = o[k];
      return [k, v, Array.isArray(v) ? [...v] : k === "mated" ? { ...v, values: { ...v.values } } : k === "opts" ? { ...v } : undefined];
    });
    return () => {
      for (const k of Object.keys(o)) if (k !== "parent" && !keys.includes(k) && "value" in Object.getOwnPropertyDescriptor(o, k)) delete o[k];
      for (const [k, v, copy] of was) {
        if (Array.isArray(copy)) v.splice(0, v.length, ...copy);
        else if (copy) { for (const x of Object.keys(v)) delete v[x]; Object.assign(v, copy); }
        o[k] = v;
      }
    };
  };
  const keep = (pieces, met) => {
    const back = [];
    for (const p of pieces) {
      back.push(held(p));
      for (let g = p.stood; !K.sealed(p) && g; g = g.stood) back.push(held(g));
      if (!K.sealed(p) && p.kind === "csg") p.kids.forEach((k) => back.push(held(k)));
      if (rules.has(p)) { const l = rules.get(p), was = [...l]; back.push(() => l.splice(0, l.length, ...was)); }
    }
    for (const c of met) { const { data } = c; back.push(() => { c.data = data; }); }
    return () => back.reverse().forEach((fn) => fn());
  };
  const round = (l) => l.map((x) => Math.round(x * 1e9) / 1e9);
  const look = (p) => {
    const f = p.world(), frame = [...f.m.flatMap(round), ...round(f.t), f.s];
    if (K.sealed(p) || p.kind === "group") return JSON.stringify(frame);
    const c = K.core(p), { id, box, ...spec } = c.spec, tools = p.kind === "csg" && !p.spec.chain ? [] : p.kids.slice(1).map((k) => [k.spec.size ?? 0, round(k.local().t)]);
    return JSON.stringify([c.kind, spec, c.path ? c.path().map(round) : 0, c.redo ?? 0, tools, frame]);
  };
  const sums = (pieces) => K.glance(() => new Map([...pieces].filter((p) => !p.husk).map((p) => { try { return [p, look(p)]; } catch { return [p, null]; } })));
  let busy = null;
  const settle = K.settle = (p) => {
    const due = p.due;
    p.due = null;
    if (due) for (const op of due) op.run();
    if (due) drop(p);
  };
  const refresh = () => {
    K.tick++;
    K.epoch++;
    busy.pieces.forEach(drop);
  };
  const enlist = K.enlist = (starts) => {
    const got = K.affected(starts), pieces = [...got.pieces].filter((p) => !busy.pieces.has(p)), met = [...got.cells].filter((c) => !busy.cells.has(c)), built = pieces.find((p) => p.ids || K.under(p));
    if (built) throw new Error(K.say(built) + " is already built. Change the design before rendering or build()");
    busy.undo.push(keep(pieces, met));
    for (const [p, was] of sums(pieces)) busy.before.set(p, was);
    pieces.forEach((p) => busy.pieces.add(p));
    met.forEach((c) => busy.cells.add(c));
    for (const op of got.cells) if (op.piece && op.law.apply && !op.running) (op.piece.due ??= new Set()).add(op);
    refresh();
  };
  const solveAll = () => K.glance(() => {
    for (let round = 0; [...busy.pieces].some((p) => p.due); round++) {
      if (round > 64) throw new Error("This design does not settle: two relations keep changing each other");
      for (const p of busy.pieces) if (p.due) settle(p);
    }
    refresh();
    for (const c of busy.cells) if (c.law.solve && !c.off) c.value;
    for (const p of busy.pieces) if (!p.guest && !p.gone) p.local();
  });
  K.transact = (starts, change) => {
    if (busy) {
      enlist(starts);
      return { result: change(), updated: [] };
    }
    const count = K.all.length, links = K.links.length;
    busy = { pieces: new Set(), cells: new Set(), undo: [], before: new Map() };
    try {
      enlist(starts);
      const result = change();
      refresh();
      solveAll();
      const { before } = busy, after = sums([...before.keys()].filter((p) => !p.gone)), updated = [...after.keys()].filter((p) => after.get(p) !== before.get(p));
      refresh();
      for (const p of updated) p.revision = (p.revision ?? 0) + 1;
      return { result, updated };
    } catch (e) {
      busy.undo.reverse().forEach((fn) => fn());
      busy.pieces.forEach((p) => { p.due = null; });
      K.all.length = Math.min(count, K.all.length);
      K.links.length = Math.min(links, K.links.length);
      refresh();
      throw e;
    } finally { busy = null; }
  };

  const PLACES = ["on", "under", "hang", "against", "beside", "inside", "within", "at", "center", "pin", "connect", "frame"];
  const MOVES = ["set", "shift", "grow", "mirror", "pose", "drag", "bend", "twist", "taper", "wrap"];
  const SHOWN = ["on", "under", "hang", "against", "beside", "inside", "pin", "connect"];
  const release = (p) => {
    const l = rules.get(p), op = busy ? undefined : (p.stood?.how ?? p.how)?.op;
    if (!op || op.kind === "frame" || !l?.includes(op)) return;
    l.splice(l.indexOf(op), 1);
    op.off = true;
    for (const n of nodes(op.refs)) (n instanceof Cell ? n.outputs : outs.get(n))?.delete(op);
  };
  const placed = (name, fn) => function (...args) {
    release(this);
    if (!this.watched || busy || this.held) return fn.apply(this, args);
    K.transact([this], () => fn.apply(this, args));
    return this;
  };
  K.constructors.push(() => {
    const proto = Piece.prototype;
    proto.within = proto.inside;
    for (const name of PLACES) {
      const fn = proto[name];
      let deep = 0;
      proto[name] = placed(name, function (...args) {
        deep++;
        try {
          fn.apply(this, args);
        } finally { deep--; }
        if (!deep) {
          this.placing = { method: name, args };
          if (SHOWN.includes(name)) K.follow(this, args[0]);
          else K.follow(this, Array.isArray(args[0]) ? null : args[0]);
        }
        return this;
      });
    }
    for (const name of MOVES) {
      const fn = proto[name];
      proto[name] = function (...args) {
        if (!this.watched || busy) return fn.apply(this, args);
        return K.transact([this], () => fn.apply(this, args)).result;
      };
    }
    const { clone } = proto;
    proto.clone = function (...args) {
      const c = clone.apply(this, args);
      if (K.sealed(this)) return c;
      if (this.placing) {
        c.placing = this.placing;
        K.follow(c, this.placing.args[0]);
      }
      if (!this.kids.length) for (const op of rules.get(this) ?? []) if (op.law.pose) K.relate(c, op.kind, { ...op.data }, op.refs, { make: op.make, ready: op.ready });
      return c;
    };
    const own = proto.adopt;
    proto.adopt = function (l, who) {
      own.call(this, l, who);
      if (this.kids.some((k) => k.watched || K.relations(k).some((op) => op.law.pose && nodes(op.refs).size))) {
        K.epoch++;
        watch(this);
      }
      return this;
    };
  });
  K.plainData = plain;
})();

"use strict";
(() => {
  const { Piece } = K;
  const OWN = ["depth", "cover", "patch", "melt", "press", "against", "bank", "lip", "lumps", "steep", "least", "cell", "seed", "mat", "name"];
  const WHITE = { name: "雪", color: "#eef4fb", rough: 0.8, sheen: 0.2, on: [{ noise: 46, bump: 2.2, mix: 0 }, { noise: 9, bump: 0.7, mix: 0 }] };
  const each = (x) => [].concat(x).flatMap((q) => (q && !(q instanceof Piece) && Array.isArray(q.ids) ? K.landed(q).map((id) => Object.assign(K.make(id, "mesh", { id }, {}), { hidden: true })) : K.flat(q)));
  const lot = (x, who) => each(x).map((p) => {
    if (!(p instanceof Piece)) throw new Error(who + " expects a part, multiple parts or a crowd");
    const { key, frame } = K.bodyOf(p);
    return { key, frame };
  });
  const GREEN = { name: "苔", color: "#4a5722", rough: 0.97, sheen: 0.12, on: [{ noise: 45, color: "#66602a", mix: 0.55 }, { noise: 5, bump: 2.6, mix: 0.45, color: "#262d10" }, { noise: 1.4, bump: 0.5, mix: 0 }] };
  const lay = (title, called, look, base, OWN) => (on, o = {}) => {
    const l = each(on), odd = Object.keys(o).find((k) => !OWN.includes(k));
    if (!l.length || l.some((p) => !(p instanceof Piece))) throw new Error(title + " expects " + title + "(part, { depth: " + (typeof base === "function" ? 0.01 : base) + " }) to cover exposed upward-facing surfaces");
    if (odd) throw new Error(title + " does not recognize " + odd + ". Options: " + OWN.join(", "));
    const { mat, name = called, press = [], against = [], ...want } = { depth: typeof base === "function" ? base(l) : base, ...o };
    const got = K.tellOff("__feel", { op: title, on: lot(l, title), press: lot(press, title + " press"), against: lot(against, title + " against"), ...want });
    if (!got) throw new Error(title + " cannot settle on " + l.map((p) => K.say(p)).join(", ") + ": no upward-facing surface is wide enough");
    const id = K.fresh("_snow"), how = { key: got.key };
    return Object.assign(new Piece(name, "mesh", { id, box: got.box }, { mat: mat ?? look, float: true, through: true }), { own: true, redo: ["mesh.kept", how], asis: true });
  };
  API.snow = lay("snow", "积雪", WHITE, 0.12, OWN);
  API.moss = lay("moss", "苔", GREEN, (l) => API.clamp(Math.max(...l.flatMap((p) => K.guessed(() => p.extent).map((x) => x * p.world().s))) * 0.06, 0.0015, 0.015), ["depth", "cover", "patch", "steep", "cell", "seed", "mat", "name"]);
})();

"use strict";
(() => {
  const { V, Fr, X, Y, Z, WORDS, Piece, Spot } = K;
  const plain = (x) => !!x && K.record(x);
  const args = (l, dflt) => (typeof l[0] === "string" ? l : [dflt, ...l]);
  const own = (name, o, make, how, single) => Object.assign(new Piece(name, "mesh", { id: K.fresh("_" + make.slice(5)) }, o), { own: true, redo: [make, how, ...(single ? [true] : [])], asis: true });
  const point = (p, who) => {
    const v = p?.point ?? p;
    if (Array.isArray(v) && v.length === 3 && v.every(Number.isFinite)) return v;
    throw new Error(who + " expects a point [x, y, z], got " + K.lit(p));
  };

  const CUT = ["at", "section", "turn", "scale", "facing", "point"];
  API.loft = (...l) => {
    const [name, cuts, o = {}] = args(l, "loft");
    K.allowed("loft", name, o, ["curve", "loop", "caps", "up"]);
    if (!Array.isArray(cuts) || cuts.length < 2 || !cuts.every(plain)) throw new Error("Use loft(\"name\", [{ at: [x, y, z], section: ringOrRadius }, …]) with at least two sections");
    const sections = cuts.map((c, i) => {
      const who = "loft “" + name + "” section " + (i + 1), odd = Object.keys(c).find((k) => !CUT.includes(k));
      if (odd) throw new Error(who + " does not recognize " + odd + ". Options: " + CUT.join(", "));
      if (c.point && i > 0 && i < cuts.length - 1) throw new Error(who + ": point can collapse only the first or last section");
      return { ...c, at: point(c.at, who + " at"), section: c.point ? undefined : K.ring(c.section, who) };
    });
    return own(name, o, "mesh.loft", { sections, curve: o.curve, loop: o.loop, caps: o.caps, up: o.up, crease: o.crease });
  };

  const facing = (o, who) => {
    const f = o.face === undefined ? undefined : WORDS[o.face] ?? o.face;
    if (f !== undefined && !(Array.isArray(f) && f.length === 3 && f.every(Number.isFinite))) throw new Error(who + " face must specify the front direction: \"left\", \"top\" or [x, y, z]");
    return f;
  };
  const laid = (name, o, sheet, thick) => {
    const who = "sheet “" + name + "”";
    sheet.face = facing(o, who);
    const got = K.tellOff("__feel", { op: "sheet", sheet, thick, coarse: K.detail > 1 ? K.detail : undefined }, who);
    return Object.assign(own(name, o, "mesh.kept", { key: got.key, sheet }, !thick), { spec: { id: K.fresh("_sheet"), box: got.box }, off: got.off });
  };
  const strand = (l, who, fit) => {
    const path = Array.isArray(l) ? l : l?.path, f = Array.isArray(l) ? undefined : l?.fold === true ? {} : l?.fold || undefined, odd = Array.isArray(l) || !l ? undefined : Object.keys(l).find((k) => !["path", "fold", "fit"].includes(k)) ?? Object.keys(f ?? {}).find((k) => !["from", "to", "round"].includes(k));
    if (odd) throw new Error(who + " does not recognize " + odd + ". Use { path: [point, …], fit: meters, fold: { from: 0.1, to: 0.7, round: 0.006 } }");
    if (!Array.isArray(path) || path.length < 4) throw new Error(who + " requires at least 4 points");
    return { p: path.map((p) => point(p, who)), fit: l.fit ?? fit, fold: f && { from: f.from ?? 0, to: f.to ?? 1, round: f.round ?? 0.003 } };
  };
  const faired = (name, lines, o, who) => {
    if (o.through || o.weights || o.loop) throw new Error(who + ": fit cannot be combined with through, weights or loop");
    const fit = o.fit ?? 0.002, p = laid(name, o, { lines: lines.map((l, i) => strand(l, who + " #" + (i + 1) + " curve", fit)), guides: (o.guides ?? []).map((l, i) => strand(l, who + " #" + (i + 1) + " guide curve", fit)), both: !!o.both }, o.thick);
    if (p.off.over > 1.001) engine.call("__warn", K.say(p) + " exceeds the fit tolerance. Maximum deviation: " + (p.off.most * 1000).toFixed(1) + " mm at [" + p.off.at.map((x) => x.toFixed(3)).join(", ") + "]. Check for noisy points or add a fold there");
    return p;
  };
  API.sheet = (...l) => {
    const [name, net, o = {}] = args(l, "sheet"), who = "sheet “" + name + "”", loop = [].concat(o.loop ?? false), rows = Array.isArray(net) ? net.length : 0;
    K.allowed("sheet", name, o, ["thick", "weights", "through", "loop", "fit", "guides", "both", "face"]);
    if (o.fit !== undefined || rows > 1 && net.some((r) => r?.path)) {
      if (rows < (o.both ? 2 : 3)) throw new Error(who + " requires at least " + (o.both ? 2 : 3) + " curves in order from one side to the other");
      return faired(name, net, o, who);
    }
    if (o.guides || o.both) throw new Error(who + ": guides and both require fit");
    if (rows < 2 || !net.every((r) => Array.isArray(r) && r.length === net[0].length && r.length > 1)) throw new Error(who + " needs a rectangular grid of [x, y, z] points, at least 2 × 2");
    if (o.weights && (o.weights.length !== rows || o.weights.some((r) => r.length !== net[0].length))) throw new Error(who + " weights must match the point grid: " + rows + " rows of " + net[0].length + " numbers");
    return laid(name, o, { net: net.map((r) => r.map((p) => point(p, who))), weights: o.weights, through: o.through, loop: [!!loop[0], !!loop[1]] }, o.thick);
  };

  const perimeter = (points, ends) => {
    let sum = 0, error = 0;
    for (let i = 0; i < points.length; i++) {
      const d = V.len(V.sub(points[(i + 1) % points.length], points[i]));
      if (d !== 0) {
        const step = d - error, next = sum + step;
        error = (next - sum) - step;
        sum = next;
      }
      if (ends) ends.push(sum);
    }
    if (!Number.isFinite(sum) || sum <= 0) throw new Error("Contour perimeter must be finite and positive");
    return sum;
  };
  const sampleContour = (contour, o, target) => {
    if (!plain(o) || Object.keys(o).some((k) => !["count", "spacing", "start"].includes(k)) || ("count" in o) === ("spacing" in o))
      throw new Error("Use sample({ count: 12 }) or sample({ spacing: 0.08 }), optionally with start");
    const { count, spacing, start = 0 } = o;
    if (!Number.isFinite(start) || start < 0 || start > 1) throw new Error("sample start must be between 0 and 1");
    const byCount = "count" in o;
    if (byCount ? !Number.isSafeInteger(count) || count < 1 : !Number.isFinite(spacing) || spacing <= 0)
      throw new Error("sample count must be a positive integer; spacing must be finite and positive (meters)");
    const points = contour.points, ends = [], length = perimeter(points, ends);
    let n = count;
    if (!byCount) {
      const ratio = length / spacing;
      n = Math.max(1, Math.ceil(ratio - 8 * Number.EPSILON * ratio));
    }
    if (!Number.isSafeInteger(n) || n > 100000) throw new Error("sample supports at most 100000 points. Reduce count or increase spacing");
    const samples = [], phase = start === 1 ? 0 : start;
    let edge = 0;
    for (let i = 0; i < n; i++) {
      const s = ((phase + i / n) % 1) * length;
      if (edge && s < ends[edge - 1]) edge = 0;
      while (edge < ends.length - 1 && ends[edge] <= s) edge++;
      const from = edge ? ends[edge - 1] : 0;
      const t = (s - from) / (ends[edge] - from);
      const a = points[edge], b = points[(edge + 1) % points.length], p = V.mix(a, b, t);
      samples.push(target ? target(p, contour.normal, V.norm(V.sub(b, a))) : p);
    }
    return samples;
  };
  K.sampleContour = sampleContour;
  class Contour {
    constructor(points, normal) {
      this.points = points;
      this.normal = normal;
    }
    get length() {
      return perimeter(this.points);
    }
    sample(o) {
      return sampleContour(this, o);
    }
    round(radius, o = {}) {
      if (!Number.isFinite(radius) || radius <= 0) throw new Error("round radius must be finite and positive (meters)");
      if (!plain(o) || Object.keys(o).some((k) => k !== "segs")) throw new Error("Use round(radius, { segs: 12 })");
      const { segs = 12 } = o;
      if (!Number.isInteger(segs) || segs < 2 || segs > 64) throw new Error("round segs must be an integer from 2 to 64");
      if (this.points.length * (segs + 1) > 1024) throw new Error("round output is limited to 1024 points. Reduce vertices or segs");
      return offset(this.rim, 0, 0, false, { radius, segs });
    }
    segment(from, to) {
      if (![from, to].every((s) => Number.isFinite(s) && s >= 0 && s <= 1))
        throw new Error("segment(from, to) requires finite endpoints between 0 and 1");
      if (from === 1) from = 0;
      if (to === 0) to = 1;
      if (from === to || (from === 0 && to === 1))
        throw new Error("segment endpoints coincide (0 and 1 are the same point). Empty segments and full loops are invalid; use rim for the full loop");
      const points = this.points, ends = [], length = perimeter(points, ends), out = [];
      const push = (p) => {
        const last = out[out.length - 1];
        if (!last || V.len(V.sub(p, last)) > 8 * Number.EPSILON * length) out.push([...p]);
      };
      const take = (a, b) => {
        for (let i = 0; i < ends.length; i++) {
          const lo = i ? ends[i - 1] / length : 0, hi = ends[i] / length;
          if (lo >= b) break;
          if (hi <= a || hi <= lo) continue;
          const p = points[i], q = points[(i + 1) % points.length];
          if (a >= lo) push(a === lo ? p : V.mix(p, q, (a - lo) / (hi - lo)));
          push(b >= hi ? q : V.mix(p, q, (b - lo) / (hi - lo)));
        }
      };
      if (from < to) take(from, to);
      else {
        take(from, 1);
        take(0, to);
      }
      if (out.length < 2) throw new Error("segment is too short for two distinct points");
      return out;
    }
    get rim() {
      return [...this.points, this.points[0]];
    }
    offset(distance, lift = 0) {
      return offset(this.rim, distance, lift);
    }
  }
  K.isContour = (x) => x instanceof Contour;
  K.contour = (points) => {
    if (!Array.isArray(points) || points.length < 3) throw new Error("scene.contour requires at least three points: [[x, y, z], …]");
    const ring = Array.from(points, (p, i) => {
      if (!Array.isArray(p) || p.length !== 3) throw new Error("scene.contour point " + (i + 1) + " must be [x, y, z]");
      const v = [p[0], p[1], p[2]];
      if (!v.every(Number.isFinite)) throw new Error("scene.contour point " + (i + 1) + " must contain three finite numbers");
      return v;
    });
    return offset(ring, 0, 0, true);
  };
  const offset = (points, distance, lift, design = false, rounding) => {
    const who = rounding ? "round" : design ? "scene.contour" : "edge.offset";
    const fail = (why) => { throw new Error(who + ": " + why); };
    if (![distance, lift].every(Number.isFinite)) fail("Use offset(outwardMeters, normalMeters); use a negative distance for inset");
    const origin = points[0];
    const local = points.map((p) => V.sub(point(p, who), origin));
    const span = local.reduce((s, p) => Math.max(s, V.len(p)), 0), eps = Math.max(1e-8, span * 1e-6);
    if (!Number.isFinite(span)) fail("Coordinate range too large");
    const closed = local.length > 0 && V.len(local[local.length - 1]) <= eps;
    if (closed) local.pop();
    const n = local.length;
    if (n < 3 || (!design && !closed)) fail("Expected a closed edge with matching endpoints and at least three distinct points");
    const next = (i) => (i + 1) % n;
    const area = local.reduce((s, p, i) => V.add(s, V.cross(p, local[next(i)])), [0, 0, 0]);
    const size = V.len(area);
    if (!Number.isFinite(size) || !(size > span * eps)) fail("Degenerate or self-intersecting contour has no stable normal");
    const normal = V.mul(area, 1 / size);
    if (local.some((p) => Math.abs(V.dot(p, normal)) > eps)) fail("Contour points are not coplanar");
    const flat = local.map((p) => V.flat(p, normal));
    const dirs = flat.map((p, i) => {
      const d = V.sub(flat[next(i)], p), length = V.len(d);
      if (!(length > eps)) fail("Duplicate points or edges too short");
      return V.mul(d, 1 / length);
    });
    const out = dirs.map((d) => V.cross(d, normal));
    const simple = (ring, why) => {
      const apart = (a, b, c, d, axis) => {
        const x = V.dot(a, axis), y = V.dot(b, axis), u = V.dot(c, axis), v = V.dot(d, axis);
        return Math.max(x, y) + eps < Math.min(u, v) || Math.max(u, v) + eps < Math.min(x, y);
      };
      for (let i = 0; i < n; i++) {
        const a = ring[i], b = ring[next(i)];
        for (let j = i + 2; j < n; j++) {
          if (next(j) === i) continue;
          const c = ring[j], d = ring[next(j)];
          if (!apart(a, b, c, d, out[i]) && !apart(a, b, c, d, out[j]) && !apart(a, b, c, d, dirs[i]) && !apart(a, b, c, d, dirs[j])) fail(why);
        }
      }
    };
    simple(flat, "Contour crosses or touches itself");
    if (rounding) {
      const { radius, segs } = rounding;
      const corners = dirs.map((b, i) => {
        const a = dirs[(i + n - 1) % n], sin = V.dot(V.cross(a, b), normal);
        if (!(sin > 1e-8)) fail("Only strictly convex polygons are supported; no concave, collinear or degenerate corners");
        const half = Math.atan2(sin, V.dot(a, b)) / 2;
        return { a, b, cut: radius * Math.tan(half), w: Math.cos(half) };
      });
      const ring = flat.flatMap((p, i) => {
        const { a, b, cut, w } = corners[i], j = next(i);
        if (!(V.len(V.sub(flat[j], p)) - cut - corners[j].cut > eps))
          fail("Edge " + (i + 1) + " cannot fit adjacent fillets. Tangency points must not coincide or overlap");
        return Array.from({ length: segs + 1 }, (_, k) => {
          const t = k / segs, s = 1 - t, den = s * s + 2 * s * t * w + t * t;
          const delta = V.mul(V.sub(V.mul(b, t * t), V.mul(a, s * s)), cut / den);
          return V.add(origin, V.add(p, delta));
        });
      });
      const result = K.contour(ring);
      if (result.points.length !== ring.length) fail("Fillet seam too short");
      return result;
    }
    if (design) return new Contour(points.slice(0, n), normal);
    const moved = !distance ? flat : flat.map((p, i) => {
      const a = out[(i + n - 1) % n], b = out[i], k = 1 + V.dot(a, b);
      if (k < 1 / 8) fail("Corner too sharp: miter length exceeds four times the offset");
      return V.add(p, V.mul(V.add(a, b), distance / k));
    });
    if (moved.some((p, i) => !(V.dot(V.sub(moved[next(i)], p), dirs[i]) > eps))) fail("Offset removes or reverses an edge. Reduce the distance");
    if (distance) simple(moved, "Offset contour crosses or touches itself. Reduce the distance");
    const base = V.add(origin, V.mul(normal, lift));
    return new Contour(moved.map((p) => point(V.add(base, p), "edge.offset")), normal);
  };

  class Edge {
    constructor(piece, x) {
      const words = [].concat(x ?? []).every((w) => typeof w === "string") ? [].concat(x ?? []) : null;
      if (words && (!words.length || words.some((w) => !WORDS[w]))) throw new Error(K.say(piece) + ": select one face with .edge(\"front\"), two intersecting faces with .edge(\"front\", \"top\") or the nearest edge with .edge([x, y, z])");
      const { key, frame } = K.bodyOf(piece), how = piece.redo?.[1];
      Object.defineProperties(this, { owner: { value: piece }, face: { value: words?.length === 1 ? WORDS[words[0]] : undefined } });
      this.told = { key, frame, who: piece.name, word: words?.join("\", \""), dir: words && Fr.dir(frame, V.norm(words.map((w) => WORDS[w]).reduce(V.add))), at: words ? undefined : point(x, K.say(piece) + " edge"), sheet: how?.sheet && piece.stretch.every((k) => k === 1) ? how.sheet : undefined };
    }
    get points() {
      return K.tellOff("__feel", { op: "edge", ...this.told }).points;
    }
    offset(distance, lift = 0) {
      return offset(this.points, distance, lift);
    }
    get mid() {
      return K.tellOff("__feel", { op: "edge", ...this.told }).mid;
    }
  }
  K.Edge = Edge;
  K.rim = (piece, x) => new Edge(piece, x);
  K.seam = (a, b) => {
    const l = [a, b].map((e) => e?.rim ?? e);
    if (!l.every((e) => e instanceof Edge)) throw new Error("scene.seam expects two edges: scene.seam(hood.edge(\"front\"), fender.edge([x, y, z])). Returns gap in mm, turn in degrees and bend as a percentage difference in curvature");
    return K.tellOff("__feel", { op: "seam", a: l[0].told, b: l[1].told });
  };
  API.fill = (...l) => {
    const [name, edges, o = {}] = args(l, "fill"), who = "fill “" + name + "”";
    K.allowed("fill", name, o, ["smooth", "thick", "face"]);
    if (!Array.isArray(edges) || edges.length < 2 || edges.length > 4) throw new Error(who + " expects 2 to 4 edges: [hood.edge(\"front\"), fender.edge([x, y, z]), points, …]");
    if (![undefined, 0, 1, 2].includes(o.smooth)) throw new Error(who + " smooth must be 0 (position), 1 (tangent) or 2 (curvature continuity)");
    const list = edges.map((e) => e?.rim ?? e).map((e, i) => (e instanceof Edge ? e.told : { who: "points", points: [].concat(e).map((p) => point(p, who + " #" + (i + 1) + " edge")) }));
    const sheet = { edges: list, smooth: o.smooth, face: facing(o, who) }, got = K.tellOff("__feel", { op: "fill", sheet, thick: o.thick }, who);
    return Object.assign(own(name, o, "mesh.kept", { key: got.key, sheet }, !o.thick), { spec: { id: K.fresh("_fill"), box: got.box } });
  };

  const work = (p, op, how) => {
    if (p.ids) throw new Error(K.say(p) + " is already built. Call " + op + " before rendering or build()");
    const g = K.hold(p);
    p.spec = { ...p.spec, steps: [...p.spec.steps, { op, n: 0, how }] };
    K.touch(p);
    return g;
  };
  const root = (p, o, what, side) => {
    if (o.from !== undefined) {
      if (!WORDS[o.from]) throw new Error(K.say(p) + " " + what + ": from specifies the fixed end: left, right, top, bottom, front or back");
      return { axis: V.mul(WORDS[o.from], -1), still: 0 };
    }
    const e = K.glance(() => p.extent), k = [1, 0, 2].filter((i) => !side || Math.abs(side[i]) < 0.7).reduce((a, b) => (e[b] > e[a] * 1.001 ? b : a));
    if (k !== 1 && what === "taper") throw new Error(K.say(p) + " is horizontal. Specify the starting end: taper(0.4, { from: \"left\" })");
    return { axis: [X, Y, Z][k], still: k === 1 ? 0 : 0.5 };
  };
  const mine = (id, s) => engine.call("mesh.warp", { id, ...s.how });
  Object.assign(K.work, {
    bend: { say: "bend", run: mine },
    twist: { say: "twist", run: mine },
    taper: { say: "taper", run: mine },
    wrap: { say: "wrap", run: (id, s) => engine.call("mesh.cling", { id, ...s.how }) },
    quads: { say: "retopology", run: (id, s, bare) => bare > 1 || engine.call("mesh.retopo", { id, ...s.how }) },
  });
  Object.assign(Piece.prototype, {
    bend(x, o = {}) {
      const way = typeof x === "number" ? { front: x } : x, to = K.wordsOf(way, K.say(this) + " bend").reduce((s, [, d, v]) => V.add(s, V.mul(d, Number(v))), [0, 0, 0]), deg = V.len(to);
      if (!(deg > 0)) throw new Error(K.say(this) + ": use bend({ front: 35 }) to specify direction and total bend in degrees");
      const dir = V.norm(to), at = root(this, o, "bend", dir);
      if (Math.abs(V.dot(at.axis, dir)) > 0.01) throw new Error(K.say(this) + ": bend direction cannot share the from axis");
      work(this, "bend", { how: "bend", to: dir, deg, ...at });
      return this;
    },
    twist(deg, o = {}) {
      if (!Number.isFinite(deg)) throw new Error(K.say(this) + ": twist requires the total rotation in degrees");
      work(this, "twist", { how: "twist", deg, ...root(this, o, "twist") });
      return this;
    },
    taper(k, o = {}) {
      const l = Array.isArray(k) ? k : [1, k];
      if (!l.every((x) => Number.isFinite(x) && x >= 0)) throw new Error(K.say(this) + ": taper expects an end scale (0.4) or a sequence of scales ([1, 1.2, 0.3])");
      work(this, "taper", { how: "taper", scales: l, ...root(this, o, "taper") });
      return this;
    },
    quads(edge) {
      if (!(edge > 0)) throw new Error(K.say(this) + ": quads needs a cell edge length in meters: quads(0.02)");
      work(this, "quads", { edge });
      return this;
    },
    wrap(x, o = {}) {
      if (!(x instanceof Piece)) throw new Error(K.say(this) + ": wrap requires a target part: wrap(bottle, { at: bottle.front })");
      K.allowed("wrap", this.name, o, ["at", "gap", "spin"]);
      const { key, frame } = K.bodyOf(x), s = K.spot(o.at ?? x.front, "front"), found = K.glance(() => s.find(null)), h = s instanceof Spot ? found : x.closestPoint(found.p);
      const n = h.normal ?? h.n, side = (d) => Fr.dir(frame, d), up = Math.abs(V.dot(n, side(Y))) > 0.9 ? side([0, 0, -1]) : side(Y);
      const y = V.turn(V.norm(V.flat(up, n)), n, o.spin ?? 0), size = this.size, [mid, low] = K.glance(() => [this.mid, this.sup([0, 0, -1])]), pivot = [mid[0], mid[1], -low];
      const f = { m: [V.cross(y, n), y, n], t: [0, 0, 0], s: size, flip: this.flip }, rel = Fr.then(Fr.inv(frame), { ...f, t: V.sub(h.point ?? h.p, Fr.point(f, pivot)) });
      work(this, "wrap", { key, frame: rel, pivot, gap: (o.gap ?? 0.0003) / size });
      K.links.push([this, x]);
      this.base = x;
      return this.place((me) => { const g = Fr.then(x.seen(me.parent), rel); return { ...g, s: g.s * me.size / size }; }, "wrap onto another part");
    },
  });
})();

"use strict";
(() => {
  const { V, Fr, X, Y, Z, WORDS, Piece } = K;
  const plain = (x) => !!x && K.record(x) && !(x instanceof Piece);
  const VIEW = { top: [Z, X, Y], bottom: [X, Z, V.mul(Y, -1)], front: [X, Y, Z], back: [Y, X, V.mul(Z, -1)], left: [Y, Z, X], right: [Z, Y, V.mul(X, -1)] };
  const WRITE = { top: "[x, z]", bottom: "[x, z]", front: "[x, y]", back: "[x, y]", left: "[z, y]", right: "[z, y]" };
  const TURNED = ["top", "back", "left"];
  const LINE = ["from", "line", "at", "curve", "both", "gap", "hem", "round", "lip", "duct", "through"], OWN = ["inside", "outside", "gap", "hem", "round", "lip", "rim", "thick", "skin"];

  const spline = (p, shut) => {
    const n = p.length, t = [0], m = shut ? n + 6 : n, q = Array.from({ length: m }, (_, i) => p[(i + (shut ? n * 3 - 3 : 0)) % n]);
    for (let i = 1; i < m; i++) t.push(t[i - 1] + Math.max(1e-9, Math.hypot(q[i][0] - q[i - 1][0], q[i][1] - q[i - 1][1])));
    const bend = [0, 1].map((k) => {
      const c = Array(m).fill(0), d = Array(m).fill(0), b = Array(m).fill(0);
      for (let i = 1; i < m - 1; i++) {
        const h = t[i] - t[i - 1], g = t[i + 1] - t[i], w = 2 * (h + g) - h * c[i - 1];
        c[i] = g / w;
        d[i] = (6 * ((q[i + 1][k] - q[i][k]) / g - (q[i][k] - q[i - 1][k]) / h) - h * d[i - 1]) / w;
      }
      for (let i = m - 2; i > 0; i--) b[i] = d[i] - c[i] * b[i + 1];
      return b;
    });
    const out = [], [from, to] = shut ? [3, n + 3] : [0, m - 1];
    for (let i = from; i < to; i++) {
      const h = t[i + 1] - t[i], many = Math.max(6, Math.round(24 / Math.max(1, K.detail)));
      for (let j = 0; j < many; j++) {
        const b = j / many, a = 1 - b;
        out.push([0, 1].map((k) => a * q[i][k] + b * q[i + 1][k] + ((a ** 3 - a) * bend[k][i] + (b ** 3 - b) * bend[k][i + 1]) * h * h / 6));
      }
    }
    return shut ? out : [...out, q[m - 1]];
  };
  const curved = (line, who) => {
    if (!Array.isArray(line) || line.length < 3) throw new Error(who + ": curve requires a loop of at least three points");
    const at = (p) => (Array.isArray(p) ? p : p.at), stops = line.map((p, i) => (Array.isArray(p) ? -1 : i)).filter((i) => i >= 0);
    if (!stops.length) return spline(line.map(at), true);
    const run = stops.map((s, k) => { const e = stops[(k + 1) % stops.length], n = (e - s + line.length - 1) % line.length + 1; return spline(Array.from({ length: n + 1 }, (_, i) => at(line[(s + i) % line.length])), false); });
    const far = (p, q) => Math.hypot(p[0] - q[0], p[1] - q[1]), unit = (p, q) => [0, 1].map((k) => (q[k] - p[k]) / far(p, q));
    const clip = (r, l) => {
      let i = 1;
      while (i < r.length - 2 && l > far(r[i - 1], r[i])) l -= far(r[i - 1], r[i++]);
      const t = Math.min(1, l / far(r[i - 1], r[i]));
      return [[0, 1].map((k) => r[i - 1][k] + (r[i][k] - r[i - 1][k]) * t), ...r.slice(i)];
    };
    const turn = run.map((r, k) => {
      const last = run[(k + run.length - 1) % run.length], c = r[0], u = unit(c, last.at(-2)), v = unit(c, r[1]), half = Math.acos(Math.max(-1, Math.min(1, u[0] * v[0] + u[1] * v[1]))) / 2;
      return { c, half, cut: (line[stops[k]].round ?? 0) / Math.tan(half) };
    });
    return run.flatMap((r, k) => {
      const end = turn[(k + 1) % run.length].cut, whole = r.reduce((s, p, i) => (i ? s + far(p, r[i - 1]) : 0), 0);
      if (turn[k].cut + end > whole) throw new Error(who + ": rounding radius too large for the distance between corners");
      const body = clip(clip(r, turn[k].cut).reverse(), end).reverse(), last = run[(k + run.length - 1) % run.length], from = clip([...last].reverse(), turn[k].cut)[0], w = Math.sin(turn[k].half);
      const arc = turn[k].cut > 0 ? Array.from({ length: 11 }, (_, i) => { const t = (i + 1) / 12, a = (1 - t) ** 2, b = 2 * t * (1 - t) * w, d = t * t; return [0, 1].map((q) => (a * from[q] + b * turn[k].c[q] + d * body[0][q]) / (a + b + d)); }) : [];
      return [...arc, ...body.slice(0, turn[(k + 1) % run.length].cut > 0 ? undefined : -1)];
    });
  };
  const ring = (l, who) => {
    const got = l.curve ? curved(l.line, who) : K.ring(l.line, who);
    if (Array.isArray(got) && Array.isArray(got[0])) return got.map((p) => [p[0] + (l.at?.[0] ?? 0), p[1] + (l.at?.[1] ?? 0)]);
    if (!Array.isArray(l.at) || l.at.length !== 2) throw new Error(who + " line requires a center at when specifying a radius: " + WRITE[l.from]);
    const [a, b] = [].concat(got), n = Math.round(180 / Math.sqrt(Math.max(1, K.detail)));
    return Array.from({ length: n }, (_, i) => [l.at[0] + a * Math.cos(2 * Math.PI * i / n), l.at[1] + (b ?? a) * Math.sin(2 * Math.PI * i / n)]);
  };
  const cuts = (l, o, inside, who) => [].concat(l ?? []).flatMap((c, i) => {
    const name = who + " " + (inside ? "inside" : "outside") + " #" + (i + 1) + " line", odd = plain(c) ? Object.keys(c).find((k) => !LINE.includes(k)) : "";
    if (odd !== undefined) throw new Error(name + (odd ? " does not recognize " + odd + ". Options: " + LINE.join(", ") : ". Use { from: \"top\", line: [[x, z], …] }"));
    if (!VIEW[c.from]) throw new Error(name + " from must specify a viewing side: " + Object.keys(VIEW).join(", "));
    const own = ring(c, name), side = c.from === "left" || c.from === "right", flat = (r) => (TURNED.includes(c.from) ? r.map(([a, b]) => [b, a]) : r), d = c.duct;
    if (inside && c.both && side) throw new Error(name + ": side views do not support inside: both. Cut one side then use .clone(\"right\").mirror()");
    if (d && (!plain(d) || !Array.isArray(d.to))) throw new Error(name + " duct expects { to: [x, y, z], scale: 0.8 } or a list of points for to");
    const over = (r) => r.map(([a, b]) => [-a, b]), turn = (d, k) => d && { to: (Array.isArray(d.to[0]) ? d.to : [d.to]).map((p) => [p[0] * k, p[1], p[2]]), scale: d.scale };
    const one = (from, rings, k) => ({ axes: VIEW[from], rings: rings.map(flat), inside, gap: c.gap ?? o.gap, hem: c.hem ?? o.hem, lip: c.lip ?? o.lip, round: c.round ?? o.round, through: c.through, duct: turn(d, k) });
    if (!c.both) return [one(c.from, [own], 1)];
    if (side) return [one(c.from, [own], 1), { ...one(c.from, [own], -1), axes: VIEW[c.from === "left" ? "right" : "left"], rings: [TURNED.includes(c.from) ? own : own.map(([a, b]) => [b, a])] }];
    return inside ? [one(c.from, [own, over(own)], 1)] : [one(c.from, [own], 1), one(c.from, [over(own)], -1)];
  });

  const JOIN = { open: -1, 0: 0, 1: 1, 2: 2 };
  const under = (base) => {
    const { key, frame } = K.bodyOf(base);
    base.guide();
    return { key, frame, mesh: base.redo?.[0] === "mesh.kept" && base.stretch.every((k) => k === 1) ? base.redo[1].key : undefined };
  };
  const middle = (l) => {
    const far = l.map((p, i) => (i ? Math.hypot(p[0] - l[i - 1][0], p[1] - l[i - 1][1]) : 0)), all = far.reduce((a, b) => a + b, 0);
    let left = all / 2;
    for (let i = 1; i < l.length; left -= far[i++]) if (left <= far[i]) return [0, 1].map((k) => l[i - 1][k] + (l[i][k] - l[i - 1][k]) * left / far[i]);
  };
  API.dent = (...l) => {
    const [name, base, o = {}] = typeof l[0] === "string" ? l : ["dent", ...l], who = "dent “" + name + "”";
    if (!(base instanceof Piece) || !VIEW[o.from] || !Array.isArray(o.edges) || o.edges.length < 2) throw new Error(who + " expects dent(\"recess\", base, { from: \"left\", edges: [{ line: [[z, y], …], join: 2 }, …], depth: 0.06 }). Connect edges end to end in a loop. Use join 2 or 1 for smooth joins, 0 for a crease or \"open\" for a break");
    K.allowed("dent", name, o, ["from", "edges", "depth", "both"]);
    const sides = o.edges.map((e, i) => {
      const own = who + " #" + (i + 1) + " edge";
      if (!plain(e) || !(String(e.join ?? 2) in JOIN) || !Array.isArray(e.line) || e.line.length < 2 || !e.line.every((p) => Array.isArray(p) && p.length === 2 && p.every(Number.isFinite))) throw new Error(own + " expects { line: [" + WRITE[o.from] + ", …], join: 2 | 1 | 0 | \"open\" }");
      return { line: e.line.length > 2 ? spline(e.line, false) : e.line, join: JOIN[e.join ?? 2] };
    });
    sides.forEach((s, i) => {
      const n = sides[(i + 1) % sides.length], a = s.line.at(-1), b = n.line[0], gap = Math.hypot(a[0] - b[0], a[1] - b[1]);
      if (gap > 0.002) throw new Error(who + " #" + (i + 1) + " edge endpoint differs from the start of the next edge by " + (gap * 1000).toFixed(1) + " mm. Connect edges end to end in order to close the loop");
      n.line[0] = a;
    });
    const all = sides.flatMap((s) => s.line), open = sides.find((s) => s.join < 0), depth = Array.isArray(o.depth) ? o.depth : [[...(open ? middle(open.line) : [0, 1].map((k) => all.reduce((s, p) => s + p[k], 0) / all.length)), o.depth ?? 0.03]];
    const side = o.from === "left" || o.from === "right", other = side ? (o.from === "left" ? "right" : "left") : o.from, flat = (from, r) => (TURNED.includes(from) ? r.map(([a, b, ...d]) => [b, a, ...d]) : r), over = (r) => (side ? r : r.map(([a, ...b]) => [-a, ...b]));
    const one = (from, turn) => ({ axes: VIEW[from], sides: sides.map((s) => ({ line: flat(from, turn(s.line)), join: s.join })), depth: flat(from, turn(depth)) });
    const got = K.tellOff("__feel", { op: "dent", of: under(base), dents: [one(o.from, (r) => r), ...(o.both ? [one(other, over)] : [])] }, who);
    const { from, edges, depth: _, both, ...more } = o;
    return Object.assign(new Piece(name, "mesh", { id: K.fresh("_dent"), box: got.box }, more), { own: true, redo: ["mesh.kept", { key: got.key }, true], asis: true, seams: got.seams.map((s) => ({ ...s, join: s.join < 0 ? "open" : s.join })) });
  };
  API.panel = (...l) => {
    const [name, base, o = {}] = typeof l[0] === "string" ? l : ["panel", ...l], who = "panel “" + name + "”";
    if (!(base instanceof Piece)) throw new Error(who + " expects panel(\"hood\", base, { inside: { from: \"top\", line: [[x, z], …] }, gap: 0.004, hem: 0.015, round: 0.0015 }). The base may be a sheet, fill or another part");
    K.allowed("panel", name, o, OWN);
    const list = [...cuts(o.inside, o, true, who), ...cuts(o.outside, o, false, who)], rim = o.rim === true ? { hem: o.hem, round: o.round, lip: o.lip } : o.rim;
    if (!list.length && !rim) throw new Error(who + " requires inside (keep interior) or outside (remove interior)");
    const got = K.tellOff("__feel", { op: "panel", of: under(base), cuts: list, rim, thick: o.thick, coarse: K.detail > 1 ? K.detail : undefined }, who);
    if (!got) throw new Error(who + " has nothing left after cutting");
    got.missed.forEach((k) => engine.call("__warn", who + " cut " + (k + 1) + " missed the surface. Check from and line placement"));
    const { inside, outside, gap, hem, round, lip, thick, skin, rim: _, ...more } = o;
    return Object.assign(new Piece(name, "mesh", { id: K.fresh("_panel"), box: got.box }, more), { own: true, redo: ["mesh.kept", { key: got.key, cut: thick ? (skin ? { mat: K.paint(skin) } : null) : undefined }, !thick], asis: true });
  };
})();

"use strict";
(() => {
  const { V, Fr } = K;
  const six = (v) => +v.toFixed(5);
  const spin = ({ at, axis, slide }, v) => {
    if (slide) return { ...Fr.ID, t: V.mul(axis, v) };
    const m = Fr.ID.m.map((c) => V.turn(c, axis, v));
    return { ...Fr.ID, m, t: V.sub(at, Fr.app(m, at)) };
  };
  const flat = (f) => [...f.m, f.t].flat();

  const rig = (list, { host, named }) => {
    const groups = [], known = new Map(), group = (ids) => { const k = ids.join("|"); if (!known.has(k)) known.set(k, groups.push(ids) - 1); return known.get(k); };
    const asms = new Map(), loose = list.filter((j) => j.asm === undefined).sort((a, b) => b.ids.length - a.ids.length);
    for (const j of list) if (j.asm !== undefined && !asms.has(j.asm)) { const p = K.poser(host(j.asm)); asms.set(j.asm, { ...p, ids: p.pieces.map((k) => named(k)), lines: p.lines.map((l) => ({ ...l, ids: named(l.piece) })) }); }
    const skip = new Set(), gone = (a, b) => V.len(V.sub(a.t, b.t)) > 1e-5 || a.m.some((c, i) => V.len(V.sub(c, b.m[i])) > 1e-5);
    const at = (values, from) => {
      const states = new Map(), move = [], own = new Map();
      for (const [k, p] of asms) {
        const frames = p.at(Object.fromEntries(list.filter((j) => j.asm === k && values.has(j)).map((j) => [j.of, values.get(j)])), from?.get(k) ?? p.frames);
        if (!frames) return null;
        states.set(k, frames);
        for (const l of p.lines) if (l.ends.some((e) => gone(frames[e], p.frames[e]))) l.ids.forEach((n) => skip.add(n));
        p.move(frames).forEach((f, i) => p.ids[i].length && move.push([group(p.ids[i]), flat(f)]));
      }
      for (const j of loose) if (values.has(j)) for (const id of j.ids) own.set(id, Fr.then(own.get(id) ?? Fr.ID, spin(j, values.get(j))));
      for (const [id, f] of own) move.push([group([id]), flat(f)]);
      return { states, move };
    };
    const value = (j) => (j.asm === undefined ? 0 : asms.get(j.asm).value(j.of)), range = (j) => (j.asm === undefined ? j.range : asms.get(j.asm).range(j.of));
    K.clear();
    return { groups, at, value, range, skip, rest: null };
  };

  const chase = (rig, values) => {
    const step = (u, near) => { const s = rig.at(values(u), near?.states); return s && { u, ...s }; };
    const list = [], out = { steps: 0, most: 0, hit: null, end: 1 };
    let last = null, pending = [];
    for (let i = 0; i <= 12; i++) {
      const s = step(i / 12, last);
      if (!s) { Object.assign(out, { end: i / 12, stuck: true }); break; }
      if (last) pending.push([last, s]);
      list.push(last = s);
    }
    let look = [...list];
    for (let round = 0; round < 16 && (pending.length || look.length); round++) {
      const poses = [...new Set([...look, ...pending.flat()])], at = new Map(poses.map((s, i) => [s, i]));
      const got = K.tellOff("__space", { op: "sweep", groups: rig.groups, rest: rig.rest ?? undefined, skip: [...rig.skip], poses: poses.map((s) => s.move), look: look.map((s) => at.get(s)), pairs: pending.map((p) => p.map((s) => at.get(s))) });
      [rig.rest, rig.before] = [got.rest, got.before];
      out.steps += look.length;
      got.met.forEach(({ most, hit }, i) => {
        if (hit && (!out.hit || look[i].u < out.hit.u)) out.hit = { u: look[i].u, ...hit };
        look[i].most = most;
      });
      const wide = pending.filter(([a, b], i) => got.open[i] && a.u < (out.hit?.u ?? Infinity) && b.u - a.u > 1e-5);
      [look, pending] = [[], []];
      for (const [a, b] of wide) {
        const mid = out.steps + look.length < 6000 ? step((a.u + b.u) / 2, a) : (out.rough = true, null);
        if (!mid) continue;
        look.push(mid);
        list.push(mid);
        pending.push([a, mid], [mid, b]);
      }
    }
    if (pending.length) out.rough = true;
    const till = out.hit?.u ?? Infinity;
    out.most = list.reduce((m, s) => (s.u < till && s.most > m ? s.most : m), 0);
    return out;
  };

  const told = ({ hit, most, steps, rough }, rig) => ({ ok: !hit, steps, most: six(most), ...(rough && { rough }), ...(rig.before?.length && { before: rig.before }), ...(rig.skip.size && { unchecked: [...rig.skip] }), ...(hit && { part: hit.part, hits: hit.hits, deep: hit.deep, at: hit.at }) });
  K.sweep = (all, plan, ways) => {
    if (plan === undefined) {
      const led = all.filter((j) => !j.led);
      return (led.length ? led : all).map((j) => {
        const r = rig([j], ways), v0 = r.value(j), [lo, hi] = r.range(j), v = API.clamp(v0, lo, hi), runs = [hi, lo].filter((e) => Math.abs(e - v) > 1e-9).map((e) => ({ e, ...chase(r, (u) => new Map([[j, API.lerp(v, e, u)]])) }));
        const t = (x, u) => API.lerp(v, x.e, u), hit = runs.filter((x) => x.hit).sort((a, b) => Math.abs(t(a, a.hit.u) - v) - Math.abs(t(b, b.hit.u) - v))[0];
        const ends = runs.map((x) => t(x, x.stuck ? x.end : 1)).concat(v);
        return { who: j.who, range: [Math.min(...ends), Math.max(...ends)].map(six), ...told({ hit: hit?.hit, most: Math.max(0, ...runs.map((x) => x.most)), steps: runs.reduce((s, x) => s + x.steps, 0), rough: runs.some((x) => x.rough) }, r), ...(hit && { stops: six(t(hit, hit.hit.u)) }) };
      });
    }
    const names = [...new Set(all.map((j) => j.of))], HOW = "{ hinge: [0, 90], drawer: [0, 0.4, 0.5, 1] }: start and end values, then optional timeline start and end (0 to 1, default: entire timeline)";
    if (!plan || typeof plan !== "object" || Array.isArray(plan) || !Object.keys(plan).length) throw new Error("sweep expects a second argument like " + HOW);
    const moves = Object.entries(plan).map(([n, x]) => {
      const l = all.filter((j) => j.of === n || j.who === n);
      if (l.length !== 1) throw new Error("sweep " + (l.length ? "Multiple joints named " + n + ". Specify the full name: " + l.map((j) => j.who).join(", ") : "No joint named " + n + ". Available: " + names.join(", ")));
      if (!Array.isArray(x) || ![2, 4].includes(x.length) || !x.every(Number.isFinite) || x.length === 4 && !(x[2] >= 0 && x[3] <= 1 && x[2] < x[3])) throw new Error("sweep " + n + " expects " + HOW);
      return { j: l[0], n, from: x[0], to: x[1], a: x[2] ?? 0, b: x[3] ?? 1 };
    });
    const r = rig(moves.map((m) => m.j), ways), at = (m, u) => API.lerp(m.from, m.to, API.clamp((u - m.a) / (m.b - m.a), 0, 1));
    for (const m of moves) {
      const l = r.range(m.j);
      for (const v of [m.from, m.to]) if (l && (v < l[0] - 1e-9 || v > l[1] + 1e-9)) throw new Error("sweep " + m.n + " must be " + l.map(six).join(" … ") + ", got " + v);
    }
    const out = chase(r, (u) => new Map(moves.map((m) => [m.j, at(m, u)]))), stop = out.hit?.u ?? (out.stuck ? out.end : null);
    return { ...told(out, r), ...(stop !== null && { ok: false, stops: six(stop), joints: Object.fromEntries(moves.map((m) => [m.n, six(at(m, stop))])) }), ...(out.stuck && !out.hit && { stuck: "These joint values cannot be satisfied simultaneously" }) };
  };
})();

"use strict";
(() => {
  const { V, Fr, X, Y, Z, WORDS, Spot, Piece, Point } = K;
  const AXES = [X, Y, Z], PAIRS = [[2, 1], [0, 2], [0, 1]];
  K.facesOfBox = ["left", "top", "front", "right", "bottom", "back"];
  K.axisOfFace = (side) => {
    if (!K.facesOfBox.includes(side)) throw new Error("Expected a box face, got " + side);
    return K.facesOfBox.indexOf(side) % 3;
  };
  K.dim = (v, name, zero = false) => {
    if (!Number.isFinite(v) || (zero ? v < 0 : v <= 0)) throw new Error(name + " must be " + (zero ? "nonnegative" : "positive") + " meters");
    return v;
  };
  K.dims = (size, n, name) => {
    if (!Array.isArray(size) || size.length !== n) throw new Error(name + " requires " + n + " dimensions");
    return Array.from(size, (x) => K.dim(x, name));
  };
  K.signed = (v, name) => {
    if (!Number.isFinite(v)) throw new Error(name + " must be finite");
    return v;
  };
  K.options = (o, keys, who) => {
    if (!o || !K.record(o)) throw new Error(who + " expects named options");
    for (const key of Object.keys(o)) if (!keys.includes(key)) throw new Error(who + " does not recognize " + key + ". Options: " + keys.join(", "));
  };
  K.specArgs = (args, fallback) => {
    const name = typeof args[0] === "string" ? args.shift() : fallback;
    if (!name.trim()) throw new Error(fallback + " requires a nonempty name");
    return [name, ...args];
  };
  const aligned = (d) => d.findIndex((x) => Math.abs(x) > 1 - 1e-9);
  const bounds = (l) => [0, 1].map((f) => [0, 1].map((k) => l.reduce((s, p) => (f ? Math.max(s, p[k]) : Math.min(s, p[k])), f ? -Infinity : Infinity)));
  const circle = (r) => Array.from({ length: 48 }, (_, i) => [r[0] * API.cosd(i * 7.5), r[1] * API.sind(i * 7.5)]);
  const disc = (at, r) => ({ at, r: Array.isArray(r) ? r : [r, r] });
  const BENT = ["bend", "twist", "taper", "wrap"];
  const bent = K.bent = (p) => p.kind === "csg" && p.spec.steps.some((s) => BENT.includes(s.op));
  const carried = (p) => {
    let q = p, g = Fr.ID;
    while ((q.husk || q.spec?.chain) && !bent(q)) {
      const k = q.kids[0];
      g = Fr.then(g, k.local());
      q = k;
    }
    return [q, g];
  };
  const ends = (q, axis, sign) => {
    if (q.kind === "cylinder" && axis === 1) return disc([0, sign * q.spec.h / 2 * q.stretch[1], 0], [0, 2].map((k) => (sign > 0 ? q.spec.r_top : q.spec.r) * q.stretch[k]));
    if (q.kind === "lathe" && axis === 1) {
      const l = q.spec.profile, far = l.reduce((m, p) => Math.max(m, sign * p[1]), -Infinity), r = Math.max(...l.filter((p) => sign * p[1] > far - 1e-9).map((p) => p[0]));
      return r > 0 ? disc([0, sign * far * q.stretch[1], 0], [0, 2].map((k) => r * q.stretch[k])) : null;
    }
    if (q.kind === "limb" && q.opts.crisp && !q.opts.strip) {
      const l = q.path().map((p) => V.had(p, q.stretch)), [a, b] = sign * (l.at(-1)[axis] - l[0][axis]) > 0 ? [l.at(-1), l.at(-2)] : [l[0], l[1]], r = [].concat(q.spec.r);
      const way = V.norm(V.sub(a, b));
      return Math.abs(way[axis]) > 1 - 1e-9 ? disc(a, (a === l[0] ? r[0] : r.at(-1)) * q.stretch[(axis + 1) % 3]) : null;
    }
  };
  const plate = (q, axis, sign) => {
    const [sx, sy, sz] = q.stretch, l = q.spec.outline.map(([x, y]) => [x * sx, y * sy]), half = q.spec.depth * sz / 2;
    if (axis === 2) {
      const [lo, hi] = bounds(l), c = [0, 1].map((k) => (lo[k] + hi[k]) / 2);
      return { l: l.map(([x, y]) => [x - c[0], y - c[1]]), at: [c[0], c[1], sign * half] };
    }
    const far = Math.max(...l.map((p) => sign * p[axis])), on = l.map((p) => sign * p[axis] > far - 1e-7), run = l.filter((_, i) => on[i] && (on[(i + 1) % l.length] || on[(i + l.length - 1) % l.length]));
    if (run.length < 2) return null;
    const side = run.map((p) => p[1 - axis]), lo = Math.min(...side), hi = Math.max(...side), at = [0, 0, 0];
    at[axis] = sign * far;
    at[1 - axis] = (lo + hi) / 2;
    const w = (hi - lo) / 2;
    return { l: axis === 0 ? [[half, w], [-half, w], [-half, -w], [half, -w]] : [[w, half], [-w, half], [-w, -half], [w, -half]], at };
  };
  const plane = (p, n) => {
    const [q, g] = carried(p), d = Fr.dirBack(g, n), axis = aligned(d), sign = axis < 0 ? 1 : Math.sign(d[axis]);
    const put = (m, at, l, more) => {
      const [lo, hi] = bounds(l);
      return { piece: p, m: m.map((v) => Fr.dir(g, v)), t: Fr.point(g, at), axis, sign, lo, hi, outline: l, flat: true, ...more };
    };
    if (axis >= 0) {
      if (q.kind === "box") {
        const h = AXES.map((a) => q.sup(a)), [u, v] = PAIRS[axis], at = V.mul(AXES[axis], sign * h[axis]), l = [[1, 1], [-1, 1], [-1, -1], [1, -1]].map(([x, y]) => [x * h[u], y * h[v]]);
        return put(AXES, at, l, { rect: true });
      }
      const end = ends(q, axis, sign);
      if (end) return put(AXES, end.at, circle(end.r), { disc: end.r[0] === end.r[1] ? end.r[0] : undefined });
      const cut = q.kind === "extrude" && plate(q, axis, sign);
      if (cut) return put(AXES, cut.at, cut.l, { rect: axis !== 2 });
    }
    const k = aligned(n), m = k >= 0 ? AXES : (() => { const [, up] = K.tangent(n); return [V.cross(up, n), up, n]; })(), i = k >= 0 ? k : 2, [u, v] = PAIRS[i].map((j) => m[j]);
    let base = q;
    while (base.kind === "csg" && base.stood && !bent(base)) base = base.stood;
    const reach = (a) => V.dot(g.t, a) + g.s * base.sup(Fr.dirBack(g, a)), span = [u, v].map((a) => [-reach(V.mul(a, -1)), reach(a)]), c = span.map(([a, b]) => (a + b) / 2), h = span.map(([a, b]) => (b - a) / 2);
    const at = V.add(V.add(V.mul(n, reach(n)), V.mul(u, c[0])), V.mul(v, c[1])), l = [[1, 1], [-1, 1], [-1, -1], [1, -1]].map(([x, y]) => [x * h[0], y * h[1]]);
    return { piece: p, m, t: at, axis: i, sign: k >= 0 ? Math.sign(n[k]) : 1, lo: [-h[0], -h[1]], hi: h, outline: l, flat: false, rect: true };
  };
  const normalOf = (f) => V.mul(f.m[f.axis], f.sign);
  const shifted = (f, p) => {
    const d = V.sub(p, f.t), [u, v] = PAIRS[f.axis], off = [V.dot(d, f.m[u]), V.dot(d, f.m[v])], less = (q) => [q[0] - off[0], q[1] - off[1]];
    return { ...f, t: V.add(f.t, V.add(V.mul(f.m[u], off[0]), V.mul(f.m[v], off[1]))), lo: less(f.lo), hi: less(f.hi), outline: f.outline.map(less), disc: undefined, moved: off };
  };
  K.faceOf = (x) => {
    const law = K.cellOf(x)?.law;
    if (law?.face) return law.face(x);
    if (x instanceof K.Anchor) throw new Error("This is a single position, not a face. Use the face it was placed on, or face.region(depth)");
    if (x instanceof Piece) throw new Error("Choose a face of " + K.say(x) + ", e.g. .top or .front");
    if (!(x instanceof Spot) || !x.piece || x instanceof K.Line || x instanceof K.Corner) throw new Error("Expected a face like top.bottom, panel.front or a region side");
    const p = x.piece;
    if (p.due) K.settle(p);
    if (x.end !== undefined) {
      if (x.end > 0 && x.end < 1) throw new Error(K.say(p) + ".along is a point on a line, not a face");
      const a = x.find(p);
      return plane(p, a.n);
    }
    const d = x.sky ? V.norm(Fr.dirBack(p.seen(null), Y)) : x.d, base = plane(p, d);
    if (!Object.keys(x.off).length && !x.turns.length) return base;
    const a = x.find(p), n = V.norm(a.n);
    if (V.dot(n, normalOf(base)) > 1 - 1e-6 && Math.abs(V.dot(V.sub(a.p, base.t), n)) < 1e-6) return shifted(base, a.p);
    const near = plane(p, n);
    return { ...shifted(near, a.p), t: a.p, flat: false };
  };
  K.faceAxes = (f) => PAIRS[f.axis];
  K.faceNormal = normalOf;
  K.facePoint = (f, x, y, out = 0) => {
    const [u, v] = PAIRS[f.axis];
    return V.add(V.add(V.add(f.t, V.mul(f.m[u], x)), V.mul(f.m[v], y)), V.mul(normalOf(f), out));
  };
  K.onFace = (f, x, y) => {
    const n = normalOf(f), p = K.facePoint(f, x, y);
    if (f.flat || !f.piece) return { p, n };
    const off = V.flat(V.sub(p, f.piece.mid), n);
    try {
      return K.probe(f.piece, n, off, true);
    } catch { return { p, n }; }
  };
  K.faceFrame = (f, unit = 1) => {
    const s = f.piece ? K.scaleOf(f.piece) / unit : 1;
    return { s, f: { m: f.m, t: f.t, s: 1 / s, flip: false }, size: [0, 1].map((k) => (f.hi[k] - f.lo[k]) * s), mid: [0, 1].map((k) => (f.hi[k] + f.lo[k]) / 2 * s) };
  };
  K.shaped = (p) => K.relations(p).some((op) => op.kind === "cutout" || op.kind === "boss" || op.kind === "shell");
  K.onPlane = (x, space) => {
    const it = K.faceOf(x), f = x.piece.seen(space), n = V.norm(Fr.dir(f, normalOf(it)));
    return { p: Fr.point(f, it.t), n, m: AXES.map((a) => Fr.dir(f, a)), t: K.tangent(n), who: null, d: Fr.dir(f, x.d) };
  };
  K.steady = (x, space) => {
    if (x instanceof Spot && x.piece && x.end === undefined && !x.sky && !K.cellOf(x) && !(x instanceof K.Line) && !(x instanceof K.Corner) && x.constructor === Spot) {
      const it = K.faceOf(x), f = x.piece.seen(space ?? null);
      if (it.flat) return { ...x.find(space), p: Fr.point(f, it.t), n: V.norm(Fr.dir(f, normalOf(it))) };
    }
    return x.find(space);
  };
  const world = (x) => K.glance(() => x.find(null));
  const own = (name, get) => Object.defineProperty(Spot.prototype, name, { configurable: true, get, set(v) { Object.defineProperty(this, name, { value: v, writable: true, enumerable: true, configurable: true }); } });
  own("normal", function () { return world(this).n; });
  own("position", function () { return world(this).p; });
  own("size", function () { return K.glance(() => K.faceFrame(K.faceOf(this)).size); });
  K.isFace = (x) => {
    if (!(x instanceof Spot) || x instanceof Point) return false;
    try {
      return K.glance(() => !!K.faceOf(x));
    } catch { return false; }
  };
  K.sideWord = (n) => Object.keys(WORDS).find((w) => K.facesOfBox.includes(w) && V.dot(WORDS[w], n) > 1 - 1e-9);
})();

"use strict";
(() => {
  const { V, Fr, WORDS, Piece, Spot, Y, Z } = K;
  const faces = ["right", "bottom", "back", "left", "top", "front"];
  const sides = ["left", "right", "up", "down", "front", "back", "ownLeft", "ownRight"];
  const names = ["width", "height", "depth"];
  const positive = (x) => Number.isFinite(x) && x > 0;
  const axis = (d) => d.findIndex(Boolean);
  const check = (o, keys, who) => {
    if (!o || !K.record(o) || Object.keys(o).some((k) => !keys.includes(k))) throw new Error(who + " requires an object with only the following keys: " + keys.join(", "));
  };
  const meters = (x = 0) => {
    if (!Number.isFinite(x) || x < 0) throw new Error("gap must be nonnegative (meters)");
    return x;
  };
  const margins = (gap = 0, who) => {
    if (typeof gap !== "number") check(gap, faces, who + " gap");
    return faces.map((k) => meters(typeof gap === "number" ? gap : gap[k]));
  };
  const inset = (size, gap, who) => {
    const g = margins(gap, who), inner = size.map((x, i) => x - (g[i] + g[i + 3])), i = inner.findIndex((x) => !positive(x));
    if (i >= 0) throw new Error(who + " leaves no usable " + names[i] + ". Reduce gap");
    return [inner, size.map((_, i) => (g[i] - g[i + 3]) / 2)];
  };
  const trackSizes = (tracks, available) => {
    let used = 0, weight = 0;
    const sizes = Array.from(tracks, (track, j) => {
      if (track === "auto") track = "1fr";
      const match = typeof track === "string" && /^(\d*\.?\d+)(fr|%)$/.exec(track);
      const value = match ? Number(match[1]) : track;
      if (!positive(value)) throw new Error("split tracks[" + j + "] must be positive meters, a positive fr value, a positive percentage or auto");
      if (match && match[2] === "fr") {
        weight += value;
        return -value;
      }
      const length = match ? available * (value / 100) : value;
      used += length;
      return length;
    });
    const rest = available - used, tolerance = available * 1e-12;
    if (rest < -tolerance) throw new Error("split tracks exceed available space after gaps");
    if (!weight && rest > tolerance) throw new Error("split tracks do not fill the available space. Increase sizes or add fr units");
    if (weight && rest <= tolerance) throw new Error("split tracks leave no room for fr units");
    return sizes.map((x) => {
      const length = x < 0 ? rest * (-x / weight) : x;
      if (!positive(length)) throw new Error("split track sizes are out of range");
      return length;
    });
  };
  const itemLimit = 100000;
  const fixedRow = (span, item, count, spacing) => {
    if (!positive(item)) throw new Error("split item must be positive (meters)");
    const autoGap = spacing === "auto";
    if (autoGap && count === "auto") throw new Error("split count and gap cannot both be auto");
    let gap = autoGap ? 0 : meters(spacing);
    const tolerance = span * 1e-12;
    const rest = (n) => span - (n * item + (n - 1) * gap);
    if (count === "auto") {
      let lo = 0, hi = itemLimit + 1;
      while (lo < hi) {
        const mid = Math.ceil((lo + hi) / 2);
        if (rest(mid) >= -tolerance) lo = mid;
        else hi = mid - 1;
      }
      count = lo;
    } else if (!Number.isSafeInteger(count) || count < 1) {
      throw new Error("Fixed-width split count must be a positive integer or auto");
    }
    if (count > itemLimit) throw new Error("Fixed-width split supports at most " + itemLimit + " items");
    if (count < 2) gap = 0;
    const free = rest(count);
    if (free < -tolerance) throw new Error("Specified item, count and gap do not fit");
    if (autoGap && count > 1 && free > tolerance) gap = free / (count - 1);
    return { count, gap };
  };
  const dims = ([width, height, depth]) => ({ width, height, depth });
  const part = ({ f, size }, offset, span, more) => ({ f: { ...f, t: Fr.point(f, offset) }, size: span, ...more });
  const thinned = (v, i, offset, length, more) => {
    const span = [...v.size], at = [0, 0, 0];
    span[i] = length;
    at[i] = offset;
    return part(v, at, span, more);
  };
  const splitSize = (size, { along, count, tracks, gap, item }) => {
    const i = axis(WORDS[along]);
    if (item !== undefined) ({ count, gap } = fixedRow(size[i], item, count, gap));
    else {
      count = tracks ? tracks.length : count;
      gap = meters(gap);
      if (!Number.isSafeInteger(count) || count < 1 || count > itemLimit) throw new Error("split count must be a positive integer up to " + itemLimit);
    }
    const available = size[i] - gap * (count - 1), equal = item ?? available / count;
    if (!positive(equal)) throw new Error("split leaves no usable " + names[i] + " after gaps. Reduce gap or cell count");
    return { i, count, gap, equal, lengths: tracks && trackSizes(tracks, available) };
  };
  K.law("region", { fields: ["size", "center", "up", "front"], solve({ size, center, up = Y, front = Z }) {
    return { f: { ...Fr.ID, t: center ?? [0, size[1] / 2, 0], m: Fr.basis(up, front) }, size };
  } });
  K.law("space", { solve: ({ name }, { host }, { of, unit, cell }) => {
    const spaces = of(host).spaces, v = Object.hasOwn(spaces, name) ? spaces[name] : undefined;
    if (!v) throw new Error("Unknown region: " + name);
    const s = K.scaleOf(cell.owner) / unit;
    return { ...v, f: { ...v.f, s: v.f.s / s }, size: V.mul(v.size, s) };
  } });
  K.law("bounds", { solve: (_, { piece }, { unit }) => {
    const s = K.scaleOf(piece) / unit;
    return { f: { ...Fr.ID, t: piece.mid, s: 1 / s }, size: V.mul(piece.extent, s) };
  } });
  K.law("inset", { fields: ["gap"], solve({ gap }, { from }, { of }) {
    const v = of(from), [inner, offset] = inset(v.size, gap, "inset");
    return { ...v, ...part(v, offset, inner) };
  } });
  K.law("side", { fields: ["thickness"], solve({ side, thickness }, { from }, { of }) {
    const v = of(from), d = WORDS[side], i = axis(d);
    if (!positive(thickness) || thickness > v.size[i] + 1e-12) throw new Error("face thickness must be positive (meters) and cannot exceed the available " + names[i]);
    return thinned(v, i, d[i] * (v.size[i] - thickness) / 2, thickness, { axis: i, normal: d });
  } });
  K.law("slice", { fields: ["at", "thick"], solve({ along, at, thick }, { from }, { of }) {
    const v = of(from), d = WORDS[along], i = axis(d);
    if (Math.abs(at) + thick / 2 > v.size[i] / 2 + 1e-9) throw new Error("slice reaches outside the space");
    return thinned(v, i, d[i] * at, thick, { axis: i });
  } });
  K.law("avoid", { fields: ["gap"], solve({ along, gap }, { from, obstacles }, { of, unit, cell }) {
    const v = of(from), { f, size } = v, d = WORDS[along], i = axis(d), half = size.map((x) => x / 2), eps = size.map((x) => Math.max(1e-8, x * 5e-7)), cuts = [];
    for (const p of obstacles) {
      const [lo, hi] = K.boundsAt(p, Fr.then(Fr.inv(f), p.seen(cell.owner ?? null)));
      if (half.some((h, j) => j !== i && Math.min(h, hi[j]) - Math.max(-h, lo[j]) <= eps[j])) continue;
      const a = Math.max(-half[i], (d[i] > 0 ? lo[i] : -hi[i]) - gap), b = Math.min(half[i], (d[i] > 0 ? hi[i] : -lo[i]) + gap);
      if (b - a > eps[i]) cuts.push([a, b]);
    }
    cuts.sort((a, b) => a[0] - b[0]);
    const cells = [];
    let cursor = -half[i];
    const emit = (end) => { if (end - cursor > eps[i]) cells.push(thinned(v, i, d[i] * (cursor + end) / 2, end - cursor)); };
    for (const [a, b] of cuts) {
      emit(a);
      cursor = Math.max(cursor, b);
    }
    emit(half[i]);
    return { cells, unit };
  } });
  const shelves = (cell) => [...cell.outputs].filter((c) => c.kind === "cell" && c.data.list === "gaps").flatMap((c) => [...c.outputs]).filter((op) => op.kind === "divider");
  K.law("split", { fields: ["tracks", "gap", "item"], fixed: { count: "the number of cells" }, spread: (cell, { gap }) => (gap === undefined ? [] : shelves(cell).map((op) => [op, { thick: gap }])), solve(o, { from }, { of }) {
    const v = of(from), { i, count, gap, equal, lengths } = splitSize(v.size, o), d = WORDS[o.along][i], cells = [], gaps = [];
    let cursor = -v.size[i] / 2;
    for (let j = 0; j < count; j++) {
      const length = lengths ? lengths[j] : equal, step = lengths ? cursor + length / 2 : (j - (count - 1) / 2) * (equal + gap);
      cells.push(thinned(v, i, d * step, length, { axis: i }));
      cursor = step + length / 2;
      if (gap && j < count - 1) gaps.push(thinned(v, i, d * (cursor + gap / 2), gap, { axis: i }));
      cursor += gap;
    }
    return { cells, gaps, gap };
  } });
  K.law("cell", { solve({ index, list = "cells" }, { from }, { of }) {
    const v = of(from)[list][index];
    if (!v) throw new Error("This " + (list === "cells" ? "space" : "gap") + " no longer exists after the change");
    return v;
  } });
  K.law("between", { fields: ["gap"], solve({ gap }, { a, b }, { unit }) {
    const A = K.faceOf(a), B = K.faceOf(b), { s, f } = K.faceFrame(A, unit), i = A.axis, back = B.piece ? (A.piece ? B.piece.seen(A.piece) : B.piece.seen(null)) : Fr.ID;
    const to = (v) => [0, 1, 2].map((k) => V.dot(A.m[k], v)), n = to(Fr.dir(back, K.faceNormal(B))), sign = A.sign;
    if (Math.abs(n[i] * sign + 1) > 1e-7) throw new Error("scene.between requires parallel faces pointing in opposite directions");
    const [u, v] = K.faceAxes(A), corners = [[B.lo[0], B.lo[1]], [B.hi[0], B.lo[1]], [B.hi[0], B.hi[1]], [B.lo[0], B.hi[1]]].map(([x, y]) => V.mul(to(V.sub(Fr.point(back, K.facePoint(B, x, y)), A.t)), s));
    const edge = V.sub(corners[1], corners[0]);
    if (Math.min(Math.abs(edge[u]), Math.abs(edge[v])) > 1e-6 * Math.max(1e-3, V.len(edge))) throw new Error("scene.between does not support skewed edges. Align the local axes of the boards");
    const room = corners[0][i] * sign, size = [0, 0, 0], center = [0, 0, 0];
    if (!(room > 1e-9)) throw new Error("scene.between has no positive clearance: faces point away, touch or intersect");
    size[i] = room;
    center[i] = sign * room / 2;
    [u, v].forEach((k, j) => {
      const l = corners.map((c) => c[k]), lo = Math.max(A.lo[j] * s, Math.min(...l)), hi = Math.min(A.hi[j] * s, Math.max(...l));
      if (!(hi - lo > 1e-9)) throw new Error("scene.between: boards do not overlap along the " + names[k] + " axis");
      size[k] = hi - lo;
      center[k] = (lo + hi) / 2;
    });
    const [inner, offset] = inset(size, gap, "scene.between");
    return part({ f }, V.add(center, offset), inner, { axis: i, way: sign });
  } });
  const bases = new WeakMap();
  const baseOf = (r) => {
    const m = bases.get(r);
    if (!m) throw new Error("Expected a Room");
    return m;
  };
  const unitOf = (space) => K.scaleOf(space ?? null);
  K.roomIn = (r, space) => {
    const cell = K.cellOf(r), v = cell.at(unitOf(space)), o = cell.owner;
    return { ...v, f: o ? { ...Fr.then(o.seen(space ?? null), v.f), s: 1 } : v.f };
  };
  K.regionData = (r) => {
    const meta = baseOf(r), cell = K.cellOf(r);
    return K.glance(() => { const v = K.roomIn(r, null); return { f: v.f, size: v.size, cell, meta: { ...meta, axis: v.axis, normal: v.normal, round: v.round, owner: cell.owner } }; });
  };
  const read = (r, k) => K.regionData(r)[k];

  class Room {
    get name() { return baseOf(this).name; }
    get size() { return [...read(this, "size")]; }
    get center() { return [...read(this, "f").t]; }
    get width() { return read(this, "size")[0]; }
    get height() { return read(this, "size")[1]; }
    get depth() { return read(this, "size")[2]; }
    named(name) {
      if (typeof name !== "string" || !name.trim()) throw new Error("Room name must be nonempty");
      return K.room(K.cellOf(this), { ...baseOf(this), name });
    }
    at(side, offsets = {}) { return K.roomPoint(this, side, offsets); }
    get border() { return K.roomBorder(this); }
    get mouth() {
      const { normal } = K.regionData(this).meta;
      if (!normal) throw new Error("Only an opening or a face region has a mouth");
      return this.at(K.sideWord(normal));
    }
    grid(o) { return K.gridRooms(this, o); }
    fill(target, o) { return this.fit(target, o); }
    inset(gap) { return step(this, "inset", { gap }); }
    set(change) {
      K.reviseCell(K.cellOf(this), change);
      return this;
    }
    slice(along, at, thick) {
      if (!sides.includes(along)) throw new Error("slice along must name a direction: " + sides.join(", "));
      return step(this, "slice", { along, at: K.signed(at, "slice at"), thick: K.dim(thick, "slice thickness") });
    }
    rib(name, o) {
      const { along = "right", at = 0, thick, ...style } = o;
      return this.slice(along, at, thick).fit(API.board(name, { ...style, thick }));
    }
    face(side, thickness) {
      if (!faces.includes(side)) throw new Error("face side must name a face: " + faces.join(", "));
      return step(this, "side", { side, thickness });
    }
    avoid(o) {
      check(o, ["along", "obstacles", "gap"], "avoid");
      const { along, obstacles } = o, gap = meters(o.gap);
      if (!sides.includes(along)) throw new Error("avoid along must name a direction: " + sides.join(", "));
      const pieces = [...new Set(Array.isArray(obstacles) ? obstacles : [obstacles])];
      for (const p of pieces) if (!(p instanceof Piece)) throw new Error("avoid obstacles must be a part or an array of parts");
      const cell = after(this, "avoid", { along, gap }, { obstacles: pieces }), { cells } = cell.value, { size } = this;
      return cells.length === 1 && cells[0].size.every((x, i) => Math.abs(x - size[i]) < 1e-12) ? [this] : cells.map((_, index) => pick(this, cell, { index }));
    }
    split(o) {
      check(o, ["along", "count", "tracks", "gap", "item", "divider", "names"], "split");
      const { along, divider, names: labels, ...rest } = o;
      if (divider !== undefined && "gap" in o) throw new Error("split divider supplies the gap. Omit gap");
      if (!sides.includes(along)) throw new Error("split along must name a direction: " + sides.join(", "));
      if (("count" in o) === ("tracks" in o)) throw new Error("split requires exactly one of count and tracks");
      if ("tracks" in o && (!Array.isArray(o.tracks) || !o.tracks.length)) throw new Error("split tracks must be a nonempty array");
      if (o.tracks && "item" in o) throw new Error("split cannot combine item and tracks");
      const spec = divider === undefined ? undefined : K.panelSpec(divider, "divider");
      const cell = after(this, "split", { along, ...rest, gap: spec ? spec.thick : rest.gap ?? 0 }), { cells: made, gaps: strips } = cell.value, count = made.length;
      if (labels !== undefined && (!Array.isArray(labels) || labels.length !== count || labels.some((s) => typeof s !== "string" || !s.trim()) || new Set(labels).size !== count)) throw new Error("split names must be distinct and match the cell count");
      const gaps = strips.map((_, index) => pick(this, cell, { index, list: "gaps" }));
      const cells = K.pattern(made.map((_, index) => pick(this, cell, { index }, labels?.[index])), { kind: "split", closed: false });
      const dividers = spec ? gaps.map((strip, index) => K.divider(strip, spec, index, count, along)) : [];
      return Object.defineProperties(cells, {
        gaps: { value: gaps }, dividers: { value: K.pattern(dividers, { kind: "split", closed: false }) },
        get: { value: (name) => {
          const match = cells.find((c) => c.name === name);
          if (!match) throw new Error("Unknown cell: " + name);
          return match;
        } },
      });
    }
    fit(target, o = {}) {
      check(o, ["gap"], "fit");
      return K.fitRoom(this, target, o.gap ?? 0);
    }
  }
  for (const side of faces) Object.defineProperty(Room.prototype, side, { get() { return this.at(side); } });
  const after = (r, kind, data, refs) => new K.Cell(kind, data, { from: K.cellOf(r), ...refs }, { owner: K.cellOf(r).owner });
  const pick = (r, cell, data, name) => K.room(new K.Cell("cell", data, { from: cell }, { owner: cell.owner }), { ...baseOf(r), name });
  const step = (r, kind, data, refs) => K.room(after(r, kind, data, refs), baseOf(r));
  K.room = (cell, meta = {}) => {
    const r = Object.freeze(K.bindCell(new Room(), cell));
    bases.set(r, meta);
    cell.value;
    return r;
  };
  K.Room = Room;
  K.roomAfter = after;
  K.insetSize = inset;
  K.sizeWords = dims;
  K.between = (a, b, o = {}) => {
    check(o, ["gap"], "scene.between");
    for (const x of [a, b]) if (!(x instanceof Spot)) throw new Error("scene.between requires two opposite faces, e.g. left.right and right.left");
    return K.room(new K.Cell("between", { gap: o.gap ?? 0 }, { a, b }, { owner: K.faceOf(a).piece }));
  };
})();

"use strict";
(() => {
  const { V, Fr, Piece, Spot } = K;
  const labels = K.labels = new Map(), below = new Map();
  K.names = () => {
    const out = [];
    labels.clear();
    below.clear();
    const walk = (list, head) => {
      for (const [p, n] of K.named(list)) {
        const label = head + n;
        labels.set(p, label);
        const say = ([id, span, c, nth], rel) => out.push([id + "|" + span + "|" + c + "#" + nth, rel ? label + "." + rel : label]);
        if (p.tags) p.tags.forEach(([ref, rel]) => say(ref, rel));
        else if (p.kind === "group") walk(p.kids, label + ".");
        else (p.refs ?? []).forEach((ref) => say(ref));
      }
    };
    walk(K.roots(), "");
    return out;
  };
  K.label = (p) => {
    for (let q = p; q; q = q.parent) {
      const head = labels.get(q) ?? labels.get(K.inner(q)[0]);
      if (!head) continue;
      if (q === p || !q.tags) return head;
      if (!below.has(q)) below.set(q, K.rels(q));
      const rel = below.get(q).get(p);
      return rel ? head + "." + rel : head;
    }
  };

  const FIELDS = ["ids", "gone", "whole", "shared", "refs", "tags", "gear", "fixed"];
  const trial = K.trial = (fn) => {
    if (K.over) return fn();
    const was = new Map(K.all.map((p) => [p, FIELDS.map((k) => p[k])])), links = [...K.links], temps = [...K.temps], loaded = new Map(K.loaded), turns = K.turnCount, back = K.used(), quiet = K.quiet;
    const spares = K.spares();
    const testing = K.testing;
    K.testing = true;
    engine.call("__hold", "keep");
    K.quiet = true;
    try {
      K.flush();
      return fn();
    } finally {
      K.testing = testing;
      engine.call("__hold", "back");
      K.spares(spares);
      K.all.forEach((p) => FIELDS.forEach((k, j) => { p[k] = was.get(p)?.[j]; }));
      K.links.splice(0, K.links.length, ...links);
      K.temps.splice(0, K.temps.length, ...temps);
      K.loaded = loaded;
      K.turnCount = turns;
      K.quiet = quiet;
      back();
    }
  };
  const named = (x) => {
    if (x === undefined || x === null) return undefined;
    if (Array.isArray(x)) return x.flatMap(named);
    if (x && x.left && x.right && x.each) return [x.left, x.right].flatMap(named);
    if (x instanceof Spot) return named(x.piece);
    if (x instanceof Piece) {
      const l = K.sealed(x) ? [K.label(x)].filter(Boolean) : K.inner(x).map(K.label).filter(Boolean);
      if (!l.length) throw new Error(K.say(x) + " is not in the scene: used as a cutter, hidden or not added yet");
      return l;
    }
    if (typeof x === "string") return x;
    throw new Error("Expected a part or name, got " + String(x));
  };
  const where = (e) => {
    for (const l of String(e?.stack ?? "").split("\n")) {
      const m = /([^\s()]+\.m?[jt]s):(\d+):\d+/.exec(l);
      if (m && !m[1].startsWith("engine:")) return m[1].split(/[\\/]/).slice(-2).join("/") + ":" + m[2];
    }
  };
  K.sites = new Map();
  const site = (name) => {
    const full = name.replace(/ \(\d+ parts\)$|, .*$| and \d+ more$/, "");
    let best = null;
    for (const [p, l] of labels) if ((full === l || full.startsWith(l + ".")) && (!best || l.length > best[1].length)) best = [p, l];
    if (!best) return where(K.sites.get(full.replace(/#.*$/, "").split(".")[0]));
    let p = best[0];
    if (full !== best[1]) for (const [q, rel] of K.rels(p)) if (rel === full.slice(best[1].length + 1)) p = q;
    return where(p.site);
  };
  const lined = () => {
    const l = engine.call("__space", { op: "names" }), out = {};
    for (const n of l) {
      const s = site(n);
      if (s) out[n] = s;
    }
    engine.call("__lines", out);
  };
  K.lined = () => trial(lined);
  const ask = (op, a, more) => trial(() => {
    if (["issues", "intersections", "floating", "picture"].includes(op)) lined();
    return K.tellOff("__space", { op, a: named(a), ...more?.() });
  });
  const fits = (label, q) => {
    const have = label.split("."), want = q.split(".");
    return have.some((_, i) => i + want.length <= have.length && want.every((w, k) => (w.includes("#") ? have[i + k] === w : have[i + k].replace(/#.*$/, "") === w)));
  };
  const pick = (q) => {
    K.names();
    const all = [...labels].filter(([p, l]) => !p.husk && fits(l, q)), top = all.filter(([, l]) => all.every(([, m]) => !l.startsWith(m + ".")));
    if (all.length) return top.map(([p]) => p);
    for (const [root, label] of labels) if (q.startsWith(label + ".")) {
      let p = root;
      for (const name of q.slice(label.length + 1).split(".")) {
        p = p.kind === "group" && K.named(p.kids).find(([, n]) => n === name)?.[0];
        if (!p) break;
      }
      if (p) return [p];
    }
    for (const [p, l] of labels) if (K.sealed(p)) for (const [x, rel] of K.rels(p)) if (rel && fits(l + "." + rel, q)) return [x];
    if (!engine.call("stage.list", {}).objects.some((o) => o.id === q)) throw new Error("No part named " + q + " in the scene");
    const p = API.solid(q);
    p.hidden = true;
    return [p];
  };
  const joints = (who) => {
    const want = who === undefined ? null : [].concat(named(who)), got = (K.joints ?? []).filter((j) => !want || want.some((x) => j.who.startsWith(x + ".") || fits(j.who, x))).map(({ names, ...j }) => ({ ...j, ids: names }));
    if (!got.length) throw new Error((want ? want.join(", ") + ": " : "Scene: ") + "no parts with hinge or rail");
    return got;
  };
  const host = (path) => {
    for (const [p, l] of labels) if (l === path) return p;
    for (const [p, l] of labels) if (K.sealed(p) && path.startsWith(l + ".")) for (const [x, rel] of K.rels(p)) if (l + "." + rel === path) return x;
  };
  const seek = (x) => (typeof x === "string" ? pick(x) : Array.isArray(x) && x.some((y) => typeof y === "string") ? x.flatMap(seek) : x);
  const view = (cam, o) => (typeof cam === "string" ? cam : K.eye({ ...cam, ...(cam?.look === undefined ? {} : { look: seek(cam.look) }) }, o.aspect ?? 16 / 9));
  const left = [], kept = new Set();
  K.tidy = () => {
    if (!K.manual) return;
    const own = new Set([...kept, ...K.all.filter((p) => p.added).flatMap((p) => [K.sealed(p) ? undefined : p.spec?.id, ...(p.ids ?? [])])]), mine = K.all.filter((p) => !p.parent && !p.hidden && !p.added && !p.gone);
    const loose = [...K.sites.keys()].filter((id) => !own.has(id) && !mine.some((p) => p.kind === "mesh" && p.spec.id === id));
    const have = new Set(engine.call("stage.list", {}).objects.map((o) => o.id)), idle = [...(K.crowds ?? [])].filter((c) => !c.added), drop = [...loose, ...idle.flatMap((c) => c.ids), ...mine.filter((p) => p.kind === "mesh").map((p) => p.spec.id)].filter((id) => have.has(id));
    left.push(...mine.map((p) => [p.name, where(p.site)]), ...idle.map((c) => [c.name]), ...loose.filter((id) => have.has(id)).map((id) => [id, where(K.sites.get(id))]));
    if (drop.length) API.livwerk.call("mesh.delete", { ids: drop });
    const many = (l) => [...l.reduce((m, [n, w]) => m.set(n, [(m.get(n)?.[0] ?? 0) + 1, w]), new Map())].map(([n, [k, w]]) => n + (k > 1 ? "×" + k : "") + (w ? "(" + w + ")" : ""));
    engine.call("__placed", { put: K.roots().length + kept.size, names: many([...[...kept].map((n) => [n]), ...K.roots().map((p) => [p.name])]).slice(0, 8), left: many(left) });
  };
  const manual = () => {
    if (K.all.length || K.sites.size) throw new Error("scene.manual() affects the whole script. Call it immediately after imports before building anything");
    K.manual = true;
  };
  const add = (...l) => {
    const all = l.flatMap(function flat(x) { return x?.each ? [x.left, x.right].flatMap(flat) : Array.isArray(x) ? x.flatMap(flat) : [x]; });
    if (!K.manual) throw new Error("Parts are added automatically. To use add explicitly, start with scene.manual()");
    for (const p of all) {
      if (typeof p === "string") {
        if (!engine.call("stage.list", {}).objects.some((o) => o.id === p)) throw new Error("No object named " + p + " on the workbench");
        kept.add(p);
        continue;
      }
      if (K.crowds?.has(p)) {
        p.added = true;
        continue;
      }
      if (!(p instanceof Piece)) throw new Error("scene.add expects a part or object name, got " + String(p));
      if (p.parent) throw new Error(K.say(p) + " already belongs to " + K.say(p.parent) + ". Add that group or use .clone() for a separate copy");
      p.added = true;
    }
    K.epoch++;
    return l.length === 1 ? l[0] : all;
  };
  const data = (o, k) => Object.getOwnPropertyDescriptor(o, k)?.value;
  const short = (s) => typeof s === "string" ? (s.length > 96 ? s.slice(0, 95) + "…" : s) : undefined;
  const scalar = (v) => short(v) ?? (Number.isFinite(v) || typeof v === "boolean" ? v : null);
  const value = (v) => {
    if (Array.isArray(v)) return v.length > 8 ? "[" + v.length + "]" : Array.from({ length: v.length }, (_, i) => scalar(data(v, i)));
    if (v && typeof v === "object") return short(data(v, "color")) ?? short(data(v, "name")) ?? "[object]";
    return typeof v === "function" ? "[function]" : scalar(v);
  };
  const parameter = (d, now) => {
    const out = { type: d.type, value: value(now), default: value(d.value) };
    for (const k of ["min", "max", "step", "unit", "note", "role"]) if (d[k] != null && d[k] !== "") out[k] = scalar(d[k]);
    if (Array.isArray(d.of)) {
      out.of = Array.from({ length: Math.min(16, d.of.length) }, (_, i) => scalar(data(d.of, i)));
      if (d.of.length > 16) out.ofCount = d.of.length;
    }
    return out;
  };
  const boundSummary = (model) => {
    const keys = Object.keys(model.schema);
    const selected = keys.filter(model.locked).concat(keys.filter((k) => !model.locked(k))).slice(0, 16);
    const params = Object.fromEntries(selected.map((k) => {
      const d = parameter(model.schema[k], model.current(k));
      if (model.locked(k)) d.locked = true;
      return [k, d];
    }));
    return { part: short(model.id), derived: model.derived, paramCount: keys.length, params };
  };
  const shape = (p) => {
    const kids = data(p, "kids");
    if (!kids) return;
    const spots = Object.keys(data(p, "spots") ?? {});
    return { spots: spots.slice(0, 32).map(short), spotCount: spots.length, childCount: kids.length,
      children: kids.slice(0, 12).map((q) => {
        const unit = q.unit, provide = K.modelOf(unit)?.provide;
        const child = { name: short(q.name), kind: q.kind, part: short(unit?.id) };
        if (provide) child.provide = short(provide);
        return child;
      }) };
  };
  const shapes = new WeakMap();
  K.rememberShape = (p) => {
    if (shapes.has(p.seal)) return;
    const info = shape(p);
    if (info) shapes.set(p.seal, info);
  };
  const authorSite = (p) => {
    for (const line of String(p.site?.stack ?? "").split("\n")) {
      if (!/^\s*at /.test(line) || /engine:|\beval at |<anonymous>/.test(line)) continue;
      const m = /(?:\(|at (?:async )?)([^()]+\.(?:livwerk|forge)\.[cm]?[jt]s):(\d+):(\d+)\)?$/.exec(line);
      if (!m) continue;
      const file = m[1].split(/[\\/]/).filter(Boolean).slice(-2).join("/");
      if (!file.includes(":") && file.length <= 128) return file + ":" + m[2] + ":" + m[3];
    }
  };
  K.siteOf = authorSite;
  const transparent = (p) => p.kind === "group" && (p.husk || p.name === "pair");
  const ready = (list) => list && list.every((q) => !transparent(q) || ready(data(q, "kids")));
  const piecePath = (p) => {
    if (transparent(p)) return;
    const path = [];
    for (let q = p; q;) {
      let parent = q.parent;
      while (parent && transparent(parent)) parent = parent.parent;
      if (parent && parent.kind !== "group") return;
      const list = parent ? data(parent, "kids") : K.roots();
      if (!ready(list)) return;
      const name = K.named(list).find(([x]) => x === q)?.[1];
      if (!name) return;
      path.push(name);
      q = parent;
    }
    return path.reverse().join(".");
  };
  const slotOf = (p) => {
    for (let child = p; child; child = child.parent) {
      const mark = K.groupSlot(child);
      if (!mark) continue;
      if (!child.parent || data(child.parent, "kids") !== mark.kids || !mark.kids.includes(child)) return;
      for (let q = child.parent; q; q = q.parent) {
        if (!q.unit) {
          if (q.kind !== "group") return;
          continue;
        }
        const model = K.modelOf(q.unit);
        if (!model?.bindings.some(([name]) => name === mark.name)) return;
        const slot = { part: q.unit.id, name: mark.name }, path = piecePath(q);
        if (path) slot.path = path;
        return slot;
      }
      return;
    }
  };
  const sourceOf = (p) => {
    const source = {}, site = authorSite(p), path = piecePath(p);
    if (site) source.site = site;
    if (path) source.path = path;
    for (let q = p; q; q = q.parent) {
      const model = K.modelOf(q.unit);
      if (!model || !Object.keys(model.schema).length) continue;
      const owner = source.owner = { part: q.unit.id };
      if (model.origin) owner.origin = { ...model.origin };
      const at = q === p ? path : piecePath(q);
      if (at) owner.path = at;
      break;
    }
    const slot = slotOf(p);
    if (slot) source.slot = slot;
    return source;
  };
  const describe = (p, filter = {}) => {
    const factory = K.factoryModel(p);
    if (!factory && !(p instanceof Piece)) throw new Error("scene.describe expects a part, imported factory or .derive factory");
    if (!filter || !K.record(filter) || Object.keys(filter).some((k) => k !== "param" && k !== "slot" && (factory || (k !== "source" && k !== "joints"))))
      throw new Error('scene.describe accepts param and slot; parts also accept source: true and joints: true');
    const source = data(filter, "source");
    if (source !== undefined && typeof source !== "boolean") throw new Error("scene.describe source must be boolean");
    const joints = !factory && data(filter, "joints");
    if (joints !== undefined && typeof joints !== "boolean") throw new Error("scene.describe joints must be boolean");
    const model = factory ?? K.modelOf(p.unit);
    const out = factory ? { name: short(factory.id), kind: "factory", derived: factory.derived } : { name: short(p.name), kind: p.kind };
    const keys = Object.keys(model?.schema ?? {}), slots = new Map(model?.bindings);
    const select = (list, key, label, limit) => {
      const name = data(filter, key);
      if (name === undefined) return list.slice(0, limit);
      if (typeof name !== "string") throw new Error("scene.describe " + key + " requires a name string");
      if (!list.includes(name)) throw new Error("Unknown " + label + "“" + short(name) + "”" + (list.length ? ", e.g. " + list.slice(0, 6).map(short).join(", ") : ""));
      return [name];
    };
    const params = select(keys, "param", "parameter ", 48), selected = select([...slots.keys()], "slot", "slot ", 32);
    if (model) {
      const { schema, part, presets, preset } = model, names = Object.keys(presets);
      const current = factory ? factory.current : (k) => data(p.unit.params, k);
      Object.assign(out, { part: short(factory ? factory.id : p.unit.id), title: short(data(part, "name")), note: short(data(part, "note")),
        preset: short(preset), presets: names.slice(0, 32).map(short), presetCount: names.length,
        paramCount: keys.length, params: Object.fromEntries(params.map((k) => [k, parameter(schema[k], current(k))])), slotCount: slots.size });
      if (factory?.derived && typeof factory.locked === "function") {
        for (const k of params) {
          const locked = factory.locked(k);
          if (typeof locked === "boolean") out.params[k].locked = locked;
        }
      }
      if (model.provide) out.provide = short(model.provide);
      if (slots.size) out.slots = Object.fromEntries(selected.map((k) => {
        const d = slots.get(k);
        const child = factory && data(filter, "slot") !== undefined && factory.boundModel(k);
        return [k, { type: short(d.type), note: short(d.note), ...(d.match && { match: { ...d.match } }),
          ...(d.fallback && { fallback: d.fallback }), ...(d.inheritedFrom && { inheritedFrom: d.inheritedFrom }),
          ...(d.replacement !== undefined && { replacement: short(d.replacement), derived: d.derived }),
          ...(child && { bound: boundSummary(child) }) }];
      }));
    }
    if (factory) return out;
    if (source) {
      out.source = sourceOf(p);
      const rules = K.explain(p, piecePath);
      if (rules.length) out.relations = rules;
    }
    if (joints) Object.assign(out, K.describeJoints(p, piecePath, (q) => data(q, "kids")));
    const info = shape(p) ?? shapes.get(p.seal);
    if (!info) return { ...out, deferred: true };
    return { ...out, ...info, spots: [...info.spots], children: info.children.map((c) => ({ ...c })) };
  };
  const relate = (how, who, o = {}) => ask("relate", who, () => ({ how, ...o }));
  const eyeOf = (to) => {
    if (Array.isArray(to) && to.length === 3 && to.every(Number.isFinite)) return to;
    if (to instanceof Piece || to instanceof Spot || typeof to === "string") return (typeof to === "string" ? pick(to)[0] : to instanceof Spot ? to.piece : to).bounds().center;
    return view(to, {}).slice(0, 3);
  };
  const free = (on, { size = [0.1, 0.1, 0.1], gap = 0, count = 4, on: top } = {}) => {
    if (!Array.isArray(size) || size.length !== 3 || !size.every((x) => x > 0)) throw new Error("freeSpace size must specify [width, height, depth] in meters");
    return ask("free", on, () => ({ size, gap, n: count, top: named(top) }));
  };
  Piece.prototype.freeSpace = function (o) {
    return free(this, o);
  };
  API.scene = Object.freeze({
    edit: (edits) => K.editScene(edits),
    describe,
    design: (who) => K.design(who == null ? K.roots() : K.flat(seek(who))),
    dependents: (who, o) => K.dependents(K.flat(seek(who)), o),
    checkDesign: (who, o) => K.verify(who == null ? K.roots() : K.flat(seek(who)), o),
    revise: (edits) => K.revise(edits),
    snapshot: () => K.snapshot(),
    restore: (data) => K.restore(data),
    sync: (data) => K.syncDesign(data),
    graph: (o) => K.graph(o),
    require: (p, spec) => K.requireDesign(p, spec),
    manual,
    add,
    get: (name) => pick(name)[0],
    select: (q) => K.select(q),
    bounds: K.ways.bounds, raycast: K.ways.raycast, closestPoint: K.ways.closestPoint, normalAt: K.ways.normalAt, contains: K.ways.contains, sampleSurface: K.ways.sampleSurface,
    list: (who) => ask("list", who),
    inspect: (who) => ask("inspect", who),
    neighbors: (who, o = {}) => ask("neighbors", who, () => o),
    intersections: (who, o = {}) => ask("intersections", who, () => o),
    floating: (who, o = {}) => ask("floating", who, () => o),
    contour: K.contour,
    between: (a, b, o) => (a instanceof Piece || typeof a === "string" ? relate("between", a, { with: named(b) }) : K.between(a, b, o)),
    nearest: (who, o = {}) => (Array.isArray(who) && who.length === 3 && who.every(Number.isFinite) ? ask("relate", undefined, () => ({ how: "nearest", point: who, ...o })) : relate("nearest", who, o)),
    above: (who, o = {}) => relate("above", who, o),
    below: (who, o = {}) => relate("below", who, o),
    inside: (who) => relate("inside", who),
    touching: (who, o = {}) => relate("touching", who, o),
    facing: (to, { of, within = 60 } = {}) => trial(() => {
      const eye = eyeOf(to), roots = of === undefined ? K.roots() : K.flat(seek(of)), l = of === undefined && roots.length === 1 && roots[0].kind === "group" ? roots[0].kids : roots.length === 1 && of !== undefined && roots[0].kind === "group" ? roots[0].kids : roots;
      return l.filter((p) => K.label(p)).map((p) => {
        const f = p.world(), way = V.sub(eye, Fr.point(f, p.mid)), look = V.norm(Fr.dir(f, [0, 0, 1])), off = API.acosd(API.clamp(V.dot(look, V.norm([way[0], 0, way[2]], look)), -1, 1));
        return { who: K.label(p), off: +off.toFixed(1) };
      }).filter((x) => x.off <= within).sort((a, b) => a.off - b.off);
    }),
    freeSpace: (on, o = {}) => free(on, o),
    emptySpace: (on, o = {}) => free(on, o),
    report: () => ask("report"),
    seam: (a, b) => K.seam(a, b),
    issues: (who, o = {}) => ask("issues", who, () => o),
    section: (o = {}) => ask("section", o.of, () => ({ ...o, of: undefined })),
    visible: (cam, who, o = {}) => ask("visible", who, () => ({ cam: view(cam, o), ...o })),
    picture: (path, o = {}) => ask("picture", o.of, () => ({ path, ...o, of: undefined, from: o.from === undefined ? undefined : K.angles(o.from) })),
    sweep: (who, plan) => trial(() => {
      try {
        return K.sweep(joints(who), plan, { host, named });
      } finally {
        K.clear();
      }
    }),
  });
})();

"use strict";
(() => {
  const { V, Fr, X, Y, Z, Piece, Spot } = K;
  const neg = (v) => V.mul(v, -1);
  const waiting = [], molds = new Set();
  const SAME = ["count", "gap", "scale", "turn", "lean", "sink", "follow", "slope", "height", "clear", "clump", "loose", "skip", "eye", "seed", "at"];
  const KEYS = [...SAME, "on", "area", "along", "side", "grid", "avoid", "map", "vary"];
  const GRID = ["on", "cols", "rows", "stagger", "margin", "size"];
  const known = (o, l, who) => {
    const odd = Object.keys(o).find((k) => !l.includes(k));
    if (odd) throw new Error(who + " does not recognize " + odd + ". Options: " + l.join(", "));
  };
  class Crowd {
    constructor(name) {
      this.name = name;
      this.ids = [];
    }
    toString() {
      return this.name;
    }
  }
  const every = (p) => (K.sealed(p) ? [p] : [p, ...p.kids.flatMap(every)]);
  const spot = (q, who) => {
    if (Array.isArray(q) && q.length === 3 && q.every(Number.isFinite)) return { at: q };
    if (!q || typeof q !== "object" || q instanceof Piece) throw new Error(who + " positions must be [x, y, z], { at, spin, scale, lean } or { point, normal }");
    const at = q.at ?? q.point, up = V.norm(q.normal ?? Y), odd = Object.keys(q).find((k) => !["at", "point", "normal", "spin", "scale", "lean", "kind", "who", "distance"].includes(k));
    if (!at || odd) throw new Error(who + " position list: " + (odd ? "unknown key " + odd : "an entry is missing at") + ". Use [x, y, z], { at, spin, scale, lean } or { point, normal } for each entry");
    let m = Fr.basis(up, Z);
    if (q.spin) m = Fr.basis(up, V.turn(m[2], up, q.spin));
    for (const [, d, deg] of K.wordsOf(q.lean, who + " lean")) {
      const k = V.norm(V.cross(up, Fr.app(m, d)));
      m = m.map((c) => V.turn(c, k, deg));
    }
    return { at, rot: Fr.euler(m), scale: q.scale, kind: q.kind };
  };

  const sorts = (who, kinds, o) => {
    const l = typeof kinds === "function" ? Array.from({ length: o.vary ?? 4 }, (_, k) => kinds(k)) : [].concat(kinds instanceof Piece || typeof kinds === "string" ? [kinds] : kinds);
    if (!l.length) throw new Error(who + " requires at least one variant: crowd(\"forest\", [pine, birch], { … })");
    const names = new Map();
    return l.map((x) => {
      const [one, part] = Array.isArray(x) && x.length === 2 && typeof x[1] === "number" ? x : [x, 1];
      if (!(one instanceof Piece) && typeof one !== "string") throw new Error(who + " variants must be parts, object names or [part, weight]" + (one === undefined ? ": function did not return a part. Use return inside braces" : ""));
      if (one instanceof Piece) {
        if (one.parent) throw new Error(who + ": " + K.say(one) + " already belongs to " + K.say(one.parent) + " (group)");
        if (one.how && !one.husk) throw new Error(who + ": " + K.say(one) + " is a template. Do not place it separately. Build it facing forward with the origin at ground level");
        one.hidden = true;
      }
      const name = String(one), n = (names.get(name) ?? 0) + 1;
      names.set(name, n);
      return { one, part, name: n > 1 ? name + n : name };
    });
  };

  const built = (x) => {
    if (typeof x === "string") return [x];
    if (x instanceof Crowd) return x.ids;
    if (x instanceof Spot) return built(x.piece);
    if (x?.ids) return x.ids;
    K.ready([x]);
    if (x.unit) {
      const was = x.hidden;
      x.hidden = false;
      K.wholes([x]);
      x.hidden = was;
      if (x.ids) return x.ids;
    }
    return [].concat(x.build());
  };
  const mold = (p) => {
    if (typeof p === "string") {
      molds.add(p);
      return [p];
    }
    if (molds.has(p)) return p.ids;
    molds.add(p);
    const ids = built(p);
    K.facet?.(ids);
    if (K.shading !== false && !p.scan && !p.whole) K.shade({ ids, among: ids, slack: K.slackOf(p) });
    return ids;
  };
  const line = (x, who) => {
    if (x instanceof Piece) {
      const l = x.path?.() ?? x.redo?.[1].path, f = x.world();
      if (!l) throw new Error(who + " along requires a directional part (tube, limb, ribbon) or a list of points");
      return l.map((q) => Fr.point(f, q));
    }
    const pts = x.map((q) => (Array.isArray(q) ? (q.length === 2 ? [q[0], 0, q[1]] : q) : K.spot(q, "mid0").find(null).p));
    return pts.length > 2 ? K.curve(pts) : pts;
  };
  const banned = (l, who) => {
    const v = { ids: [], spots: [], ways: [] };
    for (const x of [].concat(typeof l?.[0] === "number" ? [l] : l ?? [])) {
      if (Array.isArray(x) && x.length === 3 && x.every((n) => typeof n === "number")) v.spots.push(x);
      else if (x?.path) v.ways.push({ path: line(x.path, who), width: x.width });
      else v.ids.push(...built(x));
    }
    return v;
  };
  const face = (x, g, who) => {
    const b = x instanceof Piece ? x.extent : null, s = K.spot(x, b && b[1] < Math.min(b[0], b[2]) ? "top" : "front"), a = s.find(null), p = s.piece, n = a.n, flat = n[1] > 0.7;
    if (!p) {
      if (!g.size) throw new Error(who + " grid requires size: [width, height] when not attached to a part");
      return { at: a.p, right: X, up: Z.map((v) => -v), normal: Y, size: g.size };
    }
    const f = p.world(), up = V.norm(V.flat(flat ? neg(a.m[2]) : Y, n)), right = V.norm(V.cross(up, n));
    const wide = (d) => { const q = Fr.dirBack(f, d); return [p.sup(q) * f.s, p.sup(V.mul(q, -1)) * f.s]; };
    const [r0, r1] = wide(right), [u0, u1] = wide(up), [m0, m1] = [].concat(g.margin ?? 0, g.margin ?? 0).slice(0, 2);
    const at = V.add(V.add(f.t, V.mul(right, (r0 - r1) / 2)), V.add(V.mul(up, (u0 - u1) / 2), V.mul(n, wide(n)[0])));
    const size = g.size ?? [r0 + r1 - 2 * m0, u0 + u1 - 2 * m1];
    if (Math.min(...size) <= 0) throw new Error(who + " grid: " + K.say(p) + " face spans only " + (r0 + r1).toFixed(2) + " × " + (u0 + u1).toFixed(2) + " m. No space remains after margin");
    return { at, right, up, normal: n, size };
  };
  const shade = (fn, box) => {
    const n = 160, v = [];
    for (let j = 0; j < n; j++) for (let i = 0; i < n; i++) v.push(API.clamp(Number(fn(API.lerp(box[0], box[2], i / (n - 1)), API.lerp(box[1], box[3], j / (n - 1)))) || 0, 0, 1));
    return { w: n, v };
  };

  const run = (c) => {
    const { name, list, o, who } = c, a = Object.fromEntries(SAME.filter((k) => o[k] !== undefined).map((k) => [k, o[k]]));
    const kinds = list.map((k) => ({ ids: mold(k.one), part: k.part, name: k.name }));
    if (Array.isArray(o.eye) === false && o.eye !== undefined) a.eye = K.spot(o.eye, "mid0").find(null).p;
    if (o.avoid) a.avoid = banned(o.avoid, who);
    const on = o.on === undefined || o.on === API.ground ? [] : [].concat(o.on), jobs = [];
    if (o.list) jobs.push({ ...a, list: o.list.map((q) => spot(q, who)) });
    else if (o.grid) {
      const g = o.grid;
      known(g, GRID, who + " grid");
      for (const [i, x] of [].concat(g.on ?? [[0, 0, 0]]).entries()) jobs.push({ ...a, seed: (a.seed ?? 1) + i * 101, grid: { ...face(Array.isArray(x) || x instanceof Piece || x instanceof Spot ? x : g.on, g, who), cols: g.cols, rows: g.rows, stagger: g.stagger } });
    } else if (o.along) {
      const many = Array.isArray(o.along) && Array.isArray(o.along[0]) && Array.isArray(o.along[0][0]);
      for (const [i, x] of (many ? o.along : [o.along]).entries()) jobs.push({ ...a, on: on.flatMap(built), seed: (a.seed ?? 1) + i * 101, along: { path: line(x, who), side: o.side === undefined ? undefined : [].concat(o.side) } });
    } else {
      const side = on.find((x) => x instanceof Spot && !x.sky), ids = on.flatMap(built);
      if (typeof o.map === "function") {
        const flat = Array.isArray(o.area) && typeof o.area[0] === "number" ? [-o.area[0] / 2 + (o.at?.[0] ?? 0), -o.area[1] / 2 + (o.at?.[2] ?? 0), o.area[0] / 2 + (o.at?.[0] ?? 0), o.area[1] / 2 + (o.at?.[2] ?? 0)] : null;
        const l = ids.length ? engine.call("stage.list", {}).objects.filter((q) => ids.includes(q.id)) : [], m = (f, k) => f(...l.map((q) => q[f === Math.min ? "min" : "max"][k]));
        a.map = shade(o.map, l.length ? [m(Math.min, 0), m(Math.min, 2), m(Math.max, 0), m(Math.max, 2)] : flat ?? [-1, -1, 1, 1]);
      } else if (o.map) a.map = o.map;
      jobs.push({ ...a, on: ids, area: o.area, face: side ? side.find(null).n : undefined });
    }
    const sum = {};
    for (const [i, j] of jobs.entries()) {
      const r = API.forge.call("scatter.crowd", JSON.parse(JSON.stringify({ id: jobs.length > 1 ? name + "." + (i + 1) : name, kinds, ...j })));
      c.crowd.ids.push(...r.objects);
      for (const [k, n] of Object.entries(r.kinds)) sum[k] = (sum[k] ?? 0) + n;
      if (r.short) engine.call("__warn", who + ": " + r.short);
    }
    const n = Object.values(sum).reduce((x, y) => x + y, 0);
    c.crowd.count = n;
    engine.call("__echo", name + ":" + n + " instances" + (Object.keys(sum).length > 1 ? "(" + Object.entries(sum).map(([k, v]) => k + " " + v).join(", ") + ")" : ""));
  };

  API.crowd = (name, kinds, o = {}) => {
    if (typeof name !== "string") return API.crowd("crowd", name, kinds);
    const who = "crowd “" + name + "”";
    if (Array.isArray(o)) o = { list: o };
    else known(o, KEYS, who);
    if ([o.list, o.grid, o.along, o.on ?? o.area].filter((x) => x !== undefined).length === 0) throw new Error(who + " requires positions [[x, y, z], …], on: ground (surface), area: [width, depth], along: path or grid: { on: wall.front }");
    const c = { name: K.unique(name), who, o, list: sorts(who, kinds, o), crowd: new Crowd(name), site: new Error() };
    waiting.push(c);
    K.crowds.add(c.crowd);
    return c.crowd;
  };
  K.crowds = new Set();
  K.landed = (x) => {
    const i = waiting.findIndex((c) => c.crowd === x), quiet = K.quiet;
    if (i >= 0) {
      K.quiet = true;
      try {
        run(waiting.splice(i, 1)[0]);
      } finally {
        K.quiet = quiet;
      }
    }
    return x.ids;
  };
  const flush = K.flush;
  K.flush = () => {
    flush();
    if (!waiting.length && !molds.size) return;
    for (const c of waiting.splice(0)) {
      try {
        run(c);
      } catch (e) {
        if (!e.sited) Object.assign(e, { sited: true, stack: e + c.site.stack.slice(c.site.stack.indexOf("\n")) });
        throw e;
      }
    }
    const gone = [];
    for (const p of molds) {
      if (typeof p === "string") gone.push(p);
      else {
        gone.push(...p.ids);
        every(p).forEach((q) => { q.ids = null; q.fixed = null; });
      }
    }
    molds.clear();
    engine.call("mesh.delete", { ids: [...new Set(gone)] });
    K.sweepUp();
  };
  const BED = ["area", "on", "front", "water", "sea", "avoid", "clear", "seed", "full", "north", "lat", "moist", "spray", "y", "cell", "path"];
  const LIKES = ["plant", "width", "height", "sun", "wet", "back", "salt", "slope", "herd", "share", "apart"];
  API.garden = (name, plants, o = {}) => {
    const who = "garden “" + name + "”", rings = (x) => (x === undefined ? [] : typeof x[0][0] === "number" ? [x] : x), grown = Object.entries(plants).filter(([, p]) => p.plant), quiet = K.quiet;
    known(o, BED, who);
    for (const [k, p] of Object.entries(plants)) known(p, LIKES, who + " " + k);
    for (const [, p] of grown) if (p.plant instanceof Piece) p.plant.hidden = true;
    let r;
    K.quiet = true;
    try {
      K.flush();
      const { area, on, front, water, sea, avoid, ...more } = o, near = (x) => (x === undefined ? undefined : banned(x, who));
      r = engine.call("scatter.garden", JSON.parse(JSON.stringify({ ...more, areas: rings(area), on: [].concat(on ?? []).flatMap(built), front: rings(front), water: near(water), sea: near(sea), avoid: near(avoid), plants: Object.entries(plants).map(([k, { plant, ...p }]) => ({ name: k, ...p })) })));
    } finally {
      K.quiet = quiet;
    }
    const at = new Map(grown.map(([k], i) => [k, i]));
    if (grown.length) API.crowd(name, grown.map(([, p]) => p.plant), r.list.filter((q) => at.has(q.kind)).map((q) => ({ ...q, kind: at.get(q.kind) })));
    engine.call("__echo", name + ":" + Object.entries(r.kinds).map(([k, n]) => k + " " + n).join(", ") + ", area " + r.area + " m², sunlight " + r.sun + ", moisture " + r.wet + ", salinity " + r.salt);
    return r.list;
  };
})();

"use strict";
(() => {
  const asked = engine.call("__asked", 0);
  const LEVELS = { fine: 0.5, normal: 1, low: 6, poly: 40 };
  const rough = (x) => {
    const n = typeof x === "number" ? x : LEVELS[x];
    if (!(n > 0)) throw new Error("detail must be " + Object.keys(LEVELS).join(", ") + " or a positive number (1 = normal, larger = coarser): " + x);
    [K.detail, K.facets] = [n, x === "poly"];
  };
  let own = false;
  API.detail = (x) => {
    own = true;
    if (asked.detail === undefined) rough(x);
  };
  API.budget = (x) => {
    if (asked.budget) return;
    const n = engine.call("__budget", x);
    [K.near, K.side] = [x?.near, x?.side];
    if (!own && asked.detail === undefined) K.detail = n;
  };
  const usual = engine.call("__project", null)?.budget;
  if (usual && !asked.budget) K.detail = engine.call("__budget", usual);
  if (asked.budget) K.detail = engine.call("__budget", asked.budget);
  if (asked.detail !== undefined) rough(asked.detail);
  K.facet = (ids) => K.facets && ids.forEach((id) => engine.call("mesh.even", { id, crease: 0.5 }));
  const finish = K.finish;
  K.finish = (roots, singles) => {
    K.facet([...new Set(K.all.flatMap((p) => p.ids ?? []))]);
    finish(roots, singles);
  };
})();

"use strict";
(() => {
  const { V, Fr, Piece } = K;
  const lin = (c) => (typeof c === "string" ? [1, 3, 5].map((i) => { const x = parseInt(c.slice(i, i + 2), 16) / 255; return x <= 0.04045 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4; }) : c);
  const pick = (who, o, own) => {
    if (!K.record(o)) throw new Error(who + " expects options { … }. Available: " + own.join(", "));
    const odd = Object.keys(o).find((k) => !own.includes(k));
    if (odd) throw new Error(who + " does not recognize " + odd + ". Options: " + own.join(", "));
    return o;
  };
  const ACROSS = 0.4096, LOGS = 8;
  const KINDS = {};
  const define = (kind, spec) => {
    KINDS[kind] = spec;
    API[kind] = (o = {}) => new Stock(kind, { ...spec.base, ...pick(kind, o, spec.own) });
  };
  define("wood", {
    own: ["ring", "contrast", "color", "wave", "pore", "seed", "log", "vary", "streak", "red"],
    base: { ring: 2.4, contrast: 0.35, color: "#6b4730", wave: 8, pore: 0.2, seed: 1, log: 380, vary: 0.45, streak: 1, red: 0 },
    data(s) {
      const c = lin(s.color), k = s.contrast, dark = c.map((x, i) => x * Math.exp(-1.75 * k * [0.86, 1.08, 1.2][i])), light = c.map((x, i) => Math.min(0.9, x * Math.exp(1.1 * k * [0.9, 1.05, 1.18][i])));
      const deep = dark.map((x, i) => x * Math.exp(-1.1 * k * [0.9, 1.05, 1.15][i])), d = s.pore;
      return {
        seed: s.seed, color: s.color, logs: LOGS, wide: [s.ring * 1.15, s.ring * 0.85], vary: s.vary, keep: 0.55,
        late: [0.3, 2.2, 0.34], year: 0.12, bands: [[3, 0.16 * s.streak], [13, 0.36 * s.streak], [38, 0.24 * s.streak]], line: [8, 0.75 * s.streak, 1.3], drift: 0.26,
        tones: [light, c, dark, deep], flush: [7, s.red], flushed: [c[0] * 1.25, c[1] * 0.9, c[2] * 0.8],
        sap: [s.log, 6], sapwood: light.map((x) => Math.min(0.75, x * 1.9)),
        big: [Math.min(8, 0.13 / d / d), d * 0.6, d * 1.25], small: [Math.min(30, 0.35 / d / d), d * 0.3, d * 0.6], fibre: [[0.35, 0.5], [0.9, 0.7], [2.6, 0.8], [8, 0.9]],
      };
    },
    wear: (s) => ({ "stock.on": 1, "stock.wave": [s.wave / 1000 * 3, s.wave / 1000 * 0.9, 1 / LOGS], "stock.fibre": 0.13 + 0.14 * s.contrast, "stock.pore": [0.8, s.pore * 0.00022, 0] }),
  });
  define("stone", {
    own: ["vein", "gap", "color", "dye", "contrast", "flow", "seed", "thread", "strands", "twigs", "hairs", "fan", "rust", "dark", "grit", "block", "net", "shard", "pale", "fill"],
    base: { vein: 14, gap: 420, color: "#dcd5cb", dye: "#6f5a40", contrast: 0.5, flow: 35, seed: 1 },
    data(s) {
      const c = lin(s.color), d = lin(s.dye), k = s.contrast, open = Math.min(3, 420 / s.gap);
      return {
        seed: s.seed, size: s.block ?? [7, 3.6, 1.2], color: c, dye: d, rust: s.rust ? lin(s.rust) : d.map((x, i) => Math.min(1, x * [1.7, 1.25, 0.8][i])), cloud: s.dark ? lin(s.dark) : c.map((x, i) => x * (1 - 0.32 * k * [0.9, 1.05, 1.15][i])),
        lie: [API.cosd(s.flow), API.sind(s.flow), 0.32], fan: s.fan ?? 26, gap: s.gap, vein: s.vein, thread: s.thread ?? s.vein * 0.11, strands: s.strands ?? 3, twigs: s.twigs ?? 16 * open, hairs: s.hairs ?? 60 * open, murk: k, grit: s.grit ?? 0.03, net: s.net ?? 0, shard: s.shard ?? 90, mist: s.pale ? lin(s.pale) : c.map((x, i) => x + (d[i] - x) * 0.45), fill: s.fill ?? 0,
      };
    },
  });
  define("porous", {
    own: ["band", "contrast", "color", "pore", "holes", "flow", "seed", "wave", "dark", "pale", "grit", "block"],
    base: { band: 9, contrast: 0.5, color: "#c3b29c", pore: 14, holes: 0.5, flow: 0, seed: 1 },
    data(s, { fill = 0 }) {
      const c = lin(s.color);
      return {
        seed: s.seed, size: s.block ?? [7, 3.6, 1.2], color: c, mud: s.dark ? lin(s.dark) : c.map((x, i) => x * [0.56, 0.48, 0.4][i]), pale: s.pale ? lin(s.pale) : c.map((x, i) => Math.min(0.92, x * [1.32, 1.36, 1.4][i])),
        lie: [-API.sind(s.flow), API.cosd(s.flow), 0.12], band: s.band, contrast: s.contrast, wave: s.wave ?? 14, pore: s.pore, holes: s.holes, fill, grit: s.grit ?? 0.05,
      };
    },
  });
  define("rock", {
    own: ["grain", "color", "dark", "pale", "black", "white", "spot", "spots", "flow", "band", "layer", "cloud", "rust", "stain", "seed", "block"],
    base: { grain: 2, color: "#7d776d", black: 0.15, white: 0.2, seed: 1 },
    data: (s, { split = 0, wear = 0 }) => ({
      grain: s.grain, seed: s.seed, size: s.block ?? [7, 3.6, 1.2], color: lin(s.color), dark: s.dark ? lin(s.dark) : lin(s.color).map((x) => x * 0.16), pale: s.pale ? lin(s.pale) : lin(s.color).map((x) => Math.min(0.85, 0.12 + x * 1.7)),
      black: s.black, white: s.white, spot: s.spot ?? 6, spots: s.spots ?? 0, flow: s.flow ?? 0, band: s.band ?? 20, layer: s.layer ?? 0, cloud: s.cloud ?? 0.4, rust: lin(s.rust ?? "#8a5a33"), stain: s.stain ?? 0, lie: [0.05, 1, 0.12], split, worn: wear,
    }),
  });
  define("cast", {
    own: ["color", "cloud", "pock", "pit", "pits", "leak", "grit", "cone", "seed"],
    base: { color: "#a8a49c", cloud: 0.5, pock: 0.5, pit: 8, pits: 0.2, leak: 0.5, seed: 1 },
    data: (s) => s,
  });
  define("bark", {
    own: ["color", "dark", "ridge", "length", "depth", "gap", "flake", "grey", "green", "moss", "seed"],
    base: { color: "#7a6a54", ridge: 46, length: 230, depth: 12, gap: 0.16, flake: 0.5, grey: 0.3, green: 0, seed: 1 },
    data: (s) => s,
  });
  define("plaster", {
    own: ["color", "blade", "arc", "depth", "wave", "drag", "cloud", "seed"],
    base: { color: "#b8ab99", blade: 240, arc: 620, depth: 0.35, wave: 1.4, drag: 0.5, cloud: 0.4, seed: 1 },
    data: (s) => s,
  });
  const sent = new Map(), sheets = new Map(), rained = new Map();

  class Stock {
    constructor(kind, spec) {
      Object.assign(this, { kind, spec, used: 0, key: K.short(JSON.stringify([kind, spec])) });
    }
    with(o) {
      return new Stock(this.kind, { ...this.spec, ...pick(this.kind + " with", o, KINDS[this.kind].own) });
    }
    body() {
      return KINDS[this.kind].body?.(this.spec);
    }
    cut(o = {}) {
      return new Cut(this, pick(this.kind + " cut", o, KINDS[this.kind].cut ?? CUT), {});
    }
  }
  const CUT = ["w", "h", "d", "turn", "leaf", "match", "from", "off", "grain", "log", "depth", "fold", "mm", "tile", "tie", "many", "wrap"];
  const slabCut = [...CUT, "fullBack"];
  for (const kind of ["stone", "porous", "rock"]) KINDS[kind].cut = slabCut;
  class Cut {
    constructor(stock, how, finish, nth = stock.used++) {
      Object.assign(this, { stock, how, finish, nth });
    }
    done(o) {
      return new Cut(this.stock, this.how, { ...this.finish, ...o }, this.nth);
    }
    get mat() {
      const { mat } = KINDS[this.stock.kind];
      if (mat) return this.slab ??= mat(this);
      if (this.stock.kind !== "wood") return this.slab ??= this.shine("板_" + this.stock.key + "_" + this.nth + (this.how.fullBack === true ? "_fullBack" : ""));
      const { stock: s } = this, { polish = 0.3, coat = 0, fill = 0 } = this.finish;
      if (!sent.has(s.key)) sent.set(s.key, API.forge.call("stock.wood", { id: "stock_" + s.key, ...KINDS[s.kind].data(s.spec) }));
      const id = "stock_" + s.key + "_" + K.short(JSON.stringify(this.finish));
      if (!sent.has(id)) sent.set(id, API.forge.call("stock.wear", { id, from: "stock_" + s.key, mean: sent.get(s.key).mean, set: { "surf.rough": +(0.72 - 0.6 * polish).toFixed(3), "surf.rough_map": 0, "surf.metal": 0, "surf.cavity": 0.001, "spec.strength": +(0.22 + 0.78 * polish).toFixed(3), ...(coat ? { "surf.coat": coat, "surf.coat_rough": 0.12 } : {}) }, more: (({ "stock.pore": p, ...r }) => ({ ...r, "stock.pore": [p[0], p[1] * (1 - fill), p[2]] }))(KINDS[s.kind].wear(s.spec)) }));
      return id;
    }
  }

  const WORK = { polish: [0.6], coat: [1, "wood stone porous rock cast plaster metal fabric hide"], fill: [1, "wood porous"], split: [8, "rock", 500], wear: [0.5, "rock"], rain: [1, "cast", 100], turned: [0.5, "metal"], brush: [0.5, "metal"], tarnish: [0.4, "metal"], sheen: [0.3, "fabric"], ripe: [0.8, "rind"], bloom: [0.5, "rind"], bake: [0.6, "crumb"] };
  for (const [name, [usual, kinds, top = 1]] of Object.entries(WORK)) Cut.prototype[name] = function (k = usual) {
    const { kind } = this.stock, can = () => Object.entries(WORK).filter(([, w]) => !w[1] || w[1].split(" ").includes(kind)).map(([n]) => n).join(", ");
    if (kinds && !kinds.split(" ").includes(kind)) throw new Error(kind + " does not support the " + name + " finish. Available: " + can());
    if (!(typeof k === "number" && k >= 0 && k <= top)) throw new Error(name + " expects a number from 0 to " + top + " inclusive");
    return this.done({ [name]: k });
  };

  Cut.prototype.shine = function (id) {
    const { split, wear, coat = 0, polish: k = split || wear ? -0.2 : this.stock.kind === "plaster" || this.stock.kind === "bark" ? 0 : 0.8 } = this.finish;
    this.gloss = +(0.05 + 0.6 * (1 - k) ** 1.3).toFixed(3);
    API.forge.call("mat.set", { name: id, color: "#ffffff", set: { "surf.rough": this.gloss, "surf.metal": 0, "surf.cavity": 0.001, "spec.strength": +(0.6 + 0.6 * k).toFixed(3), ...(coat ? { "surf.coat": coat, "surf.coat_rough": 0.08 } : {}) } });
    return id;
  };
  const fits = (who, size, want) => size.forEach((x, i) => { if (x > want[i] + 0.0005) throw new Error(who + " is too small. Required: " + size.map((q) => q.toFixed(3)).join(" × ") + " m, cut size: " + want.map((q) => q.toFixed(3)).join(" × ")); });
  const CORE = 0.045, BARK = 0.025;
  const leaves = (c, wide, long, who) => {
    const { turn = 0, leaf = 0.2, match = "mix", off = [0, 0], log, depth } = c.how, R = c.stock.spec.log / 1000, flat = turn > 45, mix = match === "mix", out = [];
    const n = parseInt(c.stock.key.slice(0, 5), 36) % 9973 + c.nth * 17.3, dice = (i, k) => API.rand(n + i * k), far = (i) => (depth !== undefined ? depth : CORE + 0.35 * R * (mix ? dice(i, 2.3) : dice(1, 2.3)));
    const room = flat ? 2 * Math.sqrt(Math.max(0, R * R - far(0) ** 2)) : R - CORE;
    if (leaf > room + 1e-6) throw new Error(who + ": veneer width " + leaf + " m exceeds the limit for this log (radius " + R + " m). Maximum cut width: " + room.toFixed(3) + " m. Reduce leaf or increase log (radius in mm), currently " + c.stock.spec.log);
    for (let i = 0, at = 0; at < wide - 1e-6; i++) {
      const k = mix ? leaf * (0.72 + 0.56 * dice(i, 13.7)) : leaf, w = wide - at < k + leaf * 0.2 ? wide - at : k, tip = dice(i, 6.1) - 0.5, steep = mix && !flat && dice(i, 8.7) < 0.16;
      const tilt = (flat ? turn - 90 : turn) + (mix ? 14 * (dice(i, 3.3) - 0.5) + (steep ? 45 : 0) : 0), u = [API.cosd(tilt), API.sind(tilt), 0], m = [-API.sind(tilt), API.cosd(tilt), 0], flip = match === "book" && i % 2 ? -1 : 1;
      const slope = mix ? tip : dice(match === "book" ? 1 : i, 6.1) - 0.5, v = V.norm(V.add(V.add(V.mul(u, 0.014 * (dice(i, 1.9) - 0.5) * +mix), V.mul(m, flat ? Math.sign(slope) * (0.012 + 0.045 * Math.abs(slope)) : 0.05 * slope)), [0, 0, 1]));
      const near = flat ? V.add(V.mul(u, -w / 2), V.mul(m, far(i) + 0.0006 * i)) : V.add(V.mul(u, CORE + (mix ? Math.max(0, Math.min((room - w) * dice(i, 9.1), room - w - BARK)) : 0)), V.mul(m, mix ? 0.03 * (dice(i, 5.9) - 0.5) : 0.0006 * i));
      const go = V.mul(u, flip), head = flip > 0 ? near : V.add(near, V.mul(u, w));
      out.push({ to: at + w, at: V.add(V.sub(head, V.mul(go, at)), [0, 0, off[1] + 3 * (mix ? dice(i, 4.7) : dice(1, 4.7))]), u: go, v, n: V.mul(m, flip), row: ((mix ? Math.floor(dice(i, 7.1) * LOGS) : (log ?? c.nth) % LOGS) + 0.5) / LOGS });
      at += w;
    }
    out[out.length - 1].to = 1e6;
    return out;
  };

  K.stocks = { define, KINDS, Stock, Cut, fits, lin, pick };
  K.clad = (p, m) => {
    const c = m instanceof Stock ? m.cut() : m, { stock: { kind } } = c, own = KINDS[kind], lay = own.lay?.(c.how);
    if (p) p.stock = c;
    if (p && (own.saw || !own.mat)) sheets.set(p, c);
    if (!p && !own.mat) throw new Error(kind + " must be cut onto a part. Only numeric look settings, fabric, hide or metal are allowed here");
    return { mat: c.mat, ...(lay ? { lay } : {}) };
  };
  K.stockOf = (m) => (m instanceof Stock || m instanceof Cut ? m : null);
  Object.defineProperty(Piece.prototype, "material", {
    get() { return this.stock; },
    set(m) {
      this.look(m);
    },
  });
  K.hewn = (p) => { for (let q = p; q; q = q.parent) if (q.stock) return true; return false; };
  const lay = (p, c) => {
    const f = p.world(), who = K.say(p) + " stock", [w, h, d] = p.extent, mid = p.mid, free = loose(c), whole = free && [w, h, d].sort((a, b) => a - b)[1] < c.stock.spec.log / 1000 - CORE - BARK;
    if (c.how.wrap) {
      const { w: a, h: b, grain } = c.how;
      if (!(a > 0 && b > 0)) throw new Error(who + ": wrap follows the part UVs in meters. Specify w (across grain) and h (along grain) in cut");
      return { wrap: true, turn: grain === "w", face: {}, leaves: leaves(c, a, b, who) };
    }
    const how = whole ? { ...c.how, w, h, d } : c.how;
    if (how.w !== undefined && how.h !== undefined && how.d !== undefined) {
      const E = [[1, 0, 0], [0, 1, 0], [0, 0, 1]], size = [w, h, d], want = [how.w, how.h, how.d];
      fits(who, size, want);
      const long = how.grain ? "whd".indexOf(how.grain) : want.indexOf(Math.max(...want)), [a, b] = [0, 1, 2].filter((i) => i !== long).sort((i, j) => want[j] - want[i]), v = E[long], n = E[b], u = V.cross(v, n);
      const from = V.add(V.sub(V.sub(mid, V.mul(u, want[a] / 2)), V.mul(v, want[long] / 2)), V.mul(n, size[b] / 2)), list = leaves({ stock: c.stock, nth: c.nth, how: { ...how, leaf: want[a], match: "slip" } }, want[a], want[long], who);
      return { face: { from: Fr.point(f, from), u: Fr.dir(f, u), v: Fr.dir(f, v) }, leaves: list };
    }
    const level = free ? h < Math.min(w, d) : how.d !== undefined && how.h === undefined, side = !level && w < d && how.d === undefined, size = level ? [w, d] : side ? [d, h] : [w, h], want = [how.w ?? size[0], (level ? how.d : how.h) ?? size[1]];
    fits(who, size, want);
    const A = side ? [0, 0, -1] : [1, 0, 0], B = level ? [0, 0, -1] : [0, 1, 0], along = how.grain ?? (free ? (size[0] > size[1] ? "w" : "h") : level ? "w" : "h");
    const [u, v] = along === "w" ? [V.mul(B, -1), A] : [A, B], [wide, long] = along === "w" ? [want[1], want[0]] : want;
    const corner = V.sub(V.sub(mid, V.mul(u, wide / 2)), V.mul(v, long / 2)), n = V.cross(u, v), front = V.add(corner, V.mul(n, (level ? h : side ? w : d) / 2));
    const list = leaves(c, wide, long, who);
    return { face: { from: Fr.point(f, front), u: Fr.dir(f, u), v: Fr.dir(f, v) }, leaves: list, edge: { at: [0.12, 0.004, 0], row: list[0].row } };
  };
  const slab = (top, c) => {
    const f = top.world(), who = K.say(top) + " stock", s = KINDS[c.stock.kind].data(c.stock.spec, c.finish), { how } = c, [w, h, d] = top.extent, mid = top.mid, level = how.d !== undefined && how.h === undefined, off = [...(how.off ?? [0, 0]), 0.034 * c.nth];
    const tall = how.fold && level ? h : 0, side = !level && w < d, size = level ? [w + 2 * tall, d] : [side ? d : w, h], want = [(how.w ?? size[0] - 2 * tall) + 2 * tall, (level ? how.d : how.h) ?? size[1]];
    fits(who, size, want);
    if (!how.tile && (want[0] > s.size[0] || want[1] > s.size[1])) throw new Error(who + ": requires a slab of " + want.map((q) => q.toFixed(2)).join(" × ") + " m, but this stone is only " + s.size.slice(0, 2).join(" × ") + " m. Split into multiple cuts or increase block");
    const E = [1, 0, 0], N = [0, 1, 0], Q = [0, 0, -1], all = (p) => (p.kids.length && p.kind === "group" ? p.kids.flatMap(all) : [p]);
    const AXES = { T: [E, Q, N], R: [[0, -1, 0], Q, E], L: [N, Q, [-1, 0, 0]], F: [E, N, [0, 0, 1]], S: [Q, N, E] }, FROM = { T: [0, h / 2, 0], R: [w / 2, h / 2, 0], L: [-w / 2, h / 2, 0], F: [0, 0, d / 2], S: [w / 2, 0, 0] };
    const piece = (p) => {
      const [a, b, e] = p.extent, q = Fr.point(Fr.inv(f), Fr.point(p.world(), p.mid)), face = level ? (tall && a < Math.min(b, e) ? (q[0] > mid[0] ? "R" : "L") : "T") : side ? "S" : "F";
      const base = { ids: [p.ids ?? []].flat(), from: Fr.point(f, V.add(mid, FROM[face])), axes: AXES[face].map((x) => Fr.dir(f, x)), tile: how.tile }, leaf = how.leaf ?? size[0] / 2, i = how.match === "book" ? Math.floor((V.dot(V.sub(q, mid), AXES[face][0]) + size[0] / 2) / leaf + 1e-6) : 0;
      if (i % 2 === 0) return { ...base, at: [off[0] + ({ R: w / 2, L: -w / 2 }[face] ?? 0) - i * leaf, off[1], off[2] + i * 0.034] };
      return { ...base, at: [off[0] - size[0] / 2 + leaf + (i * leaf - size[0] / 2), off[1], off[2] + i * 0.034], to: [[-1, 0, 0], [0, 1, 0], [0, 0, -1]] };
    };
    const got = API.forge.call("stock.slab", { id: c.mat, stock: s, ...(how.fullBack === true && { fullBack: true }), mm: dot ?? (how.mm ?? 1) * rough, rough: c.gloss, pieces: all(top).map(piece).filter((x) => x.ids.length) });
    if (got.mm > got.asked * 1.01) engine.call("__warn", who + ": texture exceeds one image. Increased pixel size from " + got.asked + " mm to " + got.mm.toFixed(2) + " mm. Use multiple cuts for finer detail");
  };
  KINDS.bark.mat = (c) => {
    const { tile = [1.1, 1.1], mm = 1.1 } = c.how, id = c.shine("皮_" + K.short(JSON.stringify([c.stock.key, c.how, c.finish])));
    if (!sent.has(id)) sent.set(id, API.forge.call("stock.bark", { id, ...c.stock.spec, tile, size: 2 ** Math.round(Math.log2(tile[0] * 1000 / (dot ?? mm * rough))), rough: c.gloss }));
    return id;
  };
  KINDS.bark.saw = () => {};
  KINDS.plaster.mat = (c) => c.shine("抹_" + K.short(JSON.stringify([c.stock.key, c.how, c.finish])));
  KINDS.plaster.saw = (c, ids) => {
    const { tile = [4.8, 4.8], from = 0, mm = 2.35 } = c.how, id = c.mat, { spec: s } = c.stock;
    if (!sent.has(id)) sent.set(id, API.forge.call("stock.trowel", { id, ...s, tile, size: dot ? Math.min(8192, Math.ceil(tile[0] * 1000 / dot)) : rough > 1 ? 1024 : Math.min(8192, 2 ** Math.round(Math.log2(tile[0] * 1000 / mm))), rough: c.gloss }));
    for (const x of ids) API.forge.call("stock.form", { id: x, mat: id, only: [id], tile, tie: [0, 0], many: [1, 1], seed: s.seed, base: from, cone: 0 });
  };
  KINDS.cast.mat = (c) => c.shine("浇_" + K.short(JSON.stringify([c.stock.key, c.how, c.finish])));
  KINDS.cast.saw = (c, ids) => {
    const { tile = [1.8, 0.9], tie = [0.6, 0.45], from = 0 } = c.how, many = dot ? [1, 1] : c.how.many ?? [4, 8], id = c.mat, { spec: s } = c.stock;
    if (!sent.has(id)) sent.set(id, API.forge.call("stock.cast", { id, ...s, tile, tie, many, size: dot ? Math.ceil(tile[0] * many[0] * 1000 / dot) : rough > 1 ? 1024 : 4096, rough: c.gloss }));
    for (const x of ids) API.forge.call("stock.form", { id: x, mat: id, only: [id], tile, tie, many, seed: s.seed, base: from, cone: s.cone ?? 14 });
    if (c.finish.rain) rained.set(id, { years: c.finish.rain, base: from, seed: s.seed, ids: [...(rained.get(id)?.ids ?? []), ...ids] });
  };
  const asked = engine.call("__asked", null), rough = asked.plain ? 8 : asked.render === false || engine.call("__draft", null) ? 3 : 1, dot = asked.patch;
  const loose = (c) => ["w", "h", "d", "leaf", "match", "turn"].every((k) => c.how[k] === undefined), solids = (p) => (p.kind === "group" ? p.kids.flatMap(solids) : [p]);
  K.saw = () => {
    for (const [p, c] of sheets) {
      const ids = [p.ids ?? []].flat();
      if (!ids.length) continue;
      const { saw } = KINDS[c.stock.kind];
      if (saw) {
        saw(c, ids, p);
        sheets.delete(p);
        continue;
      }
      const each = p.kind === "group" && loose(c) && c.stock.kind === "wood" ? solids(p).filter((k) => k.ids?.length && !sheets.has(k)) : [];
      if (each.length) {
        sheets.delete(p);
        for (const k of each) for (const id of k.ids) API.forge.call("stock.cut", { id, mat: c.mat, only: [c.mat], ...lay(k, new Cut(c.stock, c.how, c.finish)) });
        continue;
      }
      if (c.stock.kind !== "wood") {
        slab(p, c);
        sheets.delete(p);
        continue;
      }
      const how = lay(p, c);
      for (const id of ids) API.forge.call("stock.cut", { id, mat: c.mat, only: [c.mat], ...how });
      sheets.delete(p);
    }
  };
  K.season = () => {
    if (asked.plain) return;
    if (rained.size) {
      const have = new Set(engine.call("stage.list", {}).objects.map((o) => o.id));
      for (const [mat, { ids, base, ...r }] of rained) API.forge.call("stock.rain", { mat, ids: ids.filter((x) => have.has(x)), ground: base, most: 2048, ...r });
      rained.clear();
    }
    if (K.live) return;
    const ids = engine.call("stock.bake", {}).raw;
    if (ids.length) API.forge.call("stock.bake", { ids, px: dot ? 1000 / dot : Math.min(1400, 1158 / (K.near ?? 1.2)) / rough, ...(rough > 1 ? { most: 1024 } : {}) });
  };
  API.faces = (list, { width: wide = 2, mm = 1, tiled = false } = {}) => {
    const rocks = new Map(), cells = [], at = [];
    let x = 0, y = 0, tall = 0;
    list.forEach((c, i) => {
      if (!(c instanceof Cut) || !["rock", "stone", "porous"].includes(c.stock.kind)) throw new Error("faces entry " + (i + 1) + " must use rock({…}).cut({ w, h }); stone and porous are also supported");
      const { w = 0.3, h = w, turn = 0 } = c.how, own = KINDS[c.stock.kind].data(c.stock.spec, c.finish), key = JSON.stringify(own), far = (k) => 9 * API.rand(i * 7.7 + k);
      if (x + w > wide + 1e-6) [x, y, tall] = [0, y + tall, 0];
      if (!rocks.has(key)) rocks.set(key, [rocks.size, own]);
      cells.push({ at: [x, y], size: [w, h], of: rocks.get(key)[0], turn, from: [far(1), far(2), far(3)], edge: (c.finish.split ?? 0) * 1.1 });
      at.push([x, y, x + w, y + h]);
      [x, tall] = [x + w, Math.max(tall, h)];
    });
    const size = [wide, y + tall], id = list[0].shine("面_" + K.short(JSON.stringify([cells, [...rocks.keys()], mm, tiled])));
    API.forge.call("stock.faces", { id, size, tiled, wide: ((n) => Math.round(n / 4 / 2 ** Math.ceil(Math.log2(n / 256))) * 4 * 2 ** Math.ceil(Math.log2(n / 256)))(Math.max(256, wide * 1000 / mm / rough)), rough: list[0].gloss, rocks: [...rocks.values()].map((r) => r[1]), cells });
    return { mat: id, size, at };
  };
})();

"use strict";
(() => {
  const { V, Fr, Piece } = K, { define, lin } = K.stocks;
  const core = (p) => (p.kind === "csg" && p.kids.length ? core(p.kids[0]) : p), whole = (p) => (p.kind === "group" ? p.kids.flatMap(whole) : [p]);
  const SPUN = ["lathe", "cylinder", "torus", "ball"], SIDE = { w: 0, h: 1, d: 2 };
  const course = (p, grain) => {
    const q = core(p), f = q.world(), run = q.redo?.[1].path ?? (q.path && !q.pinned ? q.path() : null), size = q.extent;
    if (grain !== undefined && grain !== "around" && !(grain in SIDE)) throw new Error(K.say(p) + " grain must be \"around\" (local vertical axis) or \"w\", \"h\", \"d\" (width, height, depth)");
    if (grain === "around" || grain === undefined && SPUN.includes(q.kind)) return { way: "around", at: Fr.point(f, [0, 0, 0]), axis: Fr.dir(f, [0, 1, 0]) };
    if (grain === undefined && run) return { way: "path", path: run.map((x) => Fr.point(f, x)), loop: !!q.redo?.[1].loop };
    const k = grain === undefined ? size.indexOf(Math.max(...size)) : SIDE[grain];
    return { way: "run", at: Fr.point(f, q.mid), axis: Fr.dir(f, [0, 1, 2].map((i) => +(i === k))) };
  };
  define("metal", {
    own: ["color", "patina", "feed", "line", "seed"],
    base: { color: "#b9b6b0", patina: "#3a2a1c", feed: 0.12, line: 0.09, seed: 1 },
    data: (s) => s,
    mat(c) {
      const { spec: s, key } = c.stock, { polish = 0.5, turned = 0, brush = 0, tarnish = 0, coat = 0 } = c.finish, id = "metal_" + K.short(JSON.stringify([key, c.finish]));
      const set = { "surf.rough": +(0.045 + 0.5 * (1 - polish) ** 1.6).toFixed(3), "surf.metal": 1, "surf.aniso": +(0.8 * Math.max(turned, brush)).toFixed(3), "surf.cavity": 0.001, "spec.strength": 1, ...(coat ? { "surf.coat": coat, "surf.coat_rough": 0.06 } : {}) };
      API.forge.call("mat.set", { name: id, color: s.color, set });
      API.forge.call("stock.wear", { id, from: id, mean: lin(s.color), set: {}, more: { "stock.on": 3, "stock.tool": [turned, s.feed / 1000, brush], "stock.line": s.line / 1000, "stock.oxide": lin(s.patina), "stock.tarnish": tarnish } });
      return id;
    },
    saw(c, ids, p) {
      const list = whole(p).filter((q) => q.ids?.length);
      for (const q of p.kind === "group" ? list : [p]) for (const id of [q.ids].flat()) API.forge.call("stock.grain", { id, only: [c.mat], ...course(q, c.how.grain) });
    },
  });

  const OWN = ["thick", "lift", "rim", "cell", "step", "curve"];
  const at = (f, usual) => (typeof f === "function" ? f : () => f ?? usual);
  API.press = (...args) => {
    const name = typeof args[0] === "string" ? args.shift() : "press", [line, o = {}] = args, who = "press " + name;
    if (!Array.isArray(line) || line.length < 3) throw new Error(who + " needs a planar outline [[right, front], …] in meters. Set thick and lift to numbers or (x, z, distanceFromEdge) => meters");
    K.allowed("press", name, o, OWN);
    const { thick, lift, rim, cell, step, curve, ...more } = o, T = at(thick, 0.002), L = at(lift, 0);
    const l = curve ? K.curve([...line, line[0]].map(([x, z]) => [x, 0, z])).slice(0, -1).map(([x, , z]) => [x, z]) : K.ring(line, who);
    const wide = [0, 1].map((k) => Math.max(...l.map((p) => p[k])) - Math.min(...l.map((p) => p[k]))), size = cell ?? Math.max(...wide) / 110, edge = rim ?? Math.min(...wide) * 0.04;
    const { pts, tris, rim: n } = API.forge.call("press.plan", { line: l, cell: size, step: step ?? size, rim: edge }), m = pts.length, pos = [], low = (i) => (i < n ? i : i + m - n);
    const swell = (x, z, d) => T(x, z, d) * 0.5 * (d < edge ? Math.sqrt(Math.max(0, 1 - (1 - Math.max(0, d) / edge) ** 2)) : 1), H = Math.min(2e-5, edge * 0.05), nrm = [];
    const steep = (F, x, z, d, gx, gz) => [(F(x + H, z, d + H * gx) - F(x - H, z, d - H * gx)) / (2 * H), (F(x, z + H, d + H * gz) - F(x, z - H, d - H * gz)) / (2 * H)];
    const half = pts.map(([x, z, d]) => {
      const t = T(x, z, d), y = L(x, z, d);
      if (!(t > 0) || !Number.isFinite(y)) throw new Error(who + " at [" + x.toFixed(4) + ", " + z.toFixed(4) + "] has thickness " + t + " and lift " + y + ". Thickness must be positive");
      return [y, swell(x, z, d)];
    });
    for (const [i, [x, z]] of pts.entries()) pos.push([x, half[i][0] + half[i][1], z]);
    for (let i = n; i < m; i++) pos.push([pts[i][0], half[i][0] - half[i][1], pts[i][1]]);
    for (const [i, [x, z, d, gx, gz]] of pts.entries()) {
      if (i < n) { nrm[i] = [-gx, 0, -gz]; continue; }
      const [a, b] = steep(L, x, z, d, gx, gz), [p, q] = steep(swell, x, z, d, gx, gz);
      nrm[i] = V.norm([-a - p, 1, -b - q]);
      nrm[i + m - n] = V.norm([a - p, -1, b - q]);
    }
    return API.solid(name, { pos, nrm: Array.from({ length: 2 * m - n }, (_, i) => nrm[i]), tris: tris.flatMap(([a, b, c]) => [a, c, b, low(a), low(b), low(c)]) }, more);
  };

  define("rind", {
    own: ["color", "green", "flesh", "depth", "pore", "pores", "pit", "tone", "streak", "scar"],
    base: { color: "#e07a1c", green: "#8a9a2a", flesh: "#ffb070", depth: 3, pore: 1, pores: 1, pit: 0, tone: 0, streak: 0, scar: 0.2 },
    data: (s) => s,
    mat(c) {
      const { spec: s, key } = c.stock, { polish = 0.4, ripe = 0.8, bloom = 0 } = c.finish, id = "rind_" + K.short(JSON.stringify([key, c.finish])), glow = lin(s.flesh), top = Math.max(...glow);
      const set = { "surf.rough": +(0.66 - 0.4 * polish).toFixed(3), "surf.metal": 0, "surf.cavity": 0.001, "spec.strength": 1, "surf.coat": +(0.55 * polish).toFixed(3), "surf.coat_rough": +(0.34 - 0.22 * polish).toFixed(3), "surf.trans": +Math.min(1, s.depth / 10).toFixed(3) };
      API.forge.call("mat.set", { name: id, color: s.color, set });
      API.forge.call("stock.wear", { id, from: id, mean: lin(s.color), set: {}, more: { "stock.on": 4, "stock.tool": [ripe, s.streak, bloom], "stock.oxide": lin(s.green), "stock.pore": [s.tone, s.pore / 1000, s.pit / 1000], "stock.fibre": s.pores, "stock.tarnish": s.scar, "surf.trans_color": glow.map((x) => x / top) } });
      return id;
    },
    saw: () => {},
  });

  const FRUIT = ["lobes", "uneven", "segs", "seed", "sun", "many", "crease"];
  API.fruit = (...args) => {
    const name = typeof args[0] === "string" ? args.shift() : "fruit", [line, o = {}] = args, who = "fruit " + name;
    if (!Array.isArray(line) || line.length < 3 || line.some((p) => !(p.length === 2 && p[0] >= 0))) throw new Error(who + " needs a radius profile from blossom end to stem [[radius, height], …] in meters");
    K.allowed("fruit", name, o, FRUIT);
    const { lobes = 0, uneven = 0.02, segs = 40, seed = 1, sun = 0, many, crease = 80, ...more } = o, n = line.length, far = [0];
    for (let i = 1; i < n; i++) far.push(far[i - 1] + Math.hypot(line[i][0] - line[i - 1][0], line[i][1] - line[i - 1][1]));
    const pos = [], tris = [], uv = [], wide = Math.max(...line.map((p) => p[0]));
    for (const [nth, one] of (many ?? [{}]).entries()) {
      const { at = [0, 0, 0], up = [0, 1, 0], size = 1, sun: face = sun } = one, y = V.norm(up), x = V.norm(V.cross(Math.abs(y[2]) > 0.9 ? [1, 0, 0] : [0, 0, 1], y)), z = V.cross(x, y), r0 = seed + nth * 17.31, dice = (k) => API.rand(r0 + k * 3.7);
      const swell = (a, v) => {
        const mid = API.sind(180 * v), k = lobes ? API.cosd(lobes * a + 360 * dice(1)) * (0.55 + 0.9 * dice(2 + Math.floor((((a * lobes) / 360 + dice(1)) % lobes + lobes) % lobes))) : 0;
        return 1 + uneven * ((lobes ? 0.5 * k * (1.1 - 0.5 * mid) : 0) + 0.7 * API.cosd(2 * a + 360 * dice(31)) * mid + 0.45 * API.cosd(3 * a + 360 * dice(32) + 90 * v) * mid + 0.5 * API.cosd(a + 360 * dice(33)) * (v - 0.4));
      }, base = [];
      for (let i = 0; i < n; i++) {
        const v = far[i] / far[n - 1], pole = line[i][0] < wide * 0.004;
        base.push(pos.length);
        for (let j = 0; j < (pole ? 1 : segs); j++) {
          const a = (360 * j) / segs, r = pole ? 0 : line[i][0] * swell(a, v) * size, h = line[i][1] * size, p = [r * API.sind(a), h, r * API.cosd(a)];
          pos.push([0, 1, 2].map((q) => at[q] + x[q] * p[0] + y[q] * p[1] + z[q] * p[2]));
          uv.push([nth + 0.01 + 0.98 * v, pole ? 0.5 : 0.5 + 0.5 * API.cosd(a - face)]);
        }
      }
      for (let i = 0; i + 1 < n; i++) for (let j = 0; j < segs; j++) {
        const lone = (q) => (q + 1 < n ? base[q + 1] : pos.length) - base[q] === 1, k = (j + 1) % segs, A = lone(i), B = lone(i + 1), a = base[i] + (A ? 0 : j), b = base[i] + (A ? 0 : k), c = base[i + 1] + (B ? 0 : j), d = base[i + 1] + (B ? 0 : k);
        if (!A) tris.push(a, b, c);
        if (!B) tris.push(A ? a : b, d, c);
      }
    }
    return API.solid(name, { pos, tris, uv, crease }, more);
  };
  const TOME = ["width", "height", "sheets", "paper", "board", "round", "square", "bands", "lift", "ribbon", "seed", "print", "cover", "pages", "band"];
  API.book = (...args) => {
    const name = typeof args[0] === "string" ? args.shift() : "book", o = args[0] ?? {}, who = "book " + name;
    K.allowed("book", name, o, TOME);
    const { width = 0.15, height = 0.22, sheets = 160, paper = 0.11, board = 2.4, round = 0.5, square = 3, bands = 0, lift = 0.4, ribbon, seed = 1, print = (u, v) => [u, v], cover, pages, band, ...more } = o;
    const mm = 0.001, b = board * mm, t = sheets * paper * mm, T = t + 2 * b, D = width, H = height, hard = board > 1, sq = hard ? square * mm : 0, dice = (k) => API.rand(seed * 7.13 + k * 3.7);
    if (!(t > 0.001) || T > D) throw new Error(who + " sheets × paper (mm) gives a thickness of " + (t * 1000).toFixed(1) + " mm, unrealistic for a book");
    const back = D / 2 - round * 0.24 * T, sag = D / 2 - back, path = [], n = 10;
    const side = (s) => { const l = [[s * T / 2, -D / 2, 0], [s * T / 2, -D / 4, 0], [s * T / 2, back - 0.012, 0]]; if (hard) l.push([s * T / 2, back - 0.0095, 0.15], [s * (T / 2 - 0.0009), back - 0.0072, 0.6], [s * (T / 2 - 0.0013), back - 0.0055, 1], [s * (T / 2 - 0.0009), back - 0.0036, 0.6], [s * T / 2, back - 0.0014, 0.15]); return l; };
    path.push(...side(1));
    for (let i = 0; i <= n; i++) { const a = 90 - (180 * i) / n; path.push([(T / 2) * API.sind(a), back + (sag + 1e-5) * API.cosd(a) ** (hard ? 1 : 0.5), 0, 1]); }
    path.push(...side(-1).reverse());
    const m = path.length, far = [0], dir = path.map((_, i) => { const p = path[Math.max(0, i - 1)], q = path[Math.min(m - 1, i + 1)], l = Math.hypot(q[0] - p[0], q[1] - p[1]); return [(q[1] - p[1]) / l, -(q[0] - p[0]) / l]; });
    for (let i = 1; i < m; i++) far.push(far[i - 1] + Math.hypot(path[i][0] - path[i - 1][0], path[i][1] - path[i - 1][1]));
    const r = Math.min(b * 0.45, 0.0009), skin = hard ? b : Math.max(b, 0.0002), ring = [];
    const rungs = [...new Set([0, 1, ...Array.from({ length: 7 }, (_, k) => k / 6), ...(bands ? Array.from({ length: bands }, (_, j) => [-1.6, -1.15, -0.85, -0.45, 0, 0.45, 0.85, 1.15, 1.6].map((q) => (j + 1) / (bands + 1) + (q * 0.0021) / H)).flat() : [])])].sort((p, q) => p - q);
    for (const k of rungs) ring.push([0, r + (H - 2 * r) * k, k]);
    ring.push([r * 0.3, H - r * 0.3, -1], [r, H, -1], [skin - r * 0.5, H, -1], [skin, H - r * 0.5, -1], [skin, r * 0.5, -1], [skin - r * 0.5, 0, -1], [r, 0, -1], [r * 0.3, r * 0.3, -1]);
    const pos = [], uv = [], tris = [], w = ring.length, edge = (i) => far[i] / far[m - 1], from = edge(path.findIndex((p) => p[3])), to = 1 - from;
    for (let i = 0; i < m; i++) for (const [deep, y, k] of ring) {
      const ridge = bands && path[i][3] && k >= 0 ? 0.0021 * Math.max(...Array.from({ length: bands }, (_, j) => Math.exp(-((((k - (j + 1) / (bands + 1)) * H) / 0.0021) ** 4)))) * Math.max(0, 1 - Math.abs(path[i][0] / (T / 2)) ** 8) : 0;
      pos.push([path[i][0] + dir[i][0] * (ridge - deep), y, path[i][1] + dir[i][1] * (ridge - deep)]);
      uv.push(print(edge(i), y / H, [from, to]));
    }
    for (let i = 0; i + 1 < m; i++) for (let k = 0; k < w; k++) { const a = i * w + k, c = i * w + ((k + 1) % w); tris.push(a, c, a + w, c, c + w, a + w); }
    for (const [i, flip] of [[0, 0], [m - 1, 1]]) { const at = pos.length; pos.push([path[i][0] - dir[i][0] * skin / 2, H / 2, path[i][1]]); uv.push(print(edge(i), 0.5, [from, to])); for (let k = 0; k < w; k++) { const a = i * w + k, c = i * w + ((k + 1) % w); tris.push(...(flip ? [at, a, c] : [at, c, a])); } }
    const shell = API.solid(name + "壳", { pos, uv, tris, crease: 50 });
    if (cover) shell.look(cover);
    const cols = Math.max(8, Math.min(36, Math.round(t / 0.0008))), P = [], U = [], X = [], lo = sq, hi = H - sq, near = back - 0.0012, fore = -D / 2 + sq, puff = [], tone = [];
    for (let i = 0; i <= cols; i++) { const g = Math.floor((i * t) / cols / 0.0014); puff.push(lift * ((dice(g + 5) > 0.78 ? 0.0009 : 0.00022) * (dice(g + 40) - 0.35) + 0.00009 * (dice(i + 90) - 0.5))); tone.push(lift * 0.00016 * (dice(i + 200) - 0.5)); }
    for (let i = 0; i <= cols; i++) {
      const s = i / cols, x = (s - 0.5) * t * 0.999, k = 1 - (2 * s - 1) ** 2, z0 = fore + round * 0.13 * T * k + puff[i], z1 = near + round * 0.2 * T * k, q = tone[i];
      for (const [y, z] of [[lo - q, z1], [lo - q, z0 + 0.0002], [lo + 0.0002, z0], [H / 2, z0 + 0.4 * q], [hi - 0.0002, z0], [hi + q, z0 + 0.0002], [hi + q, (z0 + z1) / 2], [hi + q, z1]]) { P.push([x, y, z]); U.push([x, y + z]); }
    }
    for (let i = 0; i < cols; i++) for (let k = 0; k < 7; k++) { const a = i * 8 + k, c = a + 1; X.push(a, c, a + 8, c, c + 8, a + 8); }
    const block = API.solid(name + "页", { pos: P, uv: U, tris: X, crease: 50 });
    if (pages) block.look(pages);
    const list = [shell, block], arch = Array.from({ length: 8 }, (_, i) => { const s = i / 7, x = (s - 0.5) * t * 0.99; return [x, near + round * 0.2 * T * (1 - (2 * s - 1) ** 2) - 0.0006]; });
    if (hard) for (const y of [lo - 0.0002, hi + 0.0002]) { const e = API.tube(name + "堵头布" + (y > H / 2 ? "上" : "下"), arch.map(([x, z]) => [x, y, z]), { section: [0, 72, 144, 216, 288].map((a) => [0.00085 * API.cosd(a), 0.00085 * API.sind(a)]), curve: false }); if (band) e.look(band); list.push(e); }
    if (ribbon) { const x = 0.12 * t, at = [[x, hi, near - 0.004], [x + 0.0002, hi + 0.0006, 0], [x, hi - 0.002, fore - 0.0006], [x + 0.001, H * 0.5, fore - 0.0016], [x + 0.003, -0.0, fore - 0.003]]; const e = API.tube(name + "书签带", K.curve(at), { section: [[-0.0022, 0], [0.0022, 0], [0.0022, 0.0003], [-0.0022, 0.0003]], up: [0, 0, 1], curve: false }); e.look(ribbon); list.push(e); }
    return API.group(name, list, more);
  };
  define("crumb", {
    own: ["color", "crust", "hole", "holes", "fine", "flour", "vein", "veins", "depth", "seed"],
    base: { color: "#ead9b4", crust: "#8a4a1c", hole: 6, holes: 0.35, fine: 0.5, flour: 0, vein: "#39505a", veins: 0, depth: 3, seed: 1 },
    data: (s) => s,
    mat(c) {
      const { spec: s, key } = c.stock, { bake = 0.6, polish = 0.1 } = c.finish, id = "crumb_" + K.short(JSON.stringify([key, c.finish]));
      API.forge.call("mat.set", { name: id, color: s.color, set: { "surf.rough": +(0.9 - 0.55 * polish).toFixed(3), "surf.metal": 0, "surf.cavity": 0.001, "spec.strength": 1, "surf.trans": +Math.min(1, s.depth / 10).toFixed(3), ...(polish > 0.3 ? { "surf.coat": +(0.5 * polish).toFixed(3), "surf.coat_rough": 0.3 } : {}) } });
      API.forge.call("stock.wear", { id, from: id, mean: lin(s.color), set: {}, more: { "stock.on": 5, "stock.tool": [bake, s.flour, s.holes], "stock.line": s.hole / 1000, "stock.oxide": lin(s.crust), "stock.pore": lin(s.vein), "stock.tarnish": s.veins, "stock.fibre": s.fine, "surf.trans_color": [1, 0.78, 0.5] } });
      return id;
    },
    saw: () => {},
  });

  const LOAF = ["width", "height", "length", "from", "to", "slashes", "uneven", "seed", "full", "segs", "foot"];
  API.loaf = (...args) => {
    const name = typeof args[0] === "string" ? args.shift() : "loaf", o = args[0] ?? {};
    K.allowed("loaf", name, o, LOAF);
    const { width: wide = 0.18, height: tall = 0.09, length: long = 0.24, from = -0.5, to = 0.5, slashes = [], uneven = 0.04, seed = 1, full = 0.55, segs = 170, foot = 0.2, ...more } = o, dice = (k) => API.rand(seed * 9.1 + k * 3.3), a0 = from * long, a1 = to * long;
    const wave = (x, y, z) => { let s = 0; for (let k = 1; k <= 5; k++) s += (API.sind(x * 1900 * k + 360 * dice(k)) * API.cosd(z * 1700 * k + 360 * dice(k + 9)) + API.sind(y * 2300 * k + 360 * dice(k + 20)) * 0.6) / k; return s * 0.42; };
    const lines = slashes.map((s) => ({ ...s, at: K.curve(s.path.map(([x, z]) => [x, 0, z])).map(([x, , z]) => [x, z]) }));
    const groove = (x, z) => {
      let dig = 0, pale = 0, ear = 0;
      for (const { at, depth: deep = 0.008, width: open = 0.007 } of lines) {
        let best = 9, side = 1, run = 0;
        for (let i = 0; i + 1 < at.length; i++) { const p = at[i], q = at[i + 1], dx = q[0] - p[0], dz = q[1] - p[1], k = Math.max(0, Math.min(1, ((x - p[0]) * dx + (z - p[1]) * dz) / (dx * dx + dz * dz))), ex = x - p[0] - dx * k, ez = z - p[1] - dz * k, d = Math.hypot(ex, ez); if (d < best) { best = d; side = Math.sign(dx * ez - dz * ex) || 1; run = (i + k) / (at.length - 1); } }
        const live = Math.min(1, 6 * run, 6 * (1 - run)), w = open * (0.35 + 0.65 * API.sind(180 * run)), g = Math.exp(-((best / w) ** 2)) * live, e = side > 0 ? Math.exp(-(((best - 1.35 * w) / (0.5 * w)) ** 2)) * live : 0.3 * Math.exp(-(((best - 1.4 * w) / (0.6 * w)) ** 2)) * live;
        dig += deep * g - 0.42 * deep * e; pale = Math.max(pale, g); ear = Math.max(ear, e);
      }
      return [dig, pale, ear];
    };
    const outline = (x) => {
      const u = Math.min(1, Math.abs((2 * x) / long)), w = (wide / 2) * Math.max(0, 1 - u ** 2.3) ** full, h = tall * Math.max(0, 1 - u ** 2.5) ** (full * 0.92), low = foot * h;
      return Array.from({ length: segs }, (_, k) => {
        const f = k < segs * 0.72 ? (180 * k) / (segs * 0.72) : 180 + (180 * (k - segs * 0.72)) / (segs * 0.28), c = API.cosd(f), s = API.sind(f), z = w * Math.sign(c) * Math.abs(c) ** 0.88, y = s >= 0 ? low + (h - low) * s ** 0.86 : low * (1 - Math.abs(s) ** 0.42), [dig, pale, ear] = s > 0.1 ? groove(x, z) : [0, 0, 0], k2 = 1 + uneven * wave(x, y, z) * (s > -0.2 ? 1 : 0.2), up = Math.min(1, Math.max(0, s * 2));
        return [[x, Math.max(0, y * k2 - dig * up), z * k2], Math.max(0, Math.min(1, 0.5 + 0.28 * s + 0.34 * ear - 0.6 * pale + 0.12 * wave(x * 2, y, z * 2) - (s < 0 ? 0.1 : 0)))];
      });
    };
    const n = Math.max(3, Math.round((a1 - a0) / Math.min(0.0018, long / 90))), ease = (t) => (from <= -0.5 && to >= 0.5 ? 0.5 - 0.5 * API.cosd(180 * t) : from <= -0.5 ? 1 - API.cosd(90 * t) : to >= 0.5 ? API.sind(90 * t) : t), pos = [], uv = [], tris = [], rings = [];
    for (let i = 0; i <= n; i++) { const x = a0 + (a1 - a0) * ease(i / n), l = outline(Math.max(-0.4995 * long, Math.min(0.4995 * long, x))); rings.push(l); for (const [p, b] of l) { pos.push([x, p[1], p[2]]); uv.push([-0.02, b]); } }
    for (let i = 0; i < n; i++) for (let k = 0; k < segs; k++) { const a = i * segs + k, b = i * segs + ((k + 1) % segs); tris.push(a, a + segs, b, b, a + segs, b + segs); }
    const face = (l, x, flip) => {
      const p = l.map(([q]) => q), mid = [0, 1, 2].map((j) => p.reduce((s, q) => s + q[j], 0) / segs), steps = [0, 0.02, 0.05, 0.1, 0.18, 0.32, 0.5, 0.7, 0.88], base = pos.length, small = Math.min(...p.map((q) => Math.hypot(q[1] - mid[1], q[2] - mid[2])));
      for (const t of steps) for (const q of p) { pos.push([x, q[1] + (mid[1] - q[1]) * t, q[2] + (mid[2] - q[2]) * t]); uv.push([t * (0.6 * small + 0.4 * Math.hypot(q[1] - mid[1], q[2] - mid[2])), 0]); }
      pos.push([x, mid[1], mid[2]]); uv.push([small, 0]);
      const last = pos.length - 1, m = steps.length;
      for (let j = 0; j < m; j++) for (let k = 0; k < segs; k++) { const a = base + j * segs + k, b = base + j * segs + ((k + 1) % segs), t = j + 1 < m ? [a, b, a + segs, b, b + segs, a + segs] : [a, b, last]; for (let q = 0; q < t.length; q += 3) tris.push(...(flip ? t.slice(q, q + 3) : [t[q], t[q + 2], t[q + 1]])); }
    };
    const tip = (l, x, flip) => { const o = pos.length; pos.push([x, l.reduce((s, [q]) => s + q[1], 0) / segs, 0]); uv.push([-0.02, 0.45]); const base = flip ? 0 : n * segs; for (let k = 0; k < segs; k++) { const a = base + k, b = base + ((k + 1) % segs); tris.push(...(flip ? [o, a, b] : [o, b, a])); } };
    (from > -0.5 ? face : tip)(rings[0], a0, true);
    (to < 0.5 ? face : tip)(rings[n], a1, false);
    return API.solid(name, { pos, uv, tris, crease: 62 }, more);
  };
})();
"use strict";
(() => {
  const { define } = K.stocks;
  const hex = (c, k) => "#" + [1, 3, 5].map((i) => Math.round(Math.min(255, parseInt(c.slice(i, i + 2), 16) * k)).toString(16).padStart(2, "0")).join(""), dyed = (c, k) => (typeof c === "string" ? hex(c, k) : c.map((x) => Math.min(1, x * k * k)));
  const LAY = ["to", "turn", "flip", "vee"];

  define("fabric", {
    own: ["name", "color", "thread", "weft", "twill", "gap", "slub", "bump", "metal", "game"],
    base: { color: "#b9b2a6", thread: 1.6 },
    cut: LAY,
    data: (s) => s,
    lay: (how) => (Object.keys(how).length ? how : undefined),
    mat({ stock: { spec: s }, finish: { polish = 1 / 3, sheen, coat } }) {
      if (s.twill !== undefined && !(Number.isInteger(s.twill) && s.twill !== 0 && Math.abs(s.twill) <= 8)) throw new Error("fabric twill must be an integer: 2 for 2×2 twill, 1 for plain weave, negative for the opposite diagonal");
      return K.surface({ kind: "fabric", name: s.name, color: s.color, metal: s.metal, rough: +(0.95 - 0.6 * polish).toFixed(3), sheen, ...(polish > 0.6 ? { aniso: +Math.min(1, polish).toFixed(3) } : {}), ...(coat ? { coat, coat_even: 1 } : {}), game: s.game, on: [{ weave: s.thread, twill: s.twill, gap: s.gap, vary: s.slub, color: s.weft, bump: s.bump }] }).mat;
    },
    saw: () => {},
  });
  define("hide", {
    own: ["name", "color", "grain", "bump", "vary", "game"],
    base: { color: "#4a2d1d", grain: 1.4, vary: 0.35 },
    cut: [],
    data: (s) => s,
    mat({ stock: { spec: s }, finish: { polish = 0.4, coat } }) {
      return K.surface({ kind: "hide", name: s.name, color: s.color, rough: +(0.75 - 0.5 * polish).toFixed(3), coat, game: s.game, on: [{ grain: [s.grain * 0.5, s.grain * 1.6], color: dyed(s.color, 0.76), mix: s.vary, bump: s.bump ?? s.grain * 0.09 }, { noise: s.grain * 50, color: dyed(s.color, 1.14), mix: s.vary }] }).mat;
    },
    saw: () => {},
  });
})();

"use strict";
(() => {
  const { Piece } = K;
  const asked = [], KEYS = ["name", "tris", "size", "bake", "tol", "fill", "parts", "apart", "eye", "mid", "far", "textures", "format"];
  const made = (p) => (p.kind === "group" ? p.kids.flatMap(made) : [p]);
  const idsOf = (x) => [...new Set(K.flat([x]).flatMap((p) => {
    if (!(p instanceof Piece)) return [String(p)];
    if (p.ids) return p.ids;
    const chain = [];
    let q = p;
    for (; q && !q.ids; q = q.parent) chain.unshift(q.name);
    const all = q ? made(q) : [], mine = new Set(made(p)), path = "." + chain.join(".") + ".";
    const l = all.length === q?.ids.length ? q.ids.filter((_, i) => mine.has(all[i])) : (q?.ids ?? []).filter((id) => ("." + id + ".").includes(path));
    if (!l.length) throw new Error("lowpoly apart: " + K.say(p) + " is not in the low-poly selection. Add it to the first argument");
    return l;
  }))];
  API.lowpoly = (what, o = {}) => {
    const list = K.flat(typeof what === "string" ? API.solid(what) : what), odd = Object.keys(o).find((k) => !KEYS.includes(k));
    if (odd) throw new Error("Unknown lowpoly option " + odd + ". Options: " + KEYS.join(", "));
    if (!list.length) throw new Error("lowpoly expects a part or part name first");
    if (o.bake === false) K.live = true;
    else K.fine = 0.0005;
    asked.push([list, o]);
  };
  const film = K.film;
  K.film = () => {
    const todo = engine.call("__bare", null) ? [] : asked.splice(0).sort((a, b) => (a[1].bake === false ? 0 : 1) - (b[1].bake === false ? 0 : 1));
    for (const [list, o] of todo) {
      if (o.bake !== false && K.live) K.live = false, K.season();
      const ids = [...new Set(K.flat(list.map((p) => p.build())))];
      K.saw();
      const mm = (v) => (v === undefined ? undefined : v / 1000), name = o.name ?? list[0].name;
      const loose = (x) => !(x instanceof Piece) && typeof x === "object" && !Array.isArray(x) && x.of !== undefined;
      const apart = o.apart === undefined ? undefined : [].concat(o.apart).map((x) => (loose(x) ? { of: idsOf(x.of), name: x.name ?? K.flat([x.of])[0]?.name, at: x.at === undefined ? undefined : K.spot(x.at, "mid0").find(null).p } : { of: idsOf(x), name: K.flat([x])[0]?.name }));
      const eye = o.eye === undefined ? undefined : (typeof o.eye[0] === "number" ? [o.eye] : [].concat(o.eye)).map((e) => K.spot(e, "mid0").find(null).p);
      const parts = o.parts && Object.fromEntries(Object.entries(o.parts));
      const dir = (engine.call("__out", null) ?? ".").replace(/\\/g, "/") + "/low";
      const r = engine.call("clean.low", JSON.parse(JSON.stringify({ ids, name, tris: o.tris, size: o.bake === false ? 0 : o.size, tol: mm(o.tol), fill: mm(o.fill), parts, apart, eye, mid: o.mid, far: o.far, textures: o.textures, format: o.format, dir: engine.call("__draft", null) ? undefined : dir })));
      const countText = (n) => (n >= 1e4 ? +(n / 1e3).toFixed(1) + "K" : String(n)), l = r.levels;
      const say = [name + " low-poly: " + countText(r.was) + " → " + l.map((x) => ({ near: "near ", mid: "medium ", far: "far " })[x.level] + countText(x.tris) + " (silhouette deviation " + +x.outline_mm[1].toFixed(1) + " mm)").join(", ")];
      for (const p of r.parts) say.push("  " + p.name.split(".").pop() + ": " + p.how + ", " + countText(p.was) + " → " + countText(p.tris) + (p.note ? " (" + p.note + ")" : ""));
      if (r.gone.length) say.push("  removed (hidden from outside): " + r.gone.join(", "));
      engine.call("__echo", say.join("\n"));
      for (const id of [...r.mid, ...r.far]) engine.call("mesh.delete", { ids: id });
      (K.lows ??= []).push(r);
    }
    if (todo.length) K.live = false;
    film();
  };
})();

"use strict";
(() => {
  const { Piece } = K, defs = K.defs;
  const plain = (x) => x !== null && typeof x === "object" && !Array.isArray(x) && !(x instanceof Piece) && K.record(x);
  const FIRST = { ball: "radius", box: "size", lathe: "profile", plate: "outline", slab: "outline", limb: "path", tube: "path", ribbon: "path", loft: "sections", sheet: "lines", fill: "edges", words: "text", cloth: "size", panel: "base", dent: "base", press: "outline", fruit: "outline" };
  K.first = FIRST;
  const fits = (t, v) => {
    if (t === "*" || v === undefined) return true;
    if (t === "n") return typeof v === "number" && Number.isFinite(v);
    if (t === "s") return typeof v === "string";
    if (t === "b") return typeof v === "boolean";
    if (t === "fn") return typeof v === "function";
    if (t === "%") return typeof v === "string";
    if ("l" in t) return v === t.l;
    if (t.o) return t.o.some((x) => fits(x, v));
    if (t.a) return Array.isArray(v) && v.every((x) => fits(t.a, x));
    if (t.t) return Array.isArray(v) && v.length === t.t.length && t.t.every((x, i) => fits(x, v[i]));
    if (t.m) return v !== null && typeof v === "object" && !Array.isArray(v) && Object.entries(t.m).every(([k, [must, x]]) => (v[k] === undefined ? !must : fits(x, v[k])));
    return true;
  };
  const told = (t, deep = 0) => {
    if (typeof t === "string") return { n: "a number", s: "a string", b: "true / false", fn: "a function", "%": "\"80%\"" }[t] ?? "…";
    if ("l" in t) return JSON.stringify(t.l);
    if (t.o) return [...new Set(t.o.map((x) => told(x, deep)))].slice(0, 8).join(" | ");
    if (t.a) return "[" + told(t.a, deep + 1) + ", …]";
    if (t.t) return "[" + t.t.map((x) => told(x, deep + 1)).join(", ") + "]";
    return deep > 1 ? "{…}" : "{ " + Object.entries(t.m).slice(0, 6).map(([k, [must, x]]) => k + (must ? ": " : "?: ") + told(x, deep + 1)).join(", ") + " }";
  };
  const shown = (v) => {
    const s = typeof v === "function" ? "a function" : v instanceof Piece ? K.say(v) : JSON.stringify(v) ?? String(v);
    return s.length > 48 ? s.slice(0, 47) + "…" : s;
  };
  const apart = (a, b) => {
    let row = Array.from({ length: b.length + 1 }, (_, i) => i);
    for (let i = 1; i <= a.length; i++) row = row.reduce((l, up, j) => [...l, j ? Math.min(l[j - 1] + 1, up + 1, row[j - 1] + (a[i - 1] !== b[j - 1])) : i], []);
    return row[b.length];
  };
  const near = K.nearWord = (w, list) => {
    const [best] = list.map((x) => [apart(w.toLowerCase(), x.toLowerCase()), x]).sort((a, b) => a[0] - b[0]);
    return best && best[0] <= Math.max(1, Math.floor(w.length / 3)) ? best[1] : list.find((x) => x.length > 2 && (w.startsWith(x) || x.startsWith(w)));
  };
  const NOTE = { r: "radius", h: "height", w: "width", t: "thick", color: "mat: { color }", rough: "mat: { rough }", metal: "mat: { metal }", material: "mat", position: "use .at([x, y, z]) for placement", at: "use .at([x, y, z]) for placement", rotation: "use spin or lean when placing", segments: "segs", bevel: "round", points: "path or outline", thickness: "thick or depth", closed: "loop", smooth: "curve: true" };
  K.vet = (title, name, o, skip = []) => {
    const def = defs[title];
    if (!def) return;
    const who = title + (name ? " “" + name + "”" : ""), all = Object.keys(def.keys);
    for (const k of def.keys["*"] ? [] : Object.keys(o)) if (!def.keys[k] && !skip.includes(k)) {
      const like = NOTE[k] ?? (typeof Piece.prototype[k] === "function" ? "a method, chain it as ." + k + "(…)" : near(k, all));
      throw new Error(who + " has no option " + k + (like ? ". Did you mean " + like + "?" : ".") + " Options: " + def.own.join(", ") + (def.keys.mat && all.length > def.own.length ? "; common options: mat round segs key tags float" : "") + ". See help " + title);
    }
    for (const k of def.own) if (def.keys[k][0] && o[k] === undefined) throw new Error(who + " is missing " + k + "; expected " + told(def.keys[k][1]));
    for (const [k, v] of Object.entries(o)) if (def.keys[k] && !fits(def.keys[k][1], v)) throw new Error(who + " " + k + " requires " + told(def.keys[k][1]) + ", got " + shown(v));
  };
  const RAW = ["pos", "tris", "uv", "color", "nrm"];
  const known = (title, name, p, args) => {
    if (p instanceof Piece && !K.sealed(p)) K.core(p).born ??= { title, name, args, own: defs[title].own };
    return p;
  };
  const adapt = (title, make) => {
    const main = FIRST[title];
    return (...args) => {
      const name = typeof args[0] === "string" && (title !== "solid" || args.length > 1 && typeof args[1] !== "string" && args[1] !== undefined) ? args.shift() : null, head = name === null ? [] : [name], [x, o] = args;
      if (title === "solid") {
        if (!plain(x) || !x.pos) return make(...head, ...args);
        const all = { ...x, ...o };
        K.vet(title, name, all);
        return known(title, name, make(...head, Object.fromEntries(RAW.filter((k) => all[k] !== undefined).map((k) => [k, all[k]])), Object.fromEntries(Object.entries(all).filter(([k]) => !RAW.includes(k)))), [all]);
      }
      if (!main) {
        if (plain(x)) K.vet(title, name, x);
        return known(title, name, make(...head, ...args), [plain(x) ? x : {}]);
      }
      const whole = plain(x) && (main in x || o === undefined);
      const all = whole ? { ...x, ...o } : { [main]: x, ...o };
      if (whole || title !== "tube" && title !== "ribbon" && title !== "limb") K.vet(title, name, all);
      const { [main]: size, ...rest } = all;
      return known(title, name, make(name ?? title, size, rest), [size, rest]);
    };
  };
  K.adaptAll = () => {
    for (const [title, def] of Object.entries(defs)) {
      const make = API[title];
      if (typeof make !== "function") continue;
      if (def.shape) API[title] = adapt(title, make);
      else API[title] = (...args) => {
        const o = args[def.at];
        if (plain(o)) K.vet(title, null, o);
        return make(...args);
      };
    }
  };
})();

"use strict";
(() => {
  const { V, Piece } = K;
  const word = (x, who) => {
    if (typeof x !== "string" && typeof x !== "number" || !String(x).trim()) throw new Error(who + " requires a short word, got " + JSON.stringify(x));
    return String(x).trim().replace(/[.#|\s]+/g, "-");
  };
  K.identify = (p, { key, tags, ...rest }, back) => {
    if (key !== undefined) p.key = word(key, K.say(p) + " key");
    if (tags !== undefined) p.tagged = [...new Set([].concat(tags).map((t) => word(t, K.say(p) + " tags")))];
    return back ? p : rest;
  };
  const sizes = (i) => ({ configurable: true, get() { return K.glance(() => this.extent[i]) * this.size; } });
  Object.defineProperties(Piece.prototype, { width: sizes(0), height: sizes(1), depth: sizes(2) });
  Object.assign(Piece.prototype, {
    tag(...l) {
      K.touch(this.parent);
      this.tagged = [...new Set([...(this.tagged ?? []), ...l.flat().map((t) => word(t, K.say(this) + " tag"))])];
      return this;
    },
    instance(name, o) {
      this.twin ??= this;
      return Object.assign(this.clone(name, o), { twin: this.twin });
    },
    adjust(patch) {
      if (!K.isPlain(patch)) throw new Error(K.say(this) + " adjust expects only the fields to change: .adjust({ rough: 0.6 }). Use .look for full replacement");
      const leaves = this.kind === "group" ? K.leavesOf(this).filter((p) => !p.hidden) : [this];
      for (const p of leaves) {
        const worn = K.wornBy(p), spec = worn == null ? {} : K.specOf(worn.mat);
        if (!spec) throw new Error(K.say(p) + " uses stock or photographic material. Instead of partial edits use .material = stock.with({ … }).cut() or replace it with .look");
        const { name, ...rest } = spec;
        p.look({ ...rest, ...patch });
      }
      return this;
    },
  });

  const every = (list, path, out, deep = true) => {
    for (const [p, n] of K.named(list)) {
      const at = [...path, n];
      out.push([p, at]);
      if (deep && (p.kind === "group" || p.kind === "csg")) every(p.kids, at, out);
    }
    return out;
  };
  const glob = (w) => new RegExp("^" + w.split("*").map((x) => x.replace(/[$()+.?[\\\]^{|}]/g, "\\$&")).join(".*") + "$");
  const seg = (w) => {
    const [name, id] = w.split("#"), re = glob(name), mark = id === undefined ? null : glob(id);
    return (n) => { const [a, b = ""] = n.split("#"); return re.test(a) && (!mark || mark.test(b)); };
  };
  const byPath = (text) => {
    const l = text.split(",").map((t) => t.trim()).filter(Boolean);
    if (!l.length) throw new Error("Specify a name: select(\"Tree.Bauble\"), select(\"Gift.*\") or select({ tag: \"light\" })");
    const rules = l.map((t) => t.split(".").map((w) => (w === "**" ? null : seg(w))));
    const fits = (rule, path) => {
      if (!rule.length) return !path.length;
      const last = rule.at(-1);
      if (last === null) return path.some((_, i) => i > 0 && ends(rule.slice(0, -1), path.slice(0, i)));
      return path.length > 0 && last(path.at(-1)) && (rule.length === 1 || fits(rule.slice(0, -1), path.slice(0, -1)));
    };
    const ends = (rule, path) => (rule.length ? fits(rule, path) : true);
    return (_, path) => rules.some((r) => ends(r, path));
  };
  const FIELDS = ["name", "kind", "part", "provide", "tag", "key", "material", "deep"];
  const worn = (p, m) => {
    if (p.kind === "group") return false;
    const own = K.wornBy(p);
    if (own == null) return false;
    if (typeof m !== "string") return K.paint(m) === K.paint(own);
    const spec = K.specOf(own.mat);
    return own.mat === m || spec?.name === m || typeof spec?.color === "string" && spec.color.toLowerCase() === m.toLowerCase();
  };
  const byField = (q) => {
    const odd = Object.keys(q).find((k) => !FIELDS.includes(k));
    if (odd) throw new Error("Unknown select option " + odd + ". Options: " + FIELDS.join(", "));
    if (q.deep !== undefined && typeof q.deep !== "boolean") throw new Error("select deep must be true or false");
    for (const k of ["name", "kind", "part", "provide", "tag", "key"]) if (q[k] !== undefined && typeof q[k] !== "string") throw new Error("select " + k + " requires a word");
    const name = q.name === undefined ? null : glob(q.name), key = q.key === undefined ? null : glob(q.key);
    return (p) => (!name || name.test(p.name)) && (q.kind === undefined || p.kind === q.kind) && (q.part === undefined || p.unit?.id === q.part) && (q.provide === undefined || K.modelOf(p.unit)?.provide === q.provide) &&
      (q.tag === undefined || !!p.tagged?.includes(q.tag)) && (!key || p.key !== undefined && key.test(p.key)) && (q.material === undefined || worn(p, q.material));
  };

  class Selection extends Array {
    static get [Symbol.species]() {
      return Array;
    }
    each(fn) {
      this.forEach(fn);
      return this;
    }
    select(q) {
      return pack(this.flatMap((p) => [...K.selectIn(p, q)]));
    }
    get names() {
      return this.map((p) => p.name);
    }
    get bounds() {
      const l = this.map((p) => p.bounds());
      if (!l.length) return null;
      const min = [0, 1, 2].map((i) => Math.min(...l.map((b) => b.min[i]))), max = [0, 1, 2].map((i) => Math.max(...l.map((b) => b.max[i])));
      return { min, max, size: V.sub(max, min), center: V.mul(V.add(min, max), 0.5) };
    }
  }
  const pack = (l) => {
    const out = new Selection();
    for (const p of new Set(l)) out.push(p);
    return out;
  };
  for (const k of ["look", "adjust", "grow", "shift", "noise", "round", "set", "guide", "tag", "bend", "twist", "taper", "collide", "lock", "wear", "dust", "fade"]) {
    Selection.prototype[k] = function (...a) {
      if (!this.length) throw new Error("No matches for select. ." + k + " has nothing to modify: select sees only parts already created before it");
      this.forEach((p) => p[k](...a));
      return this;
    };
  }
  const pickFrom = (list, q, deep) => {
    if (typeof q === "string") {
      const test = byPath(q);
      return pack(every(list, [], []).filter(([p, at]) => test(p, at)).map(([p]) => p));
    }
    if (!K.isPlain(q)) throw new Error("Use select with \"Tree.Bauble\" or { tag: \"light\" }");
    const test = byField(q), all = q.deep ?? (deep || ["tag", "key", "material"].some((k) => q[k] !== undefined));
    return pack(every(list, [], [], all).filter(([p]) => test(p)).map(([p]) => p));
  };
  K.selectIn = (p, q) => (p.kind === "group" || p.kind === "csg" ? K.glance(() => pickFrom(p.kids, q, false)) : pack([]));
  K.select = (q) => K.glance(() => pickFrom(K.roots(), q, true));
  K.Selection = Selection;
  K.pack = pack;
  K.everyPiece = (list) => every(list, [], []);
})();

"use strict";
(() => {
  const { V, Fr, X, Y, Z, WORDS, Piece, Spot } = K;
  const neg = (v) => V.mul(v, -1), num = (x) => typeof x === "number" && Number.isFinite(x);
  const OWN = ["at", "facing", "size", "depth", "turn", "gap", "by", "note"];
  const span = (x, who, what) => {
    if (x === undefined) return undefined;
    const l = num(x) ? [x, x] : x;
    if (!Array.isArray(l) || l.length !== 2 || !l.every(num) || l[0] > l[1]) throw new Error(who + " " + what + " expects [min, max] or a number");
    return l;
  };
  const facing = (w, who) => {
    const d = Array.isArray(w) ? w : WORDS[w];
    if (!d || d.length !== 3 || !d.every(num) || V.len(d) < 1e-6) throw new Error(who + " facing must be left, right, up, down, front, back or [x, y, z]");
    return V.norm(d);
  };

  class Socket extends Spot {
    constructor(piece, name, how) {
      super(piece, how.way ?? Y, {});
      Object.assign(this, { name, how });
    }
    find(space) {
      const p = this.piece, f = p.seen(space), a = this.how.at.find(p), n = this.how.way ?? V.norm(a.n);
      return { p: Fr.point(f, a.p), n: V.norm(Fr.dir(f, n)), m: [X, Y, Z].map((d) => Fr.dir(f, d)), t: K.tangent(n).map((d) => V.norm(Fr.dir(f, d))), who: null };
    }
    slide() {
      throw new Error(K.say(this.piece) + " socket " + this.name + " is fixed. Change at in socket to move it");
    }
    turn() {
      throw new Error(K.say(this.piece) + " socket " + this.name + " cannot use turn. Use .connect(socket, { spin: 30 }) when attaching");
    }
  }

  const named = (p, name, what) => {
    if (typeof name !== "string" || !name.trim()) throw new Error(K.say(p) + " " + what + " expects a name first");
    return name.trim();
  };
  Object.assign(Piece.prototype, {
    anchor(name, x) {
      named(this, name, "anchor");
      if (x === undefined) return this.spot(name);
      K.touch(this);
      return K.hooks(this, { [name]: x });
    },
    socket(name, o) {
      named(this, name, "socket");
      const who = K.say(this) + " socket " + name;
      if (o === undefined) {
        const s = this.spot(name);
        return s instanceof Socket ? s : new Socket(this, name, { at: s });
      }
      const odd = !K.record(o) ? "this argument format" : Object.keys(o).find((k) => !OWN.includes(k));
      if (odd) throw new Error(who + " does not recognize " + odd + ". Use { at: position, facing: \"left\", size: [min, max], depth: insertionDepth, turn: [min, max] }");
      if (o.at === undefined) throw new Error(who + " requires at: a point [x, y, z] or a location like body.left");
      const at = K.spot(o.at, "above"), way = o.facing === undefined ? Array.isArray(o.at) ? Y : undefined : facing(o.facing, who);
      K.touch(this);
      this.spots = { ...this.spots, [name]: new Socket(this, name, { at, way, size: span(o.size, who, "size"), turn: span(o.turn, who, "turn"), depth: o.depth ?? 0, gap: o.gap ?? 0, by: o.by, note: o.note }) };
      return this;
    },
    connect(to, o = {}) {
      const s = to instanceof Socket ? to : to instanceof Spot ? new Socket(to.piece, "this location", { at: to }) : null;
      if (!s) throw new Error(K.say(this) + " connect requires a socket: wheel.connect(car.socket(\"frontLeft\"))");
      const odd = Object.keys(o).find((k) => !["by", "spin", "depth", "gap", "float", "through"].includes(k));
      if (odd) throw new Error(K.say(this) + " connect does not recognize " + odd + ". Options: by (insertion point on this part), spin (degrees around socket), depth, gap");
      const { size, turn, depth, gap, by } = s.how, spin = o.spin ?? 0, where = K.say(s.piece) + " socket " + s.name;
      if (turn && !(spin >= turn[0] && spin <= turn[1])) throw new Error(where + " allows rotation of " + turn.join(" … ") + " degrees, got " + spin);
      if (o.depth !== undefined && !(o.depth >= 0 && (!depth || o.depth <= depth))) throw new Error(where + " allows insertion up to " + depth + " m, got " + o.depth);
      K.tie(this, s.piece, { float: o.float, through: o.through, gap: 0 });
      this.wiring = { part: s.piece, name: to instanceof Socket ? s.name : "这一处" };
      return this.place((me) => {
        const plug = plugOf(me, o.by ?? by), out = s.find(me.parent), wide = V.mul(me.extent, me.size);
        if (size) {
          const across = Math.max(...[X, Y, Z].map((d, i) => (Math.abs(V.dot(d, plug.n)) > 0.7 ? 0 : wide[i])));
          if (across < size[0] - 1e-6 || across > size[1] + 1e-6) throw new Error(where + " requires a part measuring " + size.map((x) => +x.toFixed(4)).join(" … ") + " m, but " + K.say(me) + " measures " + across.toFixed(4) + " m. Resize the part; sockets do not scale it automatically");
        }
        const from = Fr.basis(plug.v, plug.n), onto = Fr.basis(V.turn(out.t[1], out.n, spin), neg(out.n));
        const m = [0, 1, 2].map((j) => onto.reduce((v, c, k) => V.add(v, V.mul(c, from[k][j])), [0, 0, 0]));
        const f = { m, t: [0, 0, 0], s: me.size, flip: me.flip };
        return { ...f, t: V.sub(V.add(out.p, V.mul(out.n, (o.gap ?? gap) - (o.depth ?? depth))), Fr.point(f, plug.p)) };
      }, "reposition");
    },
  });
  const plugOf = (me, by) => {
    const own = by === undefined ? me.spots?.plug : typeof by === "string" ? me.spots?.[by] : by instanceof Spot ? by : undefined;
    if (own instanceof Socket) {
      const a = own.find(me);
      return { p: a.p, n: a.n, v: a.t[1] };
    }
    if (own) {
      const a = own.find(me);
      return { p: a.p, n: V.norm(a.n), v: K.tangent(V.norm(a.n))[1] };
    }
    const w = by ?? "bottom", d = WORDS[w];
    if (!d) throw new Error(K.say(me) + " has no connector named " + w + ". Use a face like bottom or back, or first define .socket(\"" + w + "\", { at, facing })");
    return { p: V.add(me.mid, V.mul(d, me.sup(d) - V.dot(me.mid, d))), n: d, v: K.tangent(d)[1] };
  };
  K.Socket = Socket;
  K.socketsOf = (p) => Object.entries(p.spots ?? {}).filter(([, s]) => s instanceof Socket).map(([name, { how }]) => ({ name, size: how.size, turn: how.turn, depth: how.depth || undefined, note: how.note }));
})();

"use strict";
(() => {
  const { Piece } = K, P = Piece.prototype;
  const OPS = ["bend", "twist", "taper", "quads", "wrap", "fillet", "subdivide"], OPT = { bevel: "round", noise: "noise" };
  K.work.subdivide = { say: "subdivide", run: (id, s) => engine.call("mesh.subdivide", { id, ...s.how }) };
  P.subdivide = function (levels = 1, o = {}) {
    if (!Number.isInteger(levels) || levels < 1 || levels > 4) throw new Error(K.say(this) + " subdivide expects 1 to 4 passes. Each pass quadruples the face count");
    if (this.ids) throw new Error(K.say(this) + " is already built. Call subdivide before rendering or build()");
    K.hold(this);
    this.spec = { ...this.spec, steps: [...this.spec.steps, { op: "subdivide", n: 0, how: { levels, smooth: o.smooth ?? true } }] };
    K.touch(this);
    return this;
  };
  for (const op of OPS) {
    const run = P[op];
    P[op] = function (...args) {
      const done = run.apply(this, args), last = this.spec.steps.at(-1);
      if (last.op === op) this.spec = { ...this.spec, steps: [...this.spec.steps.slice(0, -1), { ...last, args }] };
      return done;
    };
  }
  P.bevel = function (r, where) {
    return this.round(r, where);
  };
  const steps = (p) => (p.kind === "csg" ? p.spec.steps : []);
  const kidsAt = (p, i) => steps(p).slice(0, i).reduce((s, x) => s + x.n, 1);
  const core = (p) => { while (p.spec?.chain || p.husk) p = p.kids[0]; return p; };
  const held = (p) => [...steps(p).map((s, i) => ({ name: s.op, value: s.args ?? s.round ?? s.chamfer, on: true, at: i })), ...(p.benched ?? []).map((b) => ({ name: b.step.op, value: b.step.args, on: false, bench: b }))];
  P.modifiers = function () {
    const c = core(this), l = Object.entries(OPT).filter(([, k]) => c.opts[k] !== undefined || c.rested?.[k] !== undefined).map(([name, k]) => ({ name, value: c.opts[k] ?? c.rested[k], on: c.rested?.[k] === undefined }));
    return [...l, ...held(this).map(({ name, value, on }) => ({ name, value, on }))];
  };
  const cut = (p, i) => {
    const l = steps(p), from = kidsAt(p, i), step = l[i], tools = p.kids.slice(from, from + step.n), rest = { steps: l.slice(i + 1), kids: p.kids.slice(from + step.n) };
    p.spec = { ...p.spec, steps: l.slice(0, i) };
    p.kids = p.kids.slice(0, from);
    return { step, tools, rest };
  };
  const join = (p, { steps: l, kids }) => {
    p.spec = { ...p.spec, steps: [...p.spec.steps, ...l] };
    p.kids.push(...kids);
  };
  const ready = (p) => {
    p.open("edit modifiers");
    K.touch(p);
  };
  const option = (p, name) => {
    const k = OPT[name], c = core(p), handle = {
      get on() { return c.rested?.[k] === undefined; },
      set(v, ...more) { ready(p); if (c.rested) delete c.rested[k]; p[k](v, ...more); return p; },
      disable() { ready(p); if (handle.on) { c.rested = { ...c.rested, [k]: c.opts[k] }; c.opts[k] = k === "round" ? 0 : undefined; } return p; },
      enable() { ready(p); if (!handle.on) { c.opts[k] = c.rested[k]; delete c.rested[k]; } return p; },
      remove() { ready(p); c.opts[k] = k === "round" ? 0 : undefined; if (c.rested) delete c.rested[k]; return p; },
    };
    return handle;
  };
  P.modifier = function (which) {
    const p = this, all = p.modifiers();
    if (OPT[which]) return option(p, which);
    const find = () => {
      const l = held(p), got = typeof which === "number" ? l.filter((x) => x.at === which) : l.filter((x) => x.name === which);
      if (!got.length) throw new Error(K.say(p) + " has no modifier named " + which + ". " + (all.length ? "Available: " + all.map((x) => x.name).join(", ") : "No bevel, bend, twist, taper, noise, subdivide, union or subtract applied yet"));
      return got.at(-1);
    };
    find();
    return {
      get on() { return find().on; },
      set(...args) {
        const x = find();
        if (!OPS.includes(x.name)) throw new Error(K.say(p) + " " + x.name + " is a Boolean operation. Resize the cutter with .inner(name).set({ … })");
        ready(p);
        if (!x.on) this.enable();
        const was = find().value ?? [], { rest } = cut(p, find().at), [a, ...more] = args, old = was[0];
        const turn = x.name === "bend" && typeof a === "number" && old && typeof old === "object" ? Object.fromEntries(Object.entries(old).map(([k, v]) => [k, v * a / Math.hypot(...Object.values(old))])) : a;
        p[x.name](turn, ...(more.length ? more : was.slice(1)));
        join(p, rest);
        return p;
      },
      disable() {
        const x = find();
        if (!x.on) return p;
        ready(p);
        const { step, tools, rest } = cut(p, x.at);
        join(p, rest);
        p.benched = [...(p.benched ?? []), { step, tools, at: x.at }];
        return p;
      },
      enable() {
        const x = find();
        if (x.on) return p;
        ready(p);
        const { step, tools, at } = x.bench, i = Math.min(at, steps(p).length), from = kidsAt(p, i), later = steps(p).slice(i), kids = p.kids.slice(from);
        p.benched = p.benched.filter((b) => b !== x.bench);
        p.spec = { ...p.spec, steps: steps(p).slice(0, i) };
        p.kids = p.kids.slice(0, from);
        join(p, { steps: [step, ...later], kids: [...tools, ...kids] });
        return p;
      },
      remove() {
        const x = find();
        ready(p);
        if (x.on) join(p, cut(p, x.at).rest);
        else p.benched = p.benched.filter((b) => b !== x.bench);
        return p;
      },
    };
  };
})();

"use strict";
(() => {
  const { V, Fr, X, Y, Z, Piece } = K;
  const neg = (v) => V.mul(v, -1), num = (x) => typeof x === "number" && Number.isFinite(x), cm = (x) => +(x * 100).toFixed(2) + " cm";
  API.proportional = (base, ratio, { min = -Infinity, max = Infinity, step } = {}) => {
    if (!num(base) || !num(ratio)) throw new Error("Use proportional(gift.width, 0.16, { min: 0.02 }) to derive a dimension from another");
    if (min > max) throw new Error("proportional min exceeds max");
    const v = API.clamp(base * ratio, min, max);
    return step > 0 ? Math.round(v / step) * step : v;
  };
  const free = (p, who) => {
    if (!(p instanceof Piece)) throw new Error(who + " requires a part");
    p.open("resize");
    return p;
  };
  API.fitInside = (p, box, { padding = 0, preserveRatio = true, align } = {}) => {
    free(p, "First argument to fitInside");
    const room = !(box instanceof Piece) && Array.isArray(box?.size) && typeof box.fit === "function";
    if (!room && !(box instanceof Piece)) throw new Error("fitInside expects a part or a space returned by scene.between as its second argument");
    if (!(padding >= 0)) throw new Error("fitInside padding must be nonnegative (meters)");
    const inner = (room ? box.size : [box.width, box.height, box.depth]).map((x) => x - 2 * padding), own = [p.width, p.height, p.depth];
    const short = inner.findIndex((x) => !(x > 0));
    if (short >= 0) throw new Error("fitInside: no remaining " + ["width", "height", "depth"][short] + " after padding. Reduce padding");
    const k = own.map((x, i) => (x > 1e-9 ? inner[i] / x : 1));
    if (preserveRatio) p.grow(Math.min(...k));
    else p.grow(k);
    return room ? box.fit(p, { gap: padding }) : p.inside(box, align ?? {});
  };
  const MODES = ["equalGap", "equalCenter", "ends"];
  API.distribute = (list, { between, mode = "equalGap", margin = 0 } = {}) => {
    const l = K.flat(list);
    if (!l.length || l.some((p) => !(p instanceof Piece))) throw new Error("distribute expects a list of parts first");
    if (!Array.isArray(between) || between.length !== 2) throw new Error("Use distribute([a, b, c], { between: [leftWall.right, rightWall.left] })");
    if (!MODES.includes(mode)) throw new Error("distribute mode must be one of " + MODES.join(", "));
    const [a, b] = between.map((x) => K.spot(x, "mid0"));
    const plan = (space) => {
      const p = a.find(space).p, q = b.find(space).p, d = V.sub(q, p), long = V.len(d);
      if (!(long > 1e-6)) throw new Error("distribute endpoints coincide");
      const way = V.mul(d, 1 / long), wide = l.map((x) => { const e = Fr.dirBack({ ...Fr.ID, flip: x.flip }, way); return (x.sup(e) + x.sup(neg(e))) * x.size; });
      const sum = wide.reduce((s, x) => s + x, 0), left = long - sum - 2 * margin, n = l.length;
      if (left < -1e-6) throw new Error("distribute cannot fit total width " + cm(sum) + (margin ? " with end margins of " + cm(margin) : "") + " each into a span of " + cm(long));
      const gap = mode === "ends" ? (n > 1 ? left / (n - 1) : 0) : left / (n + 1);
      let at = margin + (mode === "ends" ? (n > 1 ? 0 : left / 2) : gap);
      return { p, way, spots: wide.map((w, i) => {
        if (mode === "equalCenter") return margin + (long - 2 * margin) * (i + 0.5) / n;
        const c = at + w / 2;
        at += w + gap;
        return c;
      }) };
    };
    l.forEach((p, i) => {
      p.open("distribute");
      const loose = !p.how;
      K.touch(p.parent);
      p.nudges.push((f) => {
        const { p: from, way, spots } = plan(p.parent), mid = Fr.point(f, p.mid), off = V.sub(from, mid);
        const along = V.mul(way, V.dot(off, way) + spots[i]), side = loose ? V.flat([off[0], 0, off[2]], way) : [0, 0, 0];
        return { ...f, t: V.add(V.add(f.t, along), side) };
      });
    });
    return list;
  };
})();

"use strict";
(() => {
  const { V, Y, Piece } = K;
  const size = (l) => Math.max(...l) - Math.min(...l);
  const volume = (pos, tris) => tris.reduce((s, [a, b, c]) => s + V.dot(pos[a], V.cross(pos[b], pos[c])), 0) / 6;
  const outward = (pos, tris) => (volume(pos, tris) < 0 ? tris.map(([a, b, c]) => [a, c, b]) : tris);
  const welded = (pos, tris, near) => {
    const at = new Map(), out = [], map = pos.map((p) => {
      const k = p.map((x) => Math.round(x / near)).join(",");
      if (!at.has(k)) at.set(k, out.push(p) - 1);
      return at.get(k);
    });
    return { pos: out, tris: tris.map((t) => t.map((i) => map[i])).filter(([a, b, c]) => a !== b && b !== c && a !== c) };
  };
  const spun = API.lathe;
  const waved = (name, p, w, o) => {
    if (!(Number.isInteger(w.count) && w.count > 0)) throw new Error("lathe “" + name + "” wave.count must be a positive integer (waves per revolution)");
    const whole = p.spec.profile, profile = K.rings.run(p, whole).map((i) => whole[i]), most = Math.max(...profile.map((q) => q[0])), tall = size(profile.map((q) => q[1])) || 1, low = Math.min(...profile.map((q) => q[1])), step = most / 14;
    const rows = profile.flatMap((q, i) => {
      const n = profile[i + 1];
      if (!n) return [q];
      const k = Math.max(1, Math.min(24, Math.ceil(Math.hypot(n[0] - q[0], n[1] - q[1]) / step)));
      return Array.from({ length: k }, (_, j) => [API.lerp(q[0], n[0], j / k), API.lerp(q[1], n[1], j / k)]);
    });
    const n = Math.max(48, w.count * (K.detail > 1 ? 8 : 12)), pos = [], tris = [], ids = rows.map(([r, h]) => {
      if (r < 1e-9) return [pos.push([0, h, 0]) - 1];
      const k = (r / most) ** 2;
      return Array.from({ length: n }, (_, i) => {
        const a = 360 * i / n, c = API.cosd(w.count * (a - (w.phase ?? 0) - (w.twist ?? 0) * (h - low) / tall)), d = r + (w.radius ?? 0) * c * k;
        return pos.push([d * API.sind(a), h - (w.height ?? 0) * c * k, d * API.cosd(a)]) - 1;
      });
    });
    ids.slice(1).forEach((b, j) => {
      const a = ids[j];
      for (let i = 0; i < n; i++) {
        const k = (i + 1) % n;
        if (a.length > 1) tris.push([a[i], a[k], b[b.length > 1 ? i : 0]]);
        if (b.length > 1) tris.push([b[i], a[a.length > 1 ? k : 0], b[k]]);
      }
    });
    const { wave, curve, segs, ...more } = o, q = API.solid(name, { pos, tris: outward(pos, tris) }, more);
    q.born = p.born;
    q.born.args = [q.born.args[0], { ...q.born.args[1], wave }];
    return q;
  };
  API.lathe = (name, profile, o = {}) => {
    const { wave, smooth, ...rest } = o;
    if (smooth !== undefined) {
      if (rest.curve !== undefined && rest.curve !== smooth) throw new Error("lathe smooth and curve are aliases. Specify only one");
      rest.curve = smooth;
      o = { ...rest, wave };
    }
    const p = spun(name, profile, rest);
    if (!wave) return p;
    K.all.splice(K.all.indexOf(p), 1);
    return waved(name, p, wave, o);
  };

  const DOTS = 5000;
  API.surface = (...args) => {
    const name = typeof args[0] === "string" ? args.shift() : "surface", { fn, u = 48, v = 24, closeU = false, closeV = false, cap = false, thick, ...more } = args[0] ?? {}, who = "surface “" + name + "”";
    if (typeof fn !== "function") throw new Error(who + " requires fn: (u, v) => [x, y, z] with u and v from 0 to 1");
    if (![u, v].every((x) => Number.isInteger(x) && x >= 2) || u * v > DOTS * 40) throw new Error(who + " u and v must be integer grid counts of at least 2, with product at most 200000");
    const cols = closeU ? u : u + 1, rows = closeV ? v : v + 1, pos = [];
    for (let j = 0; j < rows; j++) for (let i = 0; i < cols; i++) {
      const p = fn(i / u, j / v);
      if (!Array.isArray(p) || p.length !== 3 || !p.every(Number.isFinite)) throw new Error(who + " fn(" + (i / u).toFixed(3) + ", " + (j / v).toFixed(3) + ") must return [x, y, z], got " + K.lit(p));
      pos.push(p);
    }
    const at = (i, j) => (j % rows) * cols + i % cols, tris = [];
    for (let j = 0; j < v; j++) for (let i = 0; i < u; i++) tris.push([at(i, j), at(i + 1, j), at(i, j + 1)], [at(i, j + 1), at(i + 1, j), at(i + 1, j + 1)]);
    if (cap) {
      if (!closeU) throw new Error(who + " cap closes the two v ends. Set closeU: true to form a loop first");
      for (const [j, turn] of [[0, 1], [v, 0]]) {
        const ring = Array.from({ length: u }, (_, i) => at(i, j)), c = V.mul(ring.reduce((s, i) => V.add(s, pos[i]), [0, 0, 0]), 1 / u), k = pos.push(c) - 1;
        ring.forEach((a, i) => { const b = ring[(i + 1) % u]; tris.push(turn ? [k, b, a] : [k, a, b]); });
      }
    }
    const far = Math.max(...[0, 1, 2].map((k) => pos.reduce((m, p) => Math.max(m, p[k]), -Infinity) - pos.reduce((m, p) => Math.min(m, p[k]), Infinity)));
    let mesh = welded(pos, tris, Math.max(far * 1e-7, 1e-9));
    const shut = cap || closeU && closeV, wide = thick !== undefined && !shut;
    if (wide) mesh = shelled(mesh, thick, who);
    if (shut || wide) mesh.tris = outward(mesh.pos, mesh.tris);
    const p = API.solid(name, mesh, { crease: 40, ...more });
    if (!shut && !wide) p.redo = [...p.redo.slice(0, 2), true];
    return p;
  };
  const shelled = ({ pos, tris }, thick, who) => {
    if (!(thick > 0)) throw new Error(who + " thick must be positive (meters)");
    const nrm = pos.map(() => [0, 0, 0]), edges = new Map(), n = pos.length;
    for (const t of tris) {
      const k = V.cross(V.sub(pos[t[1]], pos[t[0]]), V.sub(pos[t[2]], pos[t[0]]));
      t.forEach((i, j) => { nrm[i] = V.add(nrm[i], k); edges.set(i + "," + t[(j + 1) % 3], [i, t[(j + 1) % 3]]); });
    }
    const rim = [...edges.values()].filter(([a, b]) => !edges.has(b + "," + a));
    return { pos: [...pos, ...pos.map((p, i) => V.sub(p, V.mul(V.norm(nrm[i]), thick)))], tris: [...tris, ...tris.map(([a, b, c]) => [a + n, c + n, b + n]), ...rim.flatMap(([a, b]) => [[a, a + n, b], [b, a + n, b + n]])] };
  };

  const arc = (cx, cy, r, from, to, n = 10) => Array.from({ length: n + 1 }, (_, i) => { const a = from + (to - from) * i / n; return [cx + r * API.cosd(a), cy + r * API.sind(a)]; });
  const FORMS = {
    chamfer: () => [[0, 0], [1, 0], [1, 0.45], [0.45, 1], [0, 1]],
    step: () => [[0, 0], [1, 0], [1, 0.34], [0.66, 0.34], [0.66, 0.67], [0.33, 0.67], [0.33, 1], [0, 1]],
    ovolo: () => [[0, 0], [1, 0], [1, 0.12], ...arc(0.12, 0.12, 0.76, 0, 90), [0.12, 1], [0, 1]],
    cove: () => [[0, 0], [1, 0], [1, 0.14], ...arc(1, 1, 0.86, 270, 180), [0.14, 1], [0, 1]],
    fillet: () => [[0, 0], [1, 0], ...arc(1, 1, 1, 270, 180), [0, 1]],
    bullnose: () => [[0, 0], ...arc(0.5, 0.5, 0.5, -90, 90, 16), [0, 1]],
    bead: () => [[0, 0], [1, 0], [1, 0.2], ...arc(0.55, 0.55, 0.35, -90, 180, 18), [0.2, 1], [0, 1]],
    astragal: () => [[0, 0], [0.62, 0], [0.62, 0.16], ...arc(0.62, 0.5, 0.34, -90, 90, 14), [0.62, 1], [0, 1]],
    scotia: () => [[0, 0], [1, 0], [1, 0.12], ...arc(1, 0.52, 0.4, 270, 180, 8), ...arc(0.9, 0.52, 0.3, 180, 100, 6), [0.6, 0.9], [0.6, 1], [0, 1]],
    ogee: () => [[0, 0], [1, 0], [1, 0.1], ...arc(0.55, 0.1, 0.4, 0, 90, 9), ...arc(0.55, 0.9, 0.4, 270, 180, 9), [0.15, 1], [0, 1]],
  };
  const clean = (l) => l.filter((p, i) => { const q = l[(i + 1) % l.length]; return Math.hypot(p[0] - q[0], p[1] - q[1]) > 1e-6; });
  API.profile = (form, s = 1) => {
    if (!FORMS[form]) throw new Error("Unknown profile " + form + ". Options: " + Object.keys(FORMS).join(", "));
    const [w, h] = Array.isArray(s) ? s : [s, s];
    if (!(w > 0 && h > 0)) throw new Error("profile size must be an edge length in meters or [width, height]");
    return clean(FORMS[form]()).map(([x, y]) => [x * w, y * h]);
  };
  API.sweep = (...args) => {
    const name = typeof args[0] === "string" ? args.shift() : "sweep", o = args.length > 1 ? { path: args[0], ...args[1] } : args[0] ?? {}, { path: way, profile: form = "ogee", size: s, loop, ...more } = o, who = "sweep “" + name + "”", path = typeof way === "function" ? way() : way;
    const ring = K.isContour(path), l = Array.isArray(path) ? path : path?.points;
    if (!Array.isArray(l) || l.length < 2) throw new Error(who + " path requires points, door.outline(\"front\") or .edge(\"front\")");
    const pts = l.map((p) => (p instanceof K.Spot || p instanceof K.Point ? K.glance(() => p.find(null).p) : p?.point ?? p)), same = pts.length > 3 && V.len(V.sub(pts[0], pts.at(-1))) < 1e-6;
    let section = typeof form === "string" ? API.profile(form, s ?? 0.02) : form;
    if (typeof form !== "string" && s !== undefined) {
      const flat = form.map((d) => (Array.isArray(d) ? d : d.at)), [w, h] = [0, 1].map((k) => size(flat.map((d) => d[k]))), k = Array.isArray(s) ? [s[0] / w, s[1] / h] : [s / Math.max(w, h), s / Math.max(w, h)];
      section = form.map((d) => (Array.isArray(d) ? [d[0] * k[0], d[1] * k[1]] : { ...d, at: [d.at[0] * k[0], d.at[1] * k[1]], round: d.round && d.round * Math.min(...k) }));
    }
    return API.tube(name, same ? pts.slice(0, -1) : pts, { ...more, section, loop: loop ?? (ring || same) });
  };
  const plainRim = (p, side) => {
    const q = K.core(p), d = K.WORDS[side], k = d.findIndex(Boolean), s = d[k];
    if (q !== p && (q.how || p.spec.steps?.length) || p.stretch.some((x) => x !== 1)) return null;
    if (q.kind === "box") {
      const h = q.spec.size.map((x) => x / 2), [u, v] = K.tangent(d), at = (a, b) => [0, 1, 2].map((i) => (i === k ? s * h[i] : (u[i] * a + v[i] * b) * h[i]));
      return [at(1, -1), at(1, 1), at(-1, 1), at(-1, -1)];
    }
    if (q.kind === "extrude" && k === 2) return q.spec.outline.map(([x, y]) => [x, y, s * q.spec.depth / 2]);
    if (q.kind === "cylinder" && k === 1) { const r = s > 0 ? q.spec.r_top : q.spec.r; return r > 0 ? Array.from({ length: 64 }, (_, i) => [r * API.sind(i * 5.625), s * q.spec.h / 2, r * API.cosd(i * 5.625)]) : null; }
    return null;
  };
  const rimOf = (p, side = "front") => {
    if (!K.WORDS[side]) throw new Error(K.say(p) + " outline requires a face: front, back, left, right, top or bottom");
    const l = plainRim(p, side);
    if (!l) return p.edge(side).offset(0);
    const f = K.glance(() => p.world()), pts = l.map((p) => K.Fr.point(f, p)), n = V.norm(K.Fr.dir(f, K.WORDS[side]));
    const area = pts.reduce((a, p, i) => V.add(a, V.cross(p, pts[(i + 1) % pts.length])), [0, 0, 0]);
    return K.contour(V.dot(area, n) < 0 ? pts.reverse() : pts);
  };
  Object.defineProperty(Piece.prototype, "outline", { get() { return (side) => rimOf(this, side); } });

  const stitch = (a, b) => {
    const out = [], n = a.length, m = b.length;
    let i = 0, j = 0;
    while (i < n || j < m) {
      if (j >= m || i < n && (i + 1) / n <= (j + 1) / m) out.push([a[i % n], a[(i + 1) % n], b[j % m]]), i++;
      else out.push([a[i % n], b[(j + 1) % m], b[j % m]]), j++;
    }
    return out;
  };
  const circle = (n, r, y, turn = 0) => Array.from({ length: n }, (_, i) => [r * API.sind((i + turn) * 360 / n), y, r * API.cosd((i + turn) * 360 / n)]);
  const block = (x, z, c, y) => [[x - c, z], [x, z - c], [x, -z + c], [x - c, -z], [-x + c, -z], [-x, -z + c], [-x, z - c], [-x + c, z]].map(([a, b]) => [a, y, b]);
  const CUTS = {
    brilliant: () => [[[0, 0.33, 0]], circle(8, 0.55, 0.33), circle(8, 0.8, 0.2, 0.5), circle(16, 1, 0.03), circle(16, 1, -0.03), circle(8, 0.52, -0.46, 0.5), [[0, -0.86, 0]]],
    rose: () => [[[0, 0.62, 0]], circle(6, 0.5, 0.45), circle(12, 0.86, 0.2), circle(12, 1, 0), [[0, 0, 0]]],
    emerald: () => [[[0, 0.28, 0]], block(0.52, 0.8, 0.14, 0.28), block(0.62, 0.92, 0.17, 0.17), block(0.7, 1, 0.2, 0.03), block(0.7, 1, 0.2, -0.03), block(0.5, 0.78, 0.15, -0.28), block(0.2, 0.5, 0.06, -0.52), [[0, -0.6, 0]]],
    princess: () => [[[0, 0.26, 0]], block(0.6, 0.6, 0.02, 0.26), block(0.92, 0.92, 0.02, 0.04), block(0.92, 0.92, 0.02, -0.04), block(0.45, 0.45, 0.02, -0.5), [[0, -0.92, 0]]],
  };
  API.gem = (...args) => {
    const name = typeof args[0] === "string" ? args.shift() : "gem", { radius, cut = "brilliant", color, ...more } = args[0] ?? {};
    if (!CUTS[cut]) throw new Error("gem cut must be one of " + Object.keys(CUTS).join(", "));
    if (!(radius > 0)) throw new Error("gem “" + name + "” requires radius at the girdle (meters)");
    const pos = [], rings = CUTS[cut]().map((l) => l.map((p) => pos.push(V.mul(p, radius)) - 1)), tris = [];
    rings.slice(1).forEach((b, i) => {
      const a = rings[i];
      if (a.length === 1) b.forEach((x, j) => tris.push([a[0], x, b[(j + 1) % b.length]]));
      else if (b.length === 1) a.forEach((x, j) => tris.push([x, b[0], a[(j + 1) % a.length]]));
      else tris.push(...stitch(b, a));
    });
    return API.solid(name, { pos, tris: facing(pos, tris) }, { crease: 1, mat: API.mat.gem({ ...(color ? { color } : {}) }), ...more });
  };
  const facing = (pos, tris) => tris.map(([a, b, c]) => { const n = V.cross(V.sub(pos[b], pos[a]), V.sub(pos[c], pos[a])), m = V.mul(V.add(V.add(pos[a], pos[b]), pos[c]), 1 / 3); return V.dot(n, m) < 0 ? [a, c, b] : [a, b, c]; });
  K.weld = welded;
  K.outward = outward;
  K.upright = Y;
})();

"use strict";
(() => {
  const { V, Piece } = K;
  const OWN = ["path", "turns", "from", "to", "start", "wave", "waves", "count", "spacing", "offset", "avoid", "clear", "dense", "edge"];
  const turned = (a) => ((a % 360) + 360) % 360;
  const track = (p, o, who) => {
    const { path = "spiral", turns = 3, from = path === "ring" ? 0.5 : 0.12, to = 0.92, start = 0, wave = 0, waves = 0 } = o;
    if (Array.isArray(path) || path === "edge") {
      const l = path === "edge" ? p.outline(o.edge ?? "top").rim : path.map((q) => (q instanceof K.Spot || q instanceof K.Point ? K.glance(() => q.find(null).p) : q?.point ?? q));
      if (l.length < 2) throw new Error(who + " path requires at least two points");
      const closed = V.len(V.sub(l[0], l.at(-1))) < 1e-6, cut = [0];
      for (let i = 1; i < l.length; i++) cut.push(cut[i - 1] + V.len(V.sub(l[i], l[i - 1])));
      const at = (t) => {
        const s = t * cut.at(-1);
        let i = 1;
        while (i < cut.length - 1 && cut[i] < s) i++;
        return V.mix(l[i - 1], l[i], API.clamp((s - cut[i - 1]) / Math.max(1e-12, cut[i] - cut[i - 1]), 0, 1));
      };
      return { closed, n: API.clamp(l.length * 4, 64, 1200), find: (ts) => p.closestPoint(ts.map(at)) };
    }
    if (path !== "spiral" && path !== "ring") throw new Error(who + " path must be spiral, ring, edge or a list of points");
    for (const [k, v] of [["from", from], ["to", to]]) if (!(v >= 0 && v <= 1)) throw new Error(who + " " + k + " must be a fraction of the height from bottom to top (0 to 1)");
    const tall = K.glance(() => p.extent[1] * p.world().s), ring = path === "ring", all = ring ? 1 : turns;
    if (!(all > 0 && all <= 400)) throw new Error(who + " turns must be positive (total revolutions)");
    const spot = (t) => ({ height: tall * API.clamp((ring ? from : API.lerp(from, to, t)) + wave * API.cosd(360 * waves * (ring ? t : t * turns)), 0.002, 0.998), azimuth: start + 360 * all * t });
    return { closed: ring, n: API.clamp(Math.round(all * (waves ? Math.max(72, waves * 14) : 72)), 72, 2400), find: (ts) => p.surface(ts.map(spot)), azimuth: (t) => turned(start + 360 * all * t) };
  };
  const away = (list, pts, clear) => {
    if (!list.length) return pts.map(() => false);
    const all = list.map((q) => q.closestPoint(pts));
    return pts.map((_, i) => all.some((l) => l[i] && l[i].distance < clear));
  };
  K.alongPath = (p, o, who) => {
    const { count, spacing, offset = 0, dense = 0, clear = 0.02 } = o, way = track(p, o, who), n = way.n;
    if ((count === undefined) === (spacing === undefined)) throw new Error(who + " requires either count (instances) or spacing (meters), not both");
    if (count !== undefined && !(Number.isInteger(count) && count >= 0)) throw new Error(who + " count must be an integer");
    if (spacing !== undefined && !(spacing > 0)) throw new Error(who + " spacing must be positive (meters)");
    const avoid = K.flat(o.avoid).map((x) => (typeof x === "string" ? API.scene.get(x) : x));
    const ts = Array.from({ length: n + 1 }, (_, i) => i / n), hits = way.find(ts), have = hits.filter(Boolean).length;
    if (have < hits.length * 0.6) throw new Error(who + ": " + Math.round((1 - have / hits.length) * 100) + "% of the path misses the surface of " + K.say(p) + ". " + (K.missed?.() ?? "Change from, to or path"));
    const shut = away(avoid, hits.map((h) => h?.point ?? [1e9, 0, 0]), clear), sum = [0], bend = [];
    let long = 0;
    for (let i = 1; i <= n; i++) {
      const [a, b] = [hits[i - 1], hits[i]], open = a && b && !shut[i - 1] && !shut[i], d = open ? V.len(V.sub(b.point, a.point)) : 0;
      bend.push(open && d > 1e-9 ? Math.acos(API.clamp(V.dot(a.normal, b.normal), -1, 1)) / d : 0);
      long += d;
      sum.push(d);
    }
    if (!(long > 0)) throw new Error(who + ": avoid blocks the entire path. Reduce clear or change the path");
    const mean = bend.reduce((s, x) => s + x, 0) / Math.max(1, bend.filter((x) => x > 0).length) || 1;
    for (let i = 1; i <= n; i++) sum[i] = sum[i - 1] + sum[i] * (1 + Math.max(0, dense) * Math.min(4, bend[i - 1] / mean));
    const total = sum[n], many = count ?? Math.max(1, Math.round(long / spacing) + (way.closed ? 0 : 1));
    const seek = (s) => {
      let lo = 1, hi = n;
      while (lo < hi) { const m = (lo + hi) >> 1; if (sum[m] < s) lo = m + 1; else hi = m; }
      const w = sum[lo] - sum[lo - 1];
      return (lo - 1 + (w > 0 ? (s - sum[lo - 1]) / w : 0)) / n;
    };
    const at = Array.from({ length: many }, (_, i) => seek(total * (way.closed ? i / many : many === 1 ? 0.5 : i / (many - 1))));
    const big = K.glance(() => p.world().s), got = way.find(at), next = way.find(at.map((t) => (way.closed ? (t + 1e-3) % 1 : Math.min(1, t + 1e-3)))), prev = way.find(at.map((t) => (way.closed ? (t + 1 - 1e-3) % 1 : Math.max(0, t - 1e-3))));
    return at.map((t, i) => {
      const h = got[i];
      if (!h) return null;
      const point = V.add(h.point, V.mul(h.normal, offset)), dir = next[i] && prev[i] ? V.sub(next[i].point, prev[i].point) : [0, 0, 0], out = { point, normal: h.normal, tangent: V.norm(V.flat(dir, h.normal), K.tangent(h.normal)[0]), azimuth: way.azimuth?.(t) ?? 0, t, index: i, piece: h.piece };
      return Object.defineProperty(out, "of", { value: h.of && { piece: p, p: V.add(h.of.p, V.mul(h.of.n, offset / big)), n: h.of.n } });
    }).filter(Boolean);
  };
  API.along = (p, o, fn) => {
    if (!(p instanceof Piece)) throw new Error("Use along(tree, { path: \"spiral\", turns: 4, count: 80, offset: 0.02 }, (at, i) => ball({ radius: 0.02 }).center(at))");
    const who = "along " + K.say(p);
    if (typeof fn !== "function") throw new Error(who + " expects a function as its third argument: (at, i) => part. at contains point, normal, tangent and azimuth");
    const odd = Object.keys(o ?? {}).find((k) => !OWN.includes(k));
    if (odd) throw new Error(who + " does not recognize " + odd + ". Options: " + OWN.join(", "));
    return K.made("along", K.alongPath(p, o ?? {}, who).map((at, i) => fn(at, i)));
  };
})();

"use strict";
(() => {
  const { Piece } = K;
  const hex = (l) => "#" + l.map((x) => API.clamp(Math.round(x), 0, 255).toString(16).padStart(2, "0")).join("");
  const read = (c) => [1, 3, 5].map((i) => parseInt(c.slice(i, i + 2), 16));
  const blend = (a, b, k) => hex(read(a).map((x, i) => API.lerp(x, read(b)[i], k)));
  K.kelvin = (t) => {
    if (!(t >= 1000 && t <= 20000)) throw new Error("Color temperature must be 1000 to 20000 K: candlelight 1900, warm lamp 2700, daylight 5500, overcast 7500");
    const k = t / 100, r = k <= 66 ? 255 : 329.7 * (k - 60) ** -0.1332, g = k <= 66 ? 99.47 * Math.log(k) - 161.12 : 288.12 * (k - 60) ** -0.0755, b = k >= 66 ? 255 : k <= 19 ? 0 : 138.52 * Math.log(k - 10) - 305.04;
    return hex([r, g, b]);
  };
  const METALS = { gold: "#f5bd4f", silver: "#dcdcda", brass: "#c79a45", copper: "#c4754f", steel: "#b3b6b9", chrome: "#d5d9dd" };
  const metallic = (name) => ({ color = METALS[name], finish = name === "steel" ? "satin" : "polished", rough } = {}) => {
    if (finish === "brushed") return API.metal({ color }).cut().polish(0.55).brush(0.75);
    if (finish === "aged") return API.metal({ color }).cut().polish(0.35).tarnish(0.55);
    if (finish !== "polished" && finish !== "satin") throw new Error("mat." + name + " finish must be polished, satin, brushed or aged");
    return { name, color, metal: 1, rough: rough ?? (finish === "satin" ? 0.36 : name === "chrome" ? 0.05 : 0.16), coat: finish === "satin" ? 0 : 0.15 };
  };
  const cloth = (kind, rough, metal, usual) => ({ color = usual } = {}) => ({ kind, name: kind + " " + color, color, metal, rough, aniso: 0.9, sheen: 0.04 });
  const KINDS = {
    ...Object.fromEntries(Object.keys(METALS).map((k) => [k, metallic(k)])),
    satin: cloth("satin", 0.33, 0.55, "#d8c3a0"),
    silk: cloth("silk", 0.42, 0.4, "#e4d6c6"),
    velvet: ({ color = "#7a1428" } = {}) => ({ name: "velvet " + color, color: blend(color, "#000000", 0.72), rough: 1, sheen: blend(color, "#ffffff", 0.12) }),
    glass: ({ color = "#f4fbff", rough = 0.02 } = {}) => ({ name: "glass", color, clear: 1, ior: 1.5, rough }),
    frostedGlass: ({ color = "#eef5f7", rough = 0.42 } = {}) => ({ name: "frostedGlass", color, clear: 0.94, ior: 1.47, rough }),
    ceramic: ({ color = "#f1ece2", glaze = 0.8 } = {}) => ({ name: "ceramic", color, rough: +API.lerp(0.78, 0.3, glaze).toFixed(3), coat: +(glaze * 0.95).toFixed(3), coat_rough: +API.lerp(0.3, 0.04, glaze).toFixed(3) }),
    pearl: ({ color = "#efe8ea", rough = 0.3 } = {}) => ({ name: "pearl", color, metal: 0.45, rough, coat: 1, coat_rough: 0.04, sheen: blend("#8fa4e8", color, 0.35) }),
    gem: ({ color = "#eef6ff" } = {}) => ({ name: "gem", color, clear: 1, ior: 2.35, rough: 0 }),
    emissive: ({ temperature = 2700, power = 4, color } = {}) => { const c = color ?? K.kelvin(temperature); return { name: "emissive", color: blend(c, "#ffffff", 0.5), rough: 0.4, glow: { color: c, power } }; },
    plastic: ({ color = "#d94b3a", rough = 0.36 } = {}) => ({ name: "plastic", color, rough, coat: 0.12 }),
    rubber: ({ color = "#232426", rough = 0.88 } = {}) => ({ name: "rubber", color, rough, sheen: 0.06 }),
  };
  const HOW = ["color", "finish", "glaze", "rough", "temperature", "power", "weave", "alpha"];
  API.mat = Object.freeze(Object.fromEntries(Object.entries(KINDS).map(([k, make]) => [k, (o = {}) => {
    const odd = !K.isPlain(o) ? "this argument format" : Object.keys(o).find((x) => !HOW.includes(x));
    if (odd) throw new Error("mat." + k + " does not recognize " + odd + ". Use mat." + k + "({ color: \"#c9a56a\" }). Other options: " + HOW.slice(1).join(", "));
    const made = make(o);
    return o.alpha === undefined || K.stockOf(made) ? made : { ...made, alpha: o.alpha };
  }])));

  const sway = (seed, id, k) => API.rand(seed * 7919 + (typeof id === "number" ? id : parseInt(K.short(id).slice(0, 5), 36) % 99991) * 31.7 + k * 911) * 2 - 1;
  API.variation = ({ seed = 1, scale = 0, rotation = 0, position = 0, color = 0, roughness = 0 } = {}) => {
    if (![scale, rotation, position, color, roughness].every((x) => Number.isFinite(x) && x >= 0) || color >= 1 || roughness >= 1 || scale >= 1) throw new Error("variation scale, color and roughness must be between 0 and 1; rotation is in degrees and position in meters");
    return (list) => {
      K.flat(list).forEach((p, i) => {
        if (!(p instanceof Piece)) throw new Error("Pass a list of parts after variation({ … }): variation({ scale: 0.04 })(balls)");
        const id = p.key ?? i, r = (k) => sway(seed, id, k);
        if (scale) p.grow(1 + scale * r(1));
        if (rotation || position) {
          p.open("apply variation");
          K.touch(p.parent);
          p.nudges.push((f) => {
            const c = K.Fr.point(f, p.mid), turned = [[1, 0, 0], [0, 1, 0], [0, 0, 1]].reduce((m, a, j) => m.map((v) => K.V.turn(v, a, rotation * r(2 + j) * (j === 1 ? 1 : 0.5))), f.m), g = { ...f, m: turned };
            return { ...g, t: K.V.add(K.V.add(f.t, K.V.sub(c, K.Fr.point(g, p.mid))), [5, 6, 7].map((k) => position * r(k))) };
          });
        }
        if ((color || roughness) && K.specOf(K.wornBy(p)?.mat)) p.adjust({ each: { ...(color && { color }), ...(roughness && { rough: roughness }) } });
      });
      return list;
    };
  };
  const over = (p, layer) => {
    const leaves = p.kind === "group" ? K.leavesOf(p).filter((q) => !q.hidden) : [p];
    for (const q of leaves) {
      const spec = K.wornBy(q) == null ? {} : K.specOf(K.wornBy(q).mat);
      if (!spec) throw new Error(K.say(q) + " uses stock. Apply weathering as a finish: .cut().wear(), .tarnish() or .rain() (help kit stock)");
      q.adjust({ on: [...[].concat(spec.on ?? []), layer] });
    }
    return p;
  };
  const part = (v, who) => { if (!(v >= 0 && v <= 1)) throw new Error(who + " amount must be between 0 and 1"); return v; };
  const AGE = {
    wear({ amount = 0.3, color = "#d9d2c4", width = 4 } = {}) { return { edge: width, amount: part(amount, "wear"), color, mix: 0.75, rough: 0.55 }; },
    dust({ amount = 0.35, color = "#b8ae9c", slope = 42 } = {}) { return { top: slope, noise: 60, color, mix: part(amount, "dust"), rough: 0.96 }; },
    fade({ direction = "top", color = "#efe6d6", reach = 0.3, amount = 0.45 } = {}) { return direction === "bottom" ? { foot: reach * 1000, color, mix: part(amount, "fade") } : { top: 80, color, mix: part(amount, "fade") }; },
  };
  for (const [k, make] of Object.entries(AGE)) {
    Piece.prototype[k] = function (o) { return over(this, make(o)); };
    API[k] = (list, o) => { K.flat(list).forEach((p) => p[k](o)); return list; };
  }

  API.theme = (themes, pick) => {
    if (!K.isPlain(themes) || !Object.keys(themes).length) throw new Error("Use theme({ classic: { primary: \"#086755\", accent: \"#ffc468\" }, nordic: { … } }) to return the selected theme. Compare with livwerk vary <script> theme=classic,nordic");
    const sets = Object.values(themes).every(K.isPlain) && !Object.values(themes).some((v) => K.skin(v)), names = Object.keys(themes);
    if (!sets) return { name: "theme", ...API.params(Object.fromEntries(Object.entries(themes).map(([k, value]) => [k, { value }]))) };
    const all = new Set(names.flatMap((n) => Object.keys(themes[n])));
    for (const n of names) for (const k of all) if (themes[n][k] === undefined) throw new Error("theme " + n + " is missing " + k + ". All themes need the same keys");
    const { theme: name } = API.params({ theme: { value: pick ?? names[0], of: names, note: "配色方案" } });
    return { name, ...themes[name] };
  };
})();

"use strict";
(() => {
  const { V, Fr, Piece, Spot } = K;
  const poly = (n, r) => Array.from({ length: n }, (_, i) => { const k = r(i); return [k * API.sind(360 * i / n), k * API.cosd(360 * i / n)]; });
  const MOTIF = {
    star: () => poly(10, (i) => (i % 2 ? 0.42 : 1)),
    dot: () => poly(20, () => 1),
    diamond: () => [[0, 1], [0.62, 0], [0, -1], [-0.62, 0]],
    cross: () => [[0.3, 1], [0.3, 0.3], [1, 0.3], [1, -0.3], [0.3, -0.3], [0.3, -1], [-0.3, -1], [-0.3, -0.3], [-1, -0.3], [-1, 0.3], [-0.3, 0.3], [-0.3, 1]],
    snow: () => poly(24, (i) => (i % 4 === 0 ? 1 : i % 4 === 2 ? 0.52 : 0.3)),
    leaf: () => Array.from({ length: 20 }, (_, i) => { const t = i / 20 * 360; return [0.46 * API.sind(t) * (1 - 0.25 * API.cosd(t)), API.cosd(t)]; }),
    heart: () => Array.from({ length: 28 }, (_, i) => { const t = 360 * i / 28; return [API.sind(t) ** 3 * 0.96, (13 * API.cosd(t) - 5 * API.cosd(2 * t) - 2 * API.cosd(3 * t) - API.cosd(4 * t)) / 16.5]; }),
  };
  const MODES = ["print", "emboss", "engrave", "inlay", "cutout", "decal", "stitch"], LAYOUTS = ["grid", "diamond", "brick", "row", "ring", "scatter"];
  const cells = (layout, [w, h], [sx, sy], half, seed) => {
    const line = (long, step) => { const n = Math.max(0, Math.floor((long - 2 * half) / step + 1e-6) + 1); return Array.from({ length: long < 2 * half - 1e-9 ? 0 : n }, (_, i) => (i - (n - 1) / 2) * step); };
    if (layout === "ring") {
      const r = Math.min(w, h) / 2 - half, n = r > 0 ? Math.max(1, Math.floor(2 * Math.PI * r / sx)) : 0;
      return Array.from({ length: n }, (_, i) => [r * API.sind(360 * i / n), r * API.cosd(360 * i / n), 360 * i / n]);
    }
    if (layout === "scatter") {
      const out = [], want = Math.floor(w * h / (sx * sy) * 0.7);
      for (let i = 0; out.length < want && i < want * 60; i++) {
        const p = [(API.rand(seed * 7919 + i * 2) - 0.5) * (w - 2 * half), (API.rand(seed * 7919 + i * 2 + 1) - 0.5) * (h - 2 * half), API.rand(seed * 104729 + i) * 360];
        if (out.every((q) => Math.hypot(q[0] - p[0], q[1] - p[1]) >= Math.min(sx, sy) * 0.72)) out.push(p);
      }
      return out;
    }
    if (layout === "row") return line(w, sx).map((x) => [x, 0, 0]);
    const rows = line(h, layout === "diamond" ? sy / 2 : sy);
    return rows.flatMap((y, j) => (layout === "grid" || j % 2 === 0 ? line(w, sx) : line(w - sx, sx)).map((x) => [x, y, 0]));
  };
  const stitched = (piece, side, o, who) => {
    const { size = 0.012, spacing = size * 1.8, margin = size * 0.6, mat: m, name = "Stitch" } = o, step = [].concat(spacing)[0];
    const edge = piece.outline(side).offset(-margin), n = Math.max(3, Math.round(edge.length / step)), pts = edge.sample({ count: n * 2 });
    if (n > 4000) throw new Error(who + ": would require " + n + " stitches. Increase spacing");
    return API.group(name, Array.from({ length: n }, (_, i) => {
      const a = pts[i * 2], b = pts[(i * 2 + 1) % pts.length], c = V.mul(V.add(a, b), 0.5), d = V.mul(V.norm(V.sub(b, a)), size / 2), r = size * 0.11, up = V.mul(edge.normal, r * 1.1);
      return API.limb("针脚", [V.sub(c, d), V.add(V.mix(V.sub(c, d), c, 0.35), up), V.add(V.mix(V.add(c, d), c, 0.35), up), V.add(c, d)], { radius: r, mat: m, segs: 8 });
    }), { float: true });
  };
  API.pattern = (target, o = {}) => {
    const spot = target instanceof Piece ? target.front : target;
    if (!(spot instanceof Spot) || !(spot.piece instanceof Piece)) throw new Error("Use pattern(gift.front, { motif: \"star\", size: 0.05, spacing: 0.15, layout: \"diamond\" })");
    const p = spot.piece, who = "pattern " + K.say(p), { mode = "emboss", layout = "grid", motif = "dot", seed = 1, turn = 0, margin = 0, area, avoid, name = "Pattern" } = o;
    if (!MODES.includes(mode)) throw new Error(who + " mode must be one of " + MODES.join(", "));
    if (!LAYOUTS.includes(layout)) throw new Error(who + " layout must be one of " + LAYOUTS.join(", "));
    const side = ["top", "bottom", "left", "right", "front", "back"].find((w) => V.dot(K.WORDS[w], spot.d) > 0.999);
    if (mode === "stitch") {
      if (!side) throw new Error(who + ": stitch follows a face boundary. Use pattern(bag.front, { mode: \"stitch\" })");
      return stitched(p, side, o, who);
    }
    const [U, W] = K.tangent(spot.d), span = (q, l) => K.glance(() => l.map((d) => q.sup(d) + q.sup(V.mul(d, -1)))), wide = span(p, [U, W, spot.d]), made = motif instanceof Piece ? Math.max(...span(motif, [[1, 0, 0], [0, 1, 0]])) : 0, size = o.size ?? (made || Math.min(wide[0], wide[1]) * 0.08);
    const step = o.spacing === undefined ? [size * 2.2, size * 2.2] : Array.isArray(o.spacing) ? o.spacing : [o.spacing, o.spacing];
    if (!(size > 0) || !step.every((x) => x > 0)) throw new Error(who + " size and spacing must be positive (meters)");
    const room = (area ?? [wide[0], wide[1]]).map((x) => x - 2 * margin);
    let list = cells(layout, room, step, size / 2, seed);
    if (list.length > 3000) throw new Error(who + ": would place " + list.length + " instances. Increase spacing");
    const block = K.flat(avoid);
    if (block.length && list.length) {
      const pts = list.map(([u, v]) => K.glance(() => spot.slide({ u, v }).find(null).p)), near = block.map((b) => b.closestPoint(pts));
      list = list.filter((_, i) => near.every((l) => !l[i] || l[i].distance > size * 0.5));
    }
    if (!list.length) throw new Error(who + ": no instance fits. Available face dimensions: " + room.map((x) => +x.toFixed(3)).join(" × ") + " m. Reduce size or margin");
    if (made) motif.guide();
    const one = made ? () => { const q = motif.clone(); if (Math.abs(size / made - 1) > 1e-6) q.grow(size / made); return o.mat ? q.look(o.mat) : q; } : motif, flat = made && span(motif, [[0, 0, 1]])[0] < made * 0.25, own = typeof one === "function", shape = own ? null : (typeof motif === "string" ? MOTIF[motif]?.() : motif);
    if (!own && !Array.isArray(shape)) throw new Error(who + " motif must be one of " + Object.keys(MOTIF).join(", ") + ", a loop of points, a part or (i) => part");
    const line = shape && (typeof motif === "string" ? shape.map(([x, y]) => [x * size / 2, y * size / 2]) : shape);
    const deep = o.depth ?? { emboss: size * 0.06, decal: 0.0004, print: 0.00015, engrave: size * 0.06, inlay: size * 0.06, cutout: wide[2] * 2 + 0.01 }[mode];
    const put = (thick, sink, mat) => list.map(([u, v, spin], i) => {
      const q = own ? one(i) : API.plate("Motif", line, { depth: thick, round: mode === "emboss" ? Math.min(thick * 0.3, size * 0.02) : 0, mat });
      if (!own || flat) [q, ...q.kids].forEach((x) => { x.slight = true; });
      return q.against(spot.slide({ u, v }), { follow: true, spin: spin + turn, sink });
    });
    if (mode === "cutout") return p.subtract(put(deep, deep / 2));
    if (mode === "engrave") return p.subtract(put(deep * 2, deep), o.mat ? { skin: o.mat } : {});
    if (mode === "inlay") {
      const fill = put(deep, deep - 0.00005, o.mat ?? API.mat.brass());
      p.subtract(put(deep * 2, deep));
      return API.group(name, fill, { through: true });
    }
    return API.group(name, put(deep, mode === "emboss" ? deep * 0.15 : 0, o.mat), { through: true });
  };
})();

"use strict";
(() => {
  const { Piece, Selection } = K;
  const FIELDS = ["left", "right", "up", "down", "front", "back", "spin", "lean", "grow", "glow", "hide"], usual = 0.6;
  let tape = null;
  const wired = K.wired = new Set();
  const free = (p) => {
    p.freed = true;
    for (let q = p.parent; q; q = q.parent) K.touch(q);
    K.touch(p);
    return p;
  };
  const posed = (p, how, who) => {
    if (!K.isPlain(how)) throw new Error(who + " expects { up: 0.8, spin: 20 }");
    const odd = Object.keys(how).find((k) => !FIELDS.includes(k));
    if (odd) throw new Error(who + " does not recognize " + odd + ". Options: " + FIELDS.join(", "));
    const { spin = 0, lean, grow = 1, glow, hide, ...move } = how;
    return { move: K.offset(move, () => 0, who), spin, lean: K.wordsOf(lean, who + " lean").map(([, d, v]) => [d, Number(v)]), grow, glow, hide: !!hide };
  };
  Piece.prototype.state = function (name, how) {
    const who = K.say(this) + " state “" + name + "”";
    if (typeof name !== "string" || !name) throw new Error(K.say(this) + " expects .state(\"open\", { Lid: { up: 0.4, spin: 20 } })");
    const own = K.isPlain(how) && Object.keys(how).every((k) => FIELDS.includes(k));
    const list = own ? [[this, how]] : Object.entries(how ?? {}).flatMap(([k, v]) => {
      const l = this.select(k);
      if (!l.length) throw new Error(who + " has no part named " + k + ". Available: " + [...new Set(K.everyPiece(this.kids).map(([, at]) => at.at(-1).split("#")[0]))].slice(0, 12).join(", "));
      return l.map((p) => [p, v]);
    });
    this.states = { ...this.states, [name]: list.map(([p, v]) => [free(p), posed(p, v, who)]) };
    wired.add(this);
    return this;
  };
  const acts = (p, names) => {
    if (!names.length) return p.states ? { who: p, toggle: Object.keys(p.states) } : { who: p, glow: true };
    const odd = names.find((n) => !p.states?.[n]);
    if (odd) throw new Error(K.say(p) + " has no state " + odd + (p.states ? ". Options: " + Object.keys(p.states).join(", ") : ". First define .state(\"" + odd + "\", { … })"));
    return { who: p, toggle: names };
  };
  Piece.prototype.toggle = function (...names) {
    const a = acts(this, names);
    if (!tape) throw new Error(K.say(this) + " toggle must run on click. Use .onClick(() => …)");
    tape.push(a);
    return this;
  };
  Selection.prototype.toggle = function (...names) {
    this.forEach((p) => p.toggle(...names));
    return this;
  };
  Piece.prototype.onClick = function (fn) {
    if (typeof fn !== "function") throw new Error(K.say(this) + " expects .onClick(() => this.toggle(\"open\", \"closed\"))");
    if (tape) throw new Error("Cannot nest onClick handlers");
    tape = [];
    try {
      fn();
    } finally {
      this.clicks = [...(this.clicks ?? []), ...tape];
      tape = null;
    }
    if (!this.clicks.length) throw new Error(K.say(this) + " onClick did nothing. Use gift.toggle(\"open\", \"closed\") or lights.toggle()");
    wired.add(this);
    return this;
  };
  const matsOf = (p) => (p.kind === "group" ? p.kids.flatMap(matsOf) : K.matsOf(p)).filter((m) => K.specOf(m)?.glow !== undefined);
  const idsOf = (p) => [...new Set(p.ids ?? p.kids.flatMap(idsOf))];
  const merged = (l) => {
    const glow = [...new Set(l.filter((a) => a.glow).flatMap((a) => matsOf(a.who)))], moves = l.filter((a) => !a.glow).map((a) => ({ state: K.label(a.who), toggle: a.toggle }));
    if (l.some((a) => a.glow) && !glow.length) throw new Error(K.say(l.find((a) => a.glow).who) + " has no emissive material to toggle. Use mat.emissive({ … }) or look glow");
    return [...moves, ...(glow.length ? [{ glow }] : [])];
  };
  const round = (l) => l.map((x) => +x.toFixed(6));
  K.interact = () => {
    const live = [...wired].filter((p) => K.label(p)), used = (p) => ({ name: K.label(p), ids: idsOf(p) });
    if (!live.length) return null;
    const states = live.filter((p) => p.states).map((p) => ({
      name: K.label(p), secs: usual,
      poses: Object.fromEntries(Object.entries(p.states).map(([k, l]) => [k, l.map(([q, s]) => {
        const { m, s: big } = q.parent ? q.parent.world() : K.Fr.ID, dir = (v) => round(K.Fr.app(m, v)), { lo, hi } = K.box(q);
        return { ...used(q), move: dir(K.V.mul(s.move, big)), pivot: round([(lo[0] + hi[0]) / 2, lo[1], (lo[2] + hi[2]) / 2]), up: dir([0, 1, 0]), spin: s.spin, lean: s.lean.map(([d, deg]) => [dir(K.V.cross([0, 1, 0], d)), deg]), grow: s.grow, ...(s.glow !== undefined && { glow: s.glow }), ...(s.hide && { hide: true }) };
      })])),
    }));
    const clicks = live.filter((p) => p.clicks).map((p) => ({ ...used(p), do: merged(p.clicks) }));
    return { states, clicks };
  };
})();

"use strict";
(() => {
  const { Piece } = K;
  const WHAT = ["transform", "geometry", "material"], MOST = 4000;
  Piece.prototype.lock = function (...what) {
    const l = what.flat(), odd = l.find((w) => !WHAT.includes(w));
    if (odd) throw new Error(K.say(this) + " lock does not recognize " + odd + ". Options: " + WHAT.join(", ") + ". Omit to lock all");
    this.locked = l.length ? l : WHAT;
    return this;
  };
  const six = (x) => +x.toFixed(6);
  const plain = (v) => {
    if (typeof v === "number") return six(v);
    if (Array.isArray(v)) {
      if (v.length <= 24) return v.map(plain);
      const step = Math.max(1, Math.floor(v.length / 96));
      return "[" + v.length + " 项 " + K.short(JSON.stringify(v.filter((_, i) => i % step === 0))) + "]";
    }
    if (v instanceof Piece) return v.name;
    if (typeof v === "function") return "fn " + K.short(String(v));
    return v && typeof v === "object" ? Object.fromEntries(Object.entries(v).filter(([, x]) => x !== undefined).map(([k, x]) => [k, plain(x)])) : v;
  };
  const SKIP = ["mat", "key", "tags", "float", "through"];
  const madeOf = (p) => {
    const b = K.core(p).born;
    if (!b) return undefined;
    const main = K.first[b.title], [x, more] = b.args, all = main ? { [main]: x, ...more } : { ...x };
    return { make: b.title, ...plain(Object.fromEntries(Object.entries(all).filter(([k]) => !SKIP.includes(k)))) };
  };
  const matOf = (p) => {
    if (p.kind === "group") return undefined;
    const mat = K.matOf(K.core(p)), s = K.specOf(mat);
    return s ? [s.name ?? (typeof s.color === "string" ? s.color : "料"), K.short(JSON.stringify(s))] : [mat, K.short(mat)];
  };
  const where = (p) => { const f = p.local(); return [(p.locked ? K.Fr.point(f, p.foot([0, 1, 0])) : f.t).map(six), f.m.map((c) => c.map((x) => +x.toFixed(4))), six(f.s), f.flip]; };
  K.manifest = () => {
    const out = [];
    const walk = (list, head) => {
      for (const [p, n] of K.named(list)) {
        if (out.length >= MOST) return;
        const path = head + n, shut = K.sealed(p), unit = p.unit && { part: p.unit.id, params: plain(p.unit.params) };
        const relations = shut ? [] : K.explain(p, (q) => q && K.label(q));
        out.push({ path, relations: relations.length ? relations : undefined, kind: p.kind, key: p.key, tags: p.tagged, ...unit, made: shut ? undefined : madeOf(p), steps: !shut && p.kind === "csg" ? K.short(JSON.stringify(plain(p.spec.steps))) : undefined, mat: shut ? undefined : matOf(p), at: K.short(JSON.stringify(where(p))), lock: p.locked, site: K.siteOf(p), sockets: !shut && p.spots && K.socketsOf(p).length ? K.socketsOf(p).map((s) => s.name) : undefined });
        if (!shut && p.kind === "group") walk(p.kids, path + ".");
      }
    };
    walk(K.roots(), "");
    return out;
  };
  K.record0 = () => engine.call("__manifest", { parts: K.manifest(), interact: K.interact(), frames: engine.call("__asked", null).apart ? K.framesOf() : undefined });
})();

"use strict";
(() => {
  const { Piece } = K;
  const about = (who) => {
    let p;
    try {
      p = API.scene.get(who);
    } catch {
      return {};
    }
    const info = API.scene.describe(p, { source: true }), out = { site: K.siteOf(p), part: p.unit?.id, tags: p.tagged, key: p.key };
    if (info.relations) out.relations = info.relations;
    const reference = (_, x) => {
      if (x instanceof Piece) return K.label(x) ?? x.name;
      if (x instanceof K.Spot) return { part: x.piece && (K.label(x.piece) ?? x.piece.name), along: x.end, direction: x.d };
      return x;
    };
    if (p.kind !== "group") {
      const s = K.wornBy(p) == null ? null : K.specOf(K.wornBy(p).mat);
      out.mat = s ? s.name ?? s.color ?? "material" : K.matOf(p);
      const b = K.core(p).born;
      if (b) out.made = JSON.parse(JSON.stringify({ [b.title]: Object.fromEntries(Object.entries({ ...(K.first[b.title] ? { [K.first[b.title]]: b.args[0], ...b.args[1] } : b.args[0]) }).filter(([k, v]) => !["mat", "key", "tags"].includes(k) && typeof v !== "function").map(([k, v]) => [k, Array.isArray(v) && v.length > 6 ? v.length + " points" : v])) }, reference));
    }
    const owner = info.source?.owner?.path && API.scene.describe(API.scene.get(info.source.owner.path));
    if (owner?.params) out.editable = Object.fromEntries(Object.entries(owner.params).map(([k, { value, min, max }]) => [k, { value, min, max }]));
    return out;
  };
  K.lookUp = (rays, many) => {
    const hits = K.trial(() => K.tellOff("__space", { op: "cast", rays }));
    if (!many) return hits[0] && { ...hits[0], ...about(hits[0].who) };
    const by = new Map();
    for (const h of hits) if (h) by.set(h.who, (by.get(h.who) ?? 0) + 1);
    return [...by].sort((a, b) => b[1] - a[1]).slice(0, 40).map(([who, n]) => ({ who, share: +(n / rays.length).toFixed(3), site: about(who).site }));
  };
  K.framesOf = () => {
    const out = {};
    for (const p of K.all) if (p.ids?.length === 1 && !p.shared && p.kind !== "group" && K.label(p)) {
      const f = p.world();
      out[p.ids[0]] = { m: f.m, t: f.t, s: 1, flip: false };
    }
    return out;
  };
  Piece.prototype.frame = function ({ at = [0, 0, 0], up = [0, 1, 0], front = [0, 0, 1] } = {}) {
    const m = K.Fr.basis(K.vec(up, "frame up"), K.vec(front, "frame front")), t = K.vec(at, "frame at");
    return this.place((me) => ({ m, t, s: me.size, flip: me.flip }), "reposition");
  };
})();

"use strict";
(() => {
  const { V, Fr, Piece } = K;
  const EPS = 1e-7;
  const same = (a, b) => a.every((x, i) => Math.abs(x - b[i]) < EPS);
  K.extractCode = (who) => {
    const top = API.scene.get(who), out = [], mats = new Map(), parts = new Set(), warn = [];
    const say = (...l) => l.forEach((x) => out.push(x));
    const val = (v) => {
      if (typeof v === "number") return say({ n: +v.toFixed(6) });
      if (typeof v === "string" && /^#[0-9a-f]{6}$/i.test(v)) return say({ c: v });
      if (v === null || ["string", "boolean"].includes(typeof v)) return say(JSON.stringify(v));
      if (Array.isArray(v)) {
        say("[");
        v.forEach((x, i) => { if (i) say(", "); val(x); });
        return say("]");
      }
      if (typeof v === "function" || v instanceof Piece) throw new Error("Cannot extract: depends on " + (typeof v === "function" ? "a custom function" : "another part: " + v.name));
      say("{ ");
      Object.entries(v).filter(([, x]) => x !== undefined).forEach(([k, x], i) => { if (i) say(", "); say((/^[a-z_$][\w$]*$/i.test(k) ? k : JSON.stringify(k)) + ": "); val(x); });
      say(" }");
    };
    const skin = (p) => {
      const c = p.stock;
      if (c) {
        const cut = c.stock ? c : c.cut(), { kind, spec } = cut.stock;
        say(kind + "(");
        val(spec);
        say(").cut(");
        if (Object.keys(cut.how).length) val(cut.how);
        say(")");
        for (const [k, v] of Object.entries(cut.finish)) { say("." + k + "("); val(v); say(")"); }
        return true;
      }
      const m = p.opts.mat;
      if (m == null) return false;
      const id = K.paint(m), spec = K.specOf(id);
      if (!spec) {
        warn.push(p.name + " uses a photographic asset; material omitted");
        return false;
      }
      if (!mats.has(id)) {
        const word = String(spec.name ?? "").replace(/[^a-z0-9]/gi, "") || "look", used = new Set([...mats.values()].map((x) => x.name));
        let name = word[0].toLowerCase() + word.slice(1), n = 2;
        if (/^\d/.test(name)) name = "look" + name;
        for (const base = name; used.has(name) || API[name] !== undefined; ) name = base + n++;
        mats.set(id, { name, spec: Object.fromEntries(Object.entries(spec).filter(([, x]) => x !== undefined)) });
      }
      say({ m: mats.get(id).name });
      return true;
    };
    const extra = (p, more = {}) => {
      const o = { ...more };
      if (p.key !== undefined) o.key = p.key;
      if (p.tagged?.length) o.tags = p.tagged;
      if (p.afloat) o.float = true;
      if (p.through) o.through = true;
      return o;
    };
    const options = (p, o, first) => {
      const l = Object.entries(o).filter(([, v]) => v !== undefined), wears = p.stock || p.opts.mat != null;
      if (!l.length && !wears) return false;
      if (!first) say(", ");
      say("{ ");
      l.forEach(([k, v], i) => { if (i) say(", "); say(k + ": "); val(v); });
      if (wears) {
        const at = out.length;
        say((l.length ? ", " : "") + "mat: ");
        if (!skin(p)) out.splice(at);
      }
      say(" }");
      return true;
    };
    const placed = (f) => {
      const at = f.t.map((x) => +x.toFixed(6)), still = same(f.t, [0, 0, 0]), flat = same(f.m[1], [0, 1, 0]) && same(f.m[2], [0, 0, 1]);
      if (f.flip) say(".mirror()");
      if (Math.abs(f.s - 1) > EPS) { say(".grow("); val(f.s); say(")"); }
      say(".frame({");
      const l = [...(still ? [] : [["at", at]]), ...(flat ? [] : [["up", f.m[1]], ["front", f.m[2]]])];
      l.forEach(([k, v], i) => { say((i ? ", " : " ") + k + ": "); val(v); });
      say(l.length ? " })" : "})");
    };
    const shape = (p) => {
      const b = p.born;
      if (!b) throw new Error("Cannot extract: " + K.say(p) + " was not made by a shape function (scan or mesh built directly with livwerk.*)");
      const main = K.first[b.title], o = { ...(main ? { [main]: b.args[0], ...b.args[1] } : b.args[0]) };
      for (const k of ["mat", "key", "tags", "float", "through"]) delete o[k];
      if (main === "path" && p.path) {
        if (p.opts.over) Object.assign(o, { path: p.path(), curve: false, over: undefined, lift: undefined });
        else o.path = (p.raw ?? o.path).map((x) => (Array.isArray(x) ? x : K.spot(x, "mid0").find(p.parent).p));
      }
      for (const k of ["round", "noise"]) if (p.opts[k] !== undefined && !p.opts.edge) o[k] = p.opts[k];
      say(b.title + "(" + JSON.stringify(p.name) + ", ");
      options(p, extra(p, o), true) || say("{}");
      say(")");
      if (p.opts.edge) {
        const words = p.opts.edge.face.map((d) => Object.keys(K.WORDS).find((w) => !w.startsWith("own") && same(K.WORDS[w], d)));
        say(".round(");
        val(p.opts.round);
        say(", " + JSON.stringify([...words, ...(p.opts.edge.along.length ? ["upright"] : [])]) + ")");
      }
      if (p.stretch.some((k) => k !== 1)) { say(".grow("); val(p.stretch); say(")"); }
    };
    const step = (p, s, tools) => {
      if (["union", "subtract", "intersect"].includes(s.op)) {
        say("." + s.op + "(");
        tools.forEach((t, i) => { if (i) say(", "); whole(t, t.local()); });
        const o = Object.fromEntries(["round", "chamfer", "blend", "cell", "relax", "crease"].filter((k) => s[k] !== undefined).map((k) => [k, s[k]]));
        if (Object.keys(o).length) { say(", "); val(o); }
        return say(")");
      }
      if (s.op === "wrap") return warn.push(K.say(p) + ": attachment to another part omitted");
      say("." + s.op + "(");
      const l = s.op === "fillet" ? [s.how.r, s.how.at] : s.args ?? [];
      l.filter((x) => x !== undefined).forEach((x, i) => { if (i) say(", "); val(x); });
      say(")");
    };
    const body = (p) => {
      if (p.unit && K.modelOf(p.unit) && p !== top) {
        parts.add(p.unit.id);
        say({ part: p.unit.id }, "(");
        val(p.unit.params);
        return say(")");
      }
      if (p.kind === "group") {
        say("group(" + JSON.stringify(p.name) + ", [\n");
        p.kids.filter((k) => !k.hidden).forEach((k) => { say("  "); whole(k, k.local()); say(",\n"); });
        say("]");
        options(p, extra(p));
        return say(")");
      }
      if (p.kind !== "csg") return shape(p);
      const steps = p.spec.steps;
      let at = 1;
      if (p.spec.chain) {
        body(p.kids[0]);
        say(".frame({})");
        for (const s of steps) { step(p, s, p.kids.slice(at, at + s.n)); at += s.n; }
        if (p.opts.mat != null) { say(".look("); if (!skin(p)) say("{}"); say(")"); }
        return;
      }
      const [first, ...rest] = steps, l = p.kids.slice(0, 1 + first.n);
      say(first.op + "(" + JSON.stringify(p.name));
      l.forEach((k) => { say(", "); whole(k, k.local()); });
      options(p, extra(p, Object.fromEntries(["round", "chamfer", "blend", "cell", "relax", "crease"].filter((k) => first[k] !== undefined).map((k) => [k, first[k]]))));
      say(")");
      at = 1 + first.n;
      for (const s of rest) { step(p, s, p.kids.slice(at, at + s.n)); at += s.n; }
    };
    const whole = (p, f) => {
      if (p.husk) return whole(p.kids[0], Fr.then(f, p.kids[0].local()));
      body(p);
      placed(f);
    };
    return K.glance(() => {
      body(top);
      const spots = Object.entries(top.spots ?? {}).map(([k, s]) => [k, s.find(top).p]), low = top.foot([0, 1, 0]);
      for (const [k, at] of [...spots, ...(spots.some(([n]) => n === "bottom") ? [] : [["bottom", low]])]) { say(".anchor(" + JSON.stringify(k) + ", "); val(at); say(")"); }
      return { out, mats: [...mats.values()], parts: [...parts], warn, name: top.name, width: top.extent[0], tags: top.tagged ?? [], count: V.len(top.extent) > 0 ? 1 : 0 };
    });
  };
})();

"use strict";
(() => {
  const { Piece, Spot, Point } = K;
  const recipes = new WeakMap(), pivots = new WeakMap();
  const length = (factor) => (x) => {
    const convert = (v) => {
      if (!Number.isFinite(v)) throw new Error("Length requires a finite number");
      return v / factor;
    };
    return Array.isArray(x) ? x.map(convert) : convert(x);
  };
  API.mm = length(1000);
  API.cm = length(100);

  K.markRecipe = (x, more) => { recipes.set(x, more); return x; };
  K.recipeOf = (x) => (typeof x === "function" || x !== null && typeof x === "object" ? recipes.get(x) : undefined);
  K.define = (make, defaults, title) => {
    const base = { ...defaults };
    const fn = (...args) => {
      const head = typeof args[0] === "string" ? [args.shift()] : [];
      return make(...head, { ...base, ...args[0] });
    };
    Object.defineProperty(fn, "derive", { value: (o) => K.define(make, { ...base, ...o }, title), configurable: true });
    return K.markRecipe(fn, { make, title, defaults: base });
  };
  API.recipe = (make, defaults = {}) => {
    if (typeof make !== "function") throw new Error("recipe requires a factory");
    return K.define(make, defaults, "recipe");
  };
  const FITS = {
    box: ({ width, height, depth }) => ({ size: [width, height, depth] }),
    ball: ({ width, height, depth }) => ({ radius: [width / 2, height / 2, depth / 2] }),
    cyl: ({ width, height, depth }) => ({ radius: Math.min(width, depth) / 2, height }),
  };
  Object.assign(FITS, { frame: FITS.box, tray: FITS.box, shell: FITS.box, cone: FITS.cyl });
  K.sized = (target, { title }, words) => {
    if (["beam", "post", "rod"].includes(title)) throw new Error("A " + title + " recipe spans two places. Use .between(a, b) or .support(at)");
    return target(FITS[title] ? FITS[title](words) : words);
  };
  K.constructors.push(() => K.constructors.push(() => {
    for (const title of ["box", "ball", "cyl", "cone", "rod", "torus", "lathe", "plate", "slab", "limb", "tube", "ribbon", "sweep", "strip", "layout"]) {
      const make = API[title];
      if (typeof make === "function" && !make.define) Object.defineProperty(make, "define", { value: (o) => K.define(API[title], o, title) });
    }
  }));
  API.kindOf = (x) => {
    if (x === API.ground) return "face";
    if (x instanceof Piece) return "piece";
    if (x instanceof K.Room) return "region";
    if (x instanceof K.Path || K.isContour(x)) return "path";
    if (x instanceof K.Pattern) return "pattern";
    if (K.recipeOf(x) || K.factoryModel(x) || K.sectionOf(x)) return "recipe";
    if (x !== null && typeof x === "object" && x.axis instanceof K.Line && typeof x.name === "string") return "port";
    if (x instanceof Spot || x instanceof Point) return K.isFace(x) ? "face" : "anchor";
    return undefined;
  };

  const TYPES = ["hinge", "slide", "plug", "fixed"];
  const inHost = (host, ref) => {
    let q = ref.piece;
    while (q && q !== host) q = q.parent;
    if (!q) throw new Error("Port endpoints must belong to " + K.say(host));
  };
  Piece.prototype.port = function (name, target) {
    if (typeof name !== "string" || !name.trim()) throw new Error("A port requires a name");
    const table = pivots.get(this) ?? new Map();
    if (target === undefined) {
      if (!table.has(name)) throw new Error(K.say(this) + " has no port named " + name + (table.size ? ". Available: " + [...table.keys()].join(", ") : ""));
      return table.get(name);
    }
    if (table.has(name)) throw new Error("Duplicate port: " + name);
    K.options(target, ["axis", "seat", "type", "size", "play", "range"], "port");
    const { axis, seat, type = "hinge", size, play, range } = target;
    if (!(axis instanceof K.Line) || seat !== undefined && !(seat instanceof Spot) || type === "hinge" && !seat) throw new Error("A pivot port needs an axis and a seat");
    if (!TYPES.includes(type)) throw new Error("port type must be one of " + TYPES.join(", "));
    for (const ref of [axis, seat]) if (ref) inHost(this, ref);
    if (size !== undefined) K.dim(size, "port size");
    if (play !== undefined) K.dim(play, "port play", true);
    const port = Object.freeze({ name, type, axis, seat, size, play, range, owner: this });
    table.set(name, port);
    pivots.set(this, table);
    K.relate(this, "port", { name, type, size, play }, { ends: seat ? [axis, seat] : [axis] });
    return this;
  };
  K.law("port", { plain: true });
  K.portsOf = (p) => [...(pivots.get(p)?.values() ?? [])];
  const asPort = (x) => {
    if (!(x instanceof Piece)) return x;
    let core = x;
    while (core.husk) core = core.kids[0];
    return { axis: x.axis, face: core.kind === "cylinder" || core.path };
  };
  const gauge = (x) => x?.size ?? (x?.axis instanceof K.Line ? K.glance(() => x.axis.radius * 2) : 0);
  const matched = (name, a, b, type) => {
    for (const x of [a, b]) if (x?.type && x.type !== type) throw new Error("Joint " + name + ": port " + x.name + " is a " + x.type + " port, not " + type);
    if (a?.size === undefined || b?.size === undefined) return;
    const gap = Math.abs(gauge(a) - gauge(b)), play = Math.max(a.play ?? 0, b.play ?? 0);
    if (gap > play + 1e-9) throw new Error("Joint " + name + ": ports measure " + [a, b].map((x) => x.size * 1000 + " mm").join(" and ") + ", beyond the allowed play of " + play * 1000 + " mm");
  };
  API.hinge = (name, still, moving, { seat, ...o } = {}) => {
    const a = asPort(still), b = asPort(moving);
    matched(name, a, b, "hinge");
    const fixedFace = a.face ? still.tip : a.seat, movingFace = b.face ? moving.root : b.seat, faces = seat ?? (fixedFace && movingFace ? [fixedFace, movingFace] : undefined), range = o.range ?? a.range ?? b.range;
    return { ...o, ...(range && { range }), name, hinge: [b.axis ?? b, a.axis ?? a], ...(faces && { seat: [faces[1], faces[0]] }) };
  };
  API.slide = (name, still, moving, o = {}) => {
    const a = asPort(still), b = asPort(moving), range = o.range ?? a.range ?? b.range;
    matched(name, a, b, "slide");
    return { ...o, ...(range && { range }), name, rail: [b.axis ?? b, a.axis ?? a] };
  };
  API.join = (name, a, b, o = {}) => {
    if (![a, b].every((x) => TYPES.includes(x?.type))) throw new Error("join connects two ports: join(\"elbow\", arm.port(\"far\"), hand.port(\"near\"))");
    if (a.type === "hinge") return API.hinge(name, a, b, o);
    if (a.type === "slide") return API.slide(name, a, b, o);
    matched(name, a, b, a.type);
    K.options(o, a.type === "plug" ? ["spin", "gap"] : [], "join");
    const axes = { name: name + " axis", coaxial: [b.axis, a.axis], spin: a.type === "fixed" ? 0 : o.spin };
    return a.seat && b.seat ? [axes, { name: name + " seat", mate: [b.seat, a.seat], ...(o.gap !== undefined && { gap: o.gap }) }] : [axes];
  };

  const json = (data) => JSON.parse(JSON.stringify(data, (_, v) => (v instanceof Piece ? v.name : v instanceof Spot || v instanceof Point ? K.labelOf(v) : typeof v === "number" ? +v.toFixed(9) : v)));
  const nameIn = (name) => (q) => name(K.inner(q)[0] ?? q) ?? q.name;
  const anchorsIn = (x, out = []) => {
    if (x instanceof K.Anchor) out.push(x);
    else if (Array.isArray(x)) x.forEach((y) => anchorsIn(y, out));
    else if (x !== null && typeof x === "object" && !(x instanceof Piece) && K.plainData(x)) Object.values(x).forEach((y) => anchorsIn(y, out));
    return out;
  };
  const QUIET = ["cell", "space", "point", "foot-of"];
  const origins = K.originsOf = (p) => {
    const refs = [...K.relations(p).map((op) => op.refs), p.placing?.args[0], p.raw?.filter((x) => !Array.isArray(x))], at = K.memberOf(p), cells = new Set();
    const walk = (c) => { if (cells.has(c) || c.piece) return; cells.add(c); K.nodesOf(c.refs).forEach((n) => { if (n instanceof K.Cell) walk(n); }); };
    for (const n of K.nodesOf(refs)) if (n instanceof K.Cell) walk(n);
    if (at) walk(at.cell);
    return { cells: [...cells].filter((c) => !QUIET.includes(c.kind)), anchors: [...anchorsIn(refs), ...(at ? [{ cell: at.cell, index: at.index }] : [])] };
  };
  K.tellCell = (cell) => {
    try {
      return json({ ...cell.data, ...cell.law.tell?.(cell.value, cell) });
    } catch (e) { return { ...json(cell.data), unresolved: String(e.message ?? e) }; }
  };
  const explain = K.explain = (p, name) => {
    const resolve = nameIn(name), sourcesIn = (refs) => [...new Set(K.sourcesOf(refs).filter((q) => q !== p).map(resolve))];
    const out = K.relations(p).map((op) => ({ kind: op.law.as ?? op.kind, ...K.tellCell(op), sources: sourcesIn(op.refs) }));
    if (K.sealed(p)) return out;
    const { cells, anchors } = origins(p);
    for (const c of cells) {
      const own = anchors.find((a) => (a.cell ?? K.cellOf(a)) === c);
      out.push({ kind: c.law.as ?? c.kind, ...K.tellCell(c), ...(own && { index: own.index, of: (c.value.items ?? []).length || undefined }), sources: sourcesIn(c.refs) });
    }
    if (p.placement && !p.base) out.push({ kind: p.placement, ...json(p.placementData), sources: [] });
    if (p.base) out.push({ kind: p.wiring ? "connect" : p.placement ?? "place", ...(p.wiring && { socket: p.wiring.name }), ...json(p.placementData ?? {}), sources: [resolve(p.base)] });
    if (p.raw?.some((x) => x instanceof Spot)) {
      const pts = p.raw.filter((x) => x instanceof Spot);
      out.push({ kind: "path", along: pts.map((x) => x.end ?? null), sources: sourcesIn(pts) });
    }
    for (const kind of ["rail", "hinge"]) {
      const j = p.game?.[kind];
      if (j) out.push({ kind, side: j.side, range: [...j.range], value: j.value, sources: [] });
    }
    for (const r of p.mated?.rules ?? []) {
      const sources = r.ends.flatMap((x) => (typeof x === "string" ? [x] : x instanceof Piece ? [resolve(x)] : x?.piece ? [resolve(x.piece)] : []));
      out.push({ kind: r.kind, name: r.name, range: r.range?.slice(), value: p.mated.values[r.name], sources });
    }
    if (p.parent?.husk) out.push(...explain(p.parent, name));
    return out;
  };
  K.visitParts = (roots, fn) => K.glance(() => {
    const paths = new Map(K.everyPiece(K.roots()).map(([p, path]) => [p, path.join(".")]));
    const seen = new Set(), name = (x) => paths.get(x) ?? x?.name;
    const walk = (p) => {
      if (!(p instanceof Piece)) throw new Error("design expects parts or part names");
      if (seen.has(p) || p.hidden) return;
      seen.add(p);
      if (!p.husk && !(p.kind === "group" && p.name === "pair")) fn(p, name);
      if (p.kind === "group") p.kids.forEach(walk);
    };
    roots.forEach(walk);
    return name;
  });
  K.design = (roots) => {
    const parts = [];
    K.visitParts(roots, (p, name) => {
      const c = K.core(p);
      let parent = p.parent;
      while (parent?.husk || parent?.kind === "group" && parent.name === "pair") parent = parent.parent;
      parts.push({ path: name(p), parent: name(parent), kind: p.kind, size: c.kind === "box" ? [...c.spec.size] : undefined, key: p.key, revision: p.revision ?? 0, editable: K.controls(p), relations: explain(p, name) });
    });
    return { parts };
  };
  K.dependents = (roots, options = {}) => {
    K.options(options, ["deep"], "dependents");
    const { parts } = K.design(K.roots()), edges = new Map();
    for (const { path, relations } of parts) for (const { sources } of relations) for (const source of sources) {
      if (!edges.has(source)) edges.set(source, new Set());
      edges.get(source).add(path);
    }
    const input = new Set(K.design(roots).parts.map((p) => p.path)), reached = new Set(input), pending = [...input];
    for (const name of pending) for (const item of edges.get(name) ?? []) if (!reached.has(item)) {
      reached.add(item);
      if (options.deep !== false) pending.push(item);
    }
    return [...reached].filter((name) => !input.has(name));
  };
  K.jsonOf = json;
})();

"use strict";
(() => {
  const { V, Fr, Y, Z, WORDS, Spot, Piece, dim, dims, room, relate } = K;
  const axisOf = K.axisOfFace;
  const dir = (v, name) => {
    const a = K.vec(v, name);
    if (!(V.len(a) > 1e-9)) throw new Error(name + " must be nonzero");
    return V.norm(a);
  };
  API.region = (...args) => {
    if (args[0] instanceof Piece) return room(new K.Cell("bounds", {}, { piece: args[0] }, { owner: args[0] }), { name: args[0].name });
    const [name, o] = K.specArgs(args, "region");
    K.options(o, ["size", "center", "up", "front"], "region");
    const size = dims(o.size, 3, name), up = dir(o.up ?? Y, "up"), front = dir(o.front ?? Z, "front");
    if (V.len(V.cross(up, front)) < 1e-6) throw new Error("region up and front must not be parallel");
    return room(new K.Cell("region", { size, center: o.center && K.vec(o.center, "center"), up, front }), { name });
  };
  class Anchor extends Spot {
    constructor(cell, index = 0, off = [0, 0, 0]) {
      super(cell.owner ?? null, cell.value.items[index].n);
      K.bindCell(this, cell);
      Object.assign(this, { index, off3: off });
    }
    find(space) {
      const cell = K.cellOf(this), owner = cell.owner, unit = K.scaleOf(space ?? null), it = cell.at(unit, space ?? null).items[this.index];
      if (!it) throw new Error("This " + cell.kind + " position no longer exists after the change");
      const f = owner ? owner.seen(space ?? null) : Fr.ID, n = V.norm(Fr.dir(f, it.n)), k = owner ? unit / K.scaleOf(owner) : 1;
      return { p: Fr.point(f, V.add(it.p, V.mul(this.off3, k))), n, m: (it.m ?? Fr.ID.m).map((v) => Fr.dir(f, v)), t: K.tangent(n), who: owner ?? null, radial: it.radial && Fr.dir(f, it.radial) };
    }
    slide(o) {
      if (Object.values(o).some((v) => typeof v === "string")) throw new Error("Slide this position in meters; percentages need a face");
      return new Anchor(K.cellOf(this), this.index, V.add(this.off3, K.offset(o, () => 0, "anchor", this.d)));
    }
    turn() { throw new Error("Cannot turn a fixed position"); }
    get topology() { return { kind: K.cellOf(this).kind, index: this.index }; }
  }
  K.Anchor = Anchor;
  K.law("point", {
    fields: ["offsets"],
    solve({ side, offsets }, { from }, { of }) {
      const v = of(from), n = side === "center" ? Y : WORDS[side], half = V.mul(v.size, 0.5), at = side === "center" ? [0, 0, 0] : V.had(n, half);
      const off = K.offset(offsets, (d) => Math.abs(V.dot(half, d)), "room", n);
      return { items: [{ p: Fr.point(v.f, V.add(at, off)), n: Fr.dir(v.f, n), m: v.f.m }] };
    },
    face(x) {
      const cell = K.cellOf(x), { side, offsets } = cell.data, owner = cell.owner, v = K.cellOf(cell.refs.from).at(1), s = owner ? K.scaleOf(owner) : 1;
      if (side === "center") throw new Error("The center of a region is not a face");
      const n = WORDS[side], axis = axisOf(side), [u, w] = [[2, 1], [0, 2], [0, 1]][axis], half = V.mul(v.size, 0.5), off = V.add(K.offset(offsets, (d) => Math.abs(V.dot(half, d)), "room", n), x.off3);
      const lo = [-half[u] - off[u], -half[w] - off[w]].map((k) => k / s), hi = [half[u] - off[u], half[w] - off[w]].map((k) => k / s);
      return { piece: owner ?? null, m: v.f.m, t: Fr.point(v.f, V.add(V.had(n, half), off)), axis, sign: n[axis], lo, hi, outline: [[hi[0], hi[1]], [lo[0], hi[1]], [lo[0], lo[1]], [hi[0], lo[1]]], flat: true, rect: true };
    },
  });
  K.roomPoint = (r, side, offsets) => {
    if (side !== "center") axisOf(side);
    return new Anchor(K.roomAfter(r, "point", { side, offsets: { ...offsets } }));
  };
  K.law("extrude", { fields: ["depth", "inset"], solve({ depth, inset = 0 }, { face }, { unit }) {
    const it = K.faceOf(face), { f, size, mid } = K.faceFrame(it, unit), [u, v] = K.faceAxes(it), span = [0, 0, 0], at = [0, 0, 0];
    span[it.axis] = Math.abs(depth);
    at[it.axis] = it.sign * depth / 2;
    [u, v].forEach((k, j) => { span[k] = dim(size[j] - 2 * inset, "region width"); at[k] = mid[j]; });
    const normal = [0, 0, 0];
    normal[it.axis] = it.sign;
    return { f: { ...f, t: Fr.point(f, at) }, size: span, axis: it.axis, normal };
  } });
  Spot.prototype.region = function (depth, o = {}) {
    K.options(o, ["inset"], "face region");
    if (!Number.isFinite(depth) || !depth) throw new Error("A face region needs a depth in meters; negative depths go into the part");
    return room(new K.Cell("extrude", { depth, inset: o.inset }, { face: this }, { owner: K.faceOf(this).piece }), {});
  };

  const boards = new WeakMap();
  const specOf = K.panelSpec = (target, role) => {
    if (typeof target === "number") target = API.board(target);
    if (typeof target === "function" && !boards.has(target)) target = target();
    if (target && !(target instanceof Piece) && K.record(target) && !boards.has(target)) target = API.board(target);
    const spec = boards.get(target);
    if (!spec) throw new Error(role + " requires a board recipe, not an existing part");
    return { ...spec, name: spec.name ?? role };
  };
  const core = ({ name, thick, up, overhang, size, ...opts }) => opts;
  const blank = K.blankBoard = (spec, size) => API.box(spec.name ?? "board", { ...core(spec), size });
  K.resizeBox = (p, size) => {
    const c = K.core(p), span = dims(size, 3, K.say(p) + " size");
    if (c.kind !== "box") throw new Error(K.say(p) + " is not a resizable board");
    if (c.spec.size.every((x, i) => x === span[i])) return;
    const was = c.spec;
    c.spec = { ...was, size: span };
    if (c.born) c.born = { ...c.born, args: [span, c.born.args[1]] };
    for (let g = p.stood; g; g = g.stood) if (g.spec === was) Object.assign(g, { spec: c.spec, born: c.born });
    K.touch(p);
  };
  K.law("board", { fields: ["thick", "size"], sizes: ["size"], take: ({ size: [w, thick, d] }) => ({ size: [w, d], thick }), apply: (p, { data: { size: [w, d], thick } }) => K.resizeBox(p, [w, thick, d]), measure: (p, { data: { size: [w, d], thick } }) => K.sizeChecks(p, [w, thick, d]) });
  const board = API.board = (...args) => {
    const [name, raw, extra] = K.specArgs(args, "board"), o = typeof raw === "number" ? { ...extra, thick: raw } : raw;
    if (extra && typeof raw !== "number") throw new Error("Pass a single board options object");
    const { size, ...other } = o ?? {};
    const thick = dim(o?.thick, "board thickness"), spec = { ...other, name: name === "board" ? undefined : name, thick };
    if (size !== undefined) {
      const [w, d] = dims(size, 2, "board size"), p = blank(spec, [w, thick, d]);
      relate(p, "board", { thick, size: [w, d] });
      return p;
    }
    const recipe = Object.freeze({
      thick,
      derive: (more) => board(name, { ...other, ...more }),
      fit: (r, options) => r.fit(recipe, options),
      cover: (side, options) => K.cover(spec, side, options),
      between: (a, b, options) => K.shelf(spec, a, b, options),
    });
    boards.set(recipe, spec);
    return K.markRecipe(recipe, { make: board, title: "board", defaults: spec });
  };
  board.define = (o) => {
    if (o?.size !== undefined) throw new Error("board.define accepts thickness and style, not size");
    const spec = specOf(board(o), "board"), fn = K.define(board, o, "board");
    Object.defineProperty(fn, "derive", { value: (patch) => board.define({ ...o, ...patch }) });
    boards.set(fn, { ...spec, name: undefined });
    return fn;
  };

  K.bodyIn = (p) => {
    const q = p.kind === "group" && !K.sealed(p) ? p.kids.find((k) => K.groupSlot(k)?.name === "body") : undefined;
    return q ? [q, q.local()] : [p, Fr.ID];
  };
  K.envelope = (p, s) => {
    const own = K.relations(p).find((op) => op.law.envelope)?.law.envelope(p), [q, f] = K.bodyIn(p);
    if (own || q === p) return { mid: own?.mid ?? p.mid, size: V.mul(own?.size ?? p.extent, s) };
    const [hi, lo] = [1, -1].map((k) => Fr.ID.m.map((d) => V.dot(f.t, d) + k * f.s * q.sup(Fr.dirBack(f, V.mul(d, k)))));
    return { mid: V.mix(lo, hi, 0.5), size: V.mul(V.sub(hi, lo), s) };
  };
  const spanOf = ({ data: { thick } }, { inner, axis }) => {
    if (thick === undefined) return inner;
    if (thick > inner[axis] + 1e-9) throw new Error("The board exceeds the available thickness: " + thick + " m in " + inner[axis] + " m");
    return inner.map((x, i) => (i === axis ? thick : x));
  };
  const solve = ({ gap = 0 }, { room: r }, { space }) => {
    const { f, size, axis = 1 } = K.roomIn(r, space), [inner, offset] = K.insetSize(size, gap, "fit");
    return { f, inner, offset, axis, center: Fr.point(f, offset) };
  };
  const apply = (p, op) => {
    const v = op.value;
    if (op.data.thick !== undefined) return K.resizeBox(p, spanOf(op, v));
    if (op.data.fills && op.ready) K.refill(p, op, K.sizeWords(v.inner));
    op.ready = true;
  };
  const pose = (me, rough, op) => {
    const { f, inner, offset } = op.value, { mid, size } = K.envelope(me, rough.s);
    size.forEach((x, i) => {
      if (!Number.isFinite(x) || x < 0 || x > inner[i] + 1e-9) throw new Error(K.say(me) + " does not fit in the cell: " + ["width", "height", "depth"][i] + " " + x + " m, available " + ["width", "height", "depth"][i] + " is only " + inner[i] + " m");
    });
    return Fr.then(f, { ...rough, t: V.sub(offset, Fr.point(rough, mid)) });
  };
  const tell = ({ inner, axis }, { data }) => ({ available: inner, ...(data.thick !== undefined && { axis }) });
  const measure = (p, op) => {
    const v = op.value;
    return op.data.thick !== undefined ? K.roomChecks(p, { ...v.f, t: v.center }, spanOf(op, v), true) : K.roomChecks(p, v.f, K.roomIn(op.refs.room, p.parent).size, false, op.data.gap);
  };
  K.law("fit", { fields: ["gap", "thick"], solve, apply, pose, tell, measure, tied: ({ data }) => (data.fills ? ["size", "width", "height", "depth"] : data.thick === undefined ? [] : ["size"]) });
  K.law("divider", { fields: ["thick"], solve, apply, pose, tell, measure, tied: ["size"], spread: (op, { thick }) => (thick === undefined ? [] : [[K.cellOf(op.refs.room).refs.from, { gap: thick }]]) });
  K.fitRoom = (r, target, gap) => {
    const meta = K.regionData(r), [inner] = K.insetSize(meta.size, gap, "fit"), words = K.sizeWords(inner);
    if (boards.has(target)) {
      const spec = specOf(target, "board"), axis = meta.meta.axis ?? 1, p = blank(spec, inner.map((x, i) => (i === axis ? Math.min(x, spec.thick) : x)));
      relate(p, "fit", { gap, thick: spec.thick }, { room: r });
      return p;
    }
    const recipe = K.recipeOf(target), make = recipe ? (now) => K.sized(target, recipe, now) : typeof target === "function" ? target : undefined, p = make ? make(words) : target;
    if (!(p instanceof Piece)) throw new Error("fit expects a part. If using a function, return the part");
    if (p.parent) throw new Error(K.say(p) + " already belongs to a group. Fit the group or fit before grouping");
    if (p.nudges.length || p.guest) throw new Error(K.say(p) + " cannot be fitted with offsets or attachments. Use a standalone part");
    p.open("fit into cell");
    relate(p, "fit", { gap, fills: make ? true : undefined }, { room: r }, { make, ready: false });
    K.glance(() => p.local());
    return p;
  };
  K.divider = (r, spec, index, count, along) => {
    const meta = K.regionData(r), owner = meta.meta.owner, p = blank(spec, meta.size);
    relate(p, "divider", { along, index, count, thick: spec.thick }, { room: r });
    if (owner && meta.meta.attach) {
      if (owner.ids || owner.held || K.sealed(owner)) throw new Error("Split the frame before assembling or rendering it");
      K.touch(owner);
      owner.adopt([p], "divider");
    }
    return p;
  };
  K.law("cover", {
    fields: ["thick", "gap", "overhang"],
    tied: ["size"],
    solve({ thick, gap, overhang }, { face }, { space }) {
      const unit = K.scaleOf(space), it = K.faceOf(face), { f, size, mid } = K.faceFrame(it, unit), [u, v] = K.faceAxes(it), span = [0, 0, 0], at = [0, 0, 0];
      span[it.axis] = thick;
      at[it.axis] = it.sign * (gap + thick / 2);
      [u, v].forEach((k, j) => { span[k] = size[j] + 2 * overhang; at[k] = mid[j]; });
      const g = it.piece ? { ...Fr.then(it.piece.seen(space), f), s: 1 } : f;
      return { f: { ...g, t: Fr.point(g, at) }, span, axis: it.axis };
    },
    apply: (p, op) => K.resizeBox(p, op.value.span),
    pose: (me, rough, op) => Fr.then(op.value.f, rough),
    tell: ({ axis }) => ({ axis }),
    measure: (p, op) => K.roomChecks(p, op.value.f, op.value.span, true),
  });
  K.cover = (spec, face, options = {}) => {
    K.options(options, ["gap", "overhang"], "cover");
    const overhang = dim(options.overhang ?? spec.overhang ?? 0, "overhang", true), gap = dim(options.gap ?? 0, "gap", true), p = blank(spec, [1, 1, 1]);
    relate(p, "cover", { thick: spec.thick, overhang, gap }, { face });
    return p;
  };
  K.shelf = (spec, a, b, options = {}) => {
    K.options(options, ["align", "gap"], "board between");
    const { align = "bottom", gap = 0 } = options, r = K.between(a, b, { gap });
    if (axisOf(align) === K.regionData(r).meta.axis) throw new Error("board align must be across the span");
    return r.face(align, spec.thick).fit(board(spec.name ?? "board", spec));
  };
})();

"use strict";
(() => {
  const { Fr, Piece, X, Z, dims, dim, panelSpec, relate } = K;
  const SIDES = K.facesOfBox;
  const posts = ({ height, depth, gap = 0 }, { between, below }, space) => {
    dim(gap, "frame gap", true);
    const k = K.scaleOf(below) / K.scaleOf(space), f = { ...below.seen(space), s: 1 }, back = Fr.inv(f);
    const ends = between.map((leg) => {
      const rel = Fr.then(back, leg.seen(space)), half = (v) => rel.s * leg.sup(Fr.dirBack(rel, v));
      return { lo: rel.t[0] - half([-1, 0, 0]), hi: rel.t[0] + half(X), front: rel.t[2] + half(Z) };
    }).sort((a, b) => a.lo - b.lo);
    const [a, b] = ends, size = dims([dim(b.lo - a.hi - gap * 2, "frame span"), height, depth], 3, "frame size");
    return { size, f: { ...f, t: Fr.point(f, [(a.hi + b.lo) / 2, -below.sup([0, -1, 0]) * k - gap - height, Math.min(a.front, b.front) - depth / 2]) } };
  };
  const planned = (size, specs) => {
    const w = (s) => specs[s]?.thick ?? 0, [width, height, depth] = size, walls = {};
    const rise = dim(specs.bottom?.up ?? 0, "bottom up", true), over = dim(specs.top?.overhang ?? 0, "top overhang", true);
    const cavity = dims([width - w("left") - w("right"), height - rise - w("bottom") - w("top"), depth - w("front") - w("back")], 3, "frame inside");
    const mid = [(w("right") - w("left")) / 2, rise + w("bottom") + cavity[1] / 2, (w("back") - w("front")) / 2], sideH = height - w("top");
    const put = (side, span, center) => { if (specs[side]) walls[side] = { span, center }; };
    put("top", [width + over * 2, w("top"), depth + over * 2], [0, height - w("top") / 2, 0]);
    for (const [side, s] of [["left", 1], ["right", -1]]) put(side, [w(side), sideH, depth], [s * (width - w(side)) / 2, sideH / 2, 0]);
    put("bottom", [cavity[0], w("bottom"), depth], [mid[0], rise + w("bottom") / 2, 0]);
    for (const [side, s] of [["front", 1], ["back", -1]]) put(side, [cavity[0], cavity[1], w(side)], [mid[0], mid[1], s * (depth - w(side)) / 2]);
    return { size, walls, rise, over, spaces: { inside: { size: cavity, f: { ...Fr.ID, t: mid } } } };
  };
  K.law("frame", {
    fields: ["size", "height", "depth", "gap", "walls"],
    fixed: { sides: "the set of walls" },
    solve(o, refs, { space }) {
      const spot = refs.between ? posts(o, refs, space) : { size: o.size };
      return { ...planned(spot.size, o.walls), f: spot.f };
    },
    pose: (me, rough, { value: { f } }) => (f ? Fr.then(f, rough) : K.origin.rest(me, rough)),
    tell: ({ size, walls, rise, over, spaces }) => ({ size, inside: spaces.inside.size, walls: Object.keys(walls), rise, overhang: over }),
    measure: (p, { value: { spaces } }) => [["left", "right"], ["top", "bottom"], ["front", "back"]].flatMap(([a, b], i) => {
      if (!p.walls[a] || !p.walls[b]) return [];
      const at = (side, s) => { const w = p.walls[side], f = w.local(); return f.t[i] + s * f.s * w.sup(Fr.dirBack(f, Fr.ID.m[i].map((x) => x * s))); };
      const expected = spaces.inside.size[i], actual = at(a, -1) - at(b, 1);
      return [{ what: "inside " + ["width", "height", "depth"][i], expected, actual, error: Math.abs(actual - expected), unit: "m" }];
    }),
    merge: (data, change) => ({ ...data, ...change, ...(change.walls && { walls: Object.fromEntries(Object.entries({ ...data.walls, ...change.walls }).map(([k, w]) => [k, { ...data.walls[k], ...(typeof w === "number" ? { thick: w } : w) }])) }) }),
  });
  K.law("wall", {
    tied: ["size"],
    solve: ({ side }, { frame }, { of }) => of(frame).walls[side],
    apply: (p, op) => K.resizeBox(p, op.value.span),
    pose: (me, rough, op) => ({ ...rough, t: op.value.center }),
    tell: ({ span }, { refs, data }) => ({ thick: refs.frame.data.walls[data.side].thick, size: span }),
    measure: (p, { value: { span, center } }) => K.roomChecks(p, { ...Fr.ID, t: center }, span, true),
  });
  K.openSpaces = (host, cell) => {
    const resolve = (name) => K.room(new K.Cell("space", { name }, { host: cell }, { owner: host }), { name, attach: true });
    Object.defineProperties(host, {
      region: { value: resolve, configurable: true },
      inside: { get: () => resolve("inside"), configurable: true },
      wall: { configurable: true, value: (side) => {
        if (!host.walls || !SIDES.includes(side) || !host.walls[side]) throw new Error("No wall on " + side);
        return host.walls[side];
      } },
    });
    return host;
  };
  const frame = API.frame = (...args) => {
    const [name, o] = K.specArgs(args, "frame");
    K.options(o, ["size", "height", "depth", "between", "below", "gap", ...SIDES, "mat", "tags", "key", "float", "through"], "frame");
    const { between, below, height, depth, gap, size } = o;
    if (size !== undefined && [between, height, depth, gap, below].some((x) => x !== undefined)) throw new Error("Use either frame size or between, below, height and depth");
    if (size === undefined && (!Array.isArray(between) || between.length !== 2 || !between.every((p) => p instanceof Piece) || !(below instanceof Piece))) throw new Error("frame between requires two posts and below: top");
    const specs = {}, walls = {}, parts = {};
    for (const side of SIDES) if (o[side] != null && o[side] !== false) specs[side] = panelSpec(o[side], side);
    const sides = Object.keys(specs);
    if (!sides.length) throw new Error("A frame requires at least one board");
    for (const side of sides) {
      const { thick, up, overhang } = specs[side];
      walls[side] = JSON.parse(JSON.stringify({ thick, up, overhang }));
    }
    const data = size ? { size: dims(size, 3, "frame size"), walls } : { height, depth, gap: gap ?? 0, walls };
    const order = ["top", "left", "right", "bottom", "front", "back"].filter((side) => specs[side]);
    for (const side of order) parts[side] = K.blankBoard(specs[side], [0, 1, 2].map((i) => (i === K.axisOfFace(side) ? specs[side].thick : 1)));
    const { key, tags, mat, float, through } = o, host = API.group(name, order.map((side) => parts[side]), { key, tags, mat, float, through });
    Object.defineProperty(host, "walls", { value: Object.freeze(parts) });
    const op = relate(host, "frame", data, size ? {} : { between: [...between], below }, { still: !!size, owner: host });
    for (const side of order) relate(parts[side], "wall", { side }, { frame: op });
    return K.openSpaces(host, op);
  };
  const tray = API.tray = (...args) => {
    const [name, o] = K.specArgs(args, "tray");
    K.options(o, ["wall", "bottom", "front", "size", "mat", "tags", "key", "float", "through"], "tray");
    const { wall, bottom = wall, front = wall, size, ...rest } = o;
    const build = ({ width, height, depth }) => frame(name, { ...rest, size: [width, height, depth], left: wall, right: wall, back: wall, bottom, front });
    if (!size) return build;
    const [width, height, depth] = dims(size, 3, "tray size");
    return build({ width, height, depth });
  };
  const shell = API.shell = (...args) => {
    const [name, { wall, open = "top", ...o }] = K.specArgs(args, "shell"), skip = [].concat(open);
    skip.forEach(K.axisOfFace);
    return frame(name, { ...Object.fromEntries(SIDES.filter((k) => !skip.includes(k)).map((k) => [k, wall])), ...o });
  };
  for (const [title, make] of Object.entries({ frame, tray, shell })) make.define = (o) => K.define(make, o, title);
  K.sizeable = (p) => K.relations(p).find((op) => ["frame", "layout"].includes(op.kind) && op.data.size);
})();

"use strict";
(() => {
  const { V, Fr, X, Y, Z, Piece, dim, dims, signed, relate } = K;
  const unit = (d, label) => {
    if (!Array.isArray(d) || d.length !== 3 || !d.every(Number.isFinite) || V.len(d) < 1e-8) throw new Error(label + " requires a nonzero direction");
    return V.norm(d);
  };
  const at = (x, space) => {
    if (x === API.ground) throw new Error("ground is a plane; use support(at, { to: ground })");
    if (x == null) throw new Error("Missing span endpoint");
    return K.steady(K.spot(x, "mid0"), space).p;
  };
  const trimmed = (trim = 0) => {
    if (Array.isArray(trim) && trim.length !== 2) throw new Error("trim expects a length or a pair");
    return (Array.isArray(trim) ? trim : [trim, trim]).map((v) => signed(v, "trim"));
  };
  const faced = (o, room, space) => {
    const { f, size, axis: i, way } = K.roomIn(room, space), c = o.offset ? K.offset(o.offset, () => 0, "span offset") : [0, 0, 0];
    if (o.align) {
      const j = K.axisOfFace(o.align);
      if (i === j) throw new Error("Span alignment must be across its length");
      const reach = o.section ? o.section[j === (i === 1 ? 2 : 1) ? 1 : 0] / 2 : Math.max(o.radius, o.top ?? 0);
      c[j] += K.WORDS[o.align][j] * (size[j] / 2 - reach - dim(o.gap ?? 0, "gap", true));
    }
    if (c[i]) throw new Error("Span offset cannot change the length");
    const end = (s) => Fr.point(f, c.map((x, j) => (j === i ? s * size[i] * way / 2 : x)));
    return [end(-1), end(1), Fr.dir(f, i === 1 ? Z : Y)];
  };
  const endpoints = (o, { a, b, below, room }, space) => {
    const [from, to, up] = room ? faced(o, room, space) : [at(a, space), at(b, space)];
    const y = unit(V.sub(to, from), "Span"), [left, right] = trimmed(o.trim);
    const start = V.add(from, V.mul(y, left)), end = V.sub(to, V.mul(y, right)), length = dim(V.dot(y, V.sub(end, start)), "span after trim");
    let front = o.front ?? up ?? (Math.abs(y[1]) > 0.98 ? Z : Y);
    if (below) {
      if (!(below instanceof Piece) || Math.abs(y[1]) > 1e-6) throw new Error("below requires a horizontal beam and a top piece");
      const underside = below.bottom.find(space);
      if (Math.abs(underside.n[1]) < 0.999999) throw new Error("below requires a horizontal bottom");
      start[1] = end[1] = underside.p[1] - o.section[1] / 2 - dim(o.gap ?? 0, "beam gap", true);
      front = Y;
    }
    const z = V.flat(unit(front, "front"), y);
    if (V.len(z) < 1e-7) throw new Error("Span front must not be parallel to its axis");
    return { start, end, length, m: Fr.basis(y, V.turn(z, y, signed(o.spin ?? 0, "spin"))) };
  };
  const plane = (to, space) => {
    if (to === undefined || to === API.ground) return { p: [0, 0, 0], n: Y, level: true };
    if (typeof to === "number") return { p: [0, signed(to, "support elevation"), 0], n: Y, level: true };
    if (to instanceof K.Room) throw new Error("Choose a side of the region: support(at, { to: region.at(\"bottom\") })");
    const body = to instanceof Piece, face = body ? null : K.faceOf(to), piece = body ? to : face.piece, f = piece ? piece.seen(space) : Fr.ID;
    if (body || !face.flat) return { body: piece, f, n: body ? null : V.norm(Fr.dir(f, K.faceNormal(face))) };
    return { p: Fr.point(f, face.t), n: V.norm(Fr.dir(f, K.faceNormal(face))) };
  };
  const support = (o, { at: anchor, to }, space) => {
    const { splay = 0, sink = 0, along } = o;
    if (!Number.isFinite(splay) || Math.abs(splay) >= 90) throw new Error("splay must be between -90 and 90 degrees");
    const spot = K.spot(anchor, "mid0"), a = spot.find(space), goal = plane(o.to ?? to, space);
    const down = along === undefined ? (!goal.n || Math.abs(goal.n[1]) > 0.5 ? [0, -1, 0] : V.mul(goal.n, -1)) : along === "normal" ? V.norm(a.n) : unit(K.WORDS[along] ?? along, "support along"), up = V.mul(down, -1);
    const end = V.add(a.p, V.mul(up, dim(sink, "sink", true))), outward = o.outward ?? a.radial;
    if (splay && !outward) throw new Error("splay needs a ring/corner anchor or an explicit outward direction");
    const side = V.flat(outward ?? a.m[2], up), d = splay ? unit(side, "outward") : X;
    const y = V.sub(V.mul(up, API.cosd(splay)), V.mul(d, API.sind(splay))), front = a.m[2];
    const m = Fr.basis(y, Math.abs(V.dot(front, y)) < 0.99 ? front : Math.abs(y[2]) < 0.9 ? Z : X);
    let hit = goal;
    if (goal.body) {
      const from = Fr.pointBack(goal.f, end), ray = V.norm(Fr.dirBack(goal.f, V.mul(y, -1))), [h] = K.castOn(goal.body, [[...from, ...ray]]);
      if (!h) throw new Error("This support never reaches " + K.say(goal.body) + ". Move the anchor or set along");
      hit = { p: Fr.point(goal.f, h.p), n: V.norm(Fr.dir(goal.f, h.n)) };
    }
    const meet = V.dot(y, hit.n);
    if (Math.abs(meet) < 0.05) throw new Error("This support runs parallel to its target");
    const n = meet > 0 ? hit.n : V.mul(hit.n, -1), sole = o.section ? (Math.abs(V.dot(m[0], n)) * o.section[0] + Math.abs(V.dot(m[2], n)) * o.section[1]) / 2 : o.radius * Math.sqrt(Math.max(0, 1 - meet * meet));
    const length = dim((V.dot(V.sub(end, hit.p), n) - sole) / Math.abs(meet), "support length");
    return { start: V.sub(end, V.mul(y, length)), end, length, m, floor: { p: hit.p, n } };
  };
  K.longBoxes = new WeakSet();
  K.resizeRod = (p, { radius, top, height }) => {
    const c = K.core(p), r = top === undefined ? radius : [radius, top], raw = [[0, 0, 0], [0, height, 0]];
    if (JSON.stringify([c.spec.r, c.raw]) === JSON.stringify([r, raw])) return;
    const was = c.spec;
    c.spec = { ...was, r };
    K.pathOf(c, raw);
    if (c.born) c.born = { ...c.born, args: [{ ...c.born.args[0], radius, top, height }] };
    for (let g = p.stood; g; g = g.stood) if (g.spec === was) Object.assign(g, { spec: c.spec, born: c.born });
    K.touch(p);
  };
  const apply = (p, { data, value: { length } }) => (data.section ? K.resizeBox(p, [data.section[0], length, data.section[1]]) : K.resizeRod(p, { ...data, height: length }));
  const pose = (me, rough, { data, value: { start, end, m } }) => ({ ...rough, t: data.section ? V.mix(start, end, 0.5) : start, m });
  const tell = ({ length }) => ({ length, derived: ["length", "orientation", "center"] });
  const measure = (p, { data, value: goal }) => {
    const f = p.local(), h = K.solidOf(p).extent[1], low = data.section ? -h / 2 : 0, a = Fr.point(f, [0, low, 0]), b = Fr.point(f, [0, low + h, 0]);
    const out = [["start", V.len(V.sub(a, goal.start))], ["end", V.len(V.sub(b, goal.end))]].map(([what, error]) => ({ what, expected: 0, actual: error, error, unit: "m" }));
    if (!goal.floor) return out;
    const { p: q, n } = goal.floor, gap = V.dot(V.sub(f.t, q), n) - f.s * p.sup(Fr.dirBack(f, V.mul(n, -1)));
    return [...out, { what: "contact", expected: 0, actual: gap, error: Math.abs(gap), unit: "m" }];
  };
  const shared = { apply, pose, tell, measure, sizes: ["radius", "top"], tied: ["size", "height"] };
  K.law("span", { ...shared, as: "between", fields: ["section", "radius", "top", "trim", "spin", "gap", "front", "align", "offset"], solve: (o, refs, { space }) => endpoints(o, refs, space) });
  K.law("support", { ...shared, fields: ["section", "radius", "top", "splay", "sink", "outward", "along", "to"], solve: (o, refs, { space }) => support(o, refs, space) });
  const clean = (o) => Object.fromEntries(Object.entries(o).filter(([, v]) => v !== undefined));
  const build = (name, shape, opts, kind, data, refs) => {
    const { section, radius, top, ...style } = opts, p = section ? API.box(name, { ...style, size: [section[0], 1, section[1]] }) : API.rod(name, { ...style, radius, top, height: 1 });
    if (section) K.longBoxes.add(p);
    relate(p, kind, clean({ shape, section, radius, top, ...data }), clean(refs));
    return p;
  };
  const make = (name, shape, opts) => {
    if (shape !== "rod") opts = { ...opts, section: dims(opts?.section, 2, "section") };
    else dim(opts?.radius, "rod radius");
    const construct = (a, b, options = {}) => {
      K.options(options, ["below", "gap", "trim", "spin", "front", "align", "offset"], "between");
      const { below, ...more } = options;
      if (a == null || b == null) throw new Error("Missing span endpoint");
      if (a === API.ground || b === API.ground) throw new Error("ground is a plane; use support(at, { to: ground })");
      if (more.align || more.offset) return build(name, shape, opts, "span", more, { a, b, room: K.between(a, b) });
      if (more.gap && !below || below && !opts.section) throw new Error("Use gap with below or align on a beam");
      return build(name, shape, opts, "span", more, { a, b, below });
    };
    const stand = (anchor, options = {}) => {
      if (anchor == null || anchor === API.ground) throw new Error("Specify a support mounting point");
      K.options(options, ["splay", "sink", "outward", "to", "along"], "support");
      const { to = API.ground, ...more } = options;
      return build(name, shape, opts, "support", { ...more, ...(typeof to === "number" ? { to } : { plane: to === API.ground ? "ground" : "face" }) }, { at: anchor, ...(typeof to !== "number" && { to }) });
    };
    const recipe = Object.freeze({
      between: construct,
      support: stand,
      from: (a) => ({ to: (b, o) => (a === API.ground ? stand(b, o) : construct(a, b, o)) }),
      along: (path, o) => K.runAlong(name, opts, path, o),
      derive: (more) => make(name, shape, { ...opts, ...more }),
    });
    return K.markRecipe(recipe, { make: API[shape], title: shape, defaults: opts });
  };
  for (const shape of ["beam", "post"]) {
    const fn = API[shape] = (...args) => {
      const [name, opts] = K.specArgs(args, shape);
      return make(name, shape, opts);
    };
    fn.define = (o) => K.define(fn, o, shape);
  }
  K.law("corners", {
    fields: ["from", "to"],
    tied: ["size"],
    solve: ({ from, to }) => ({ size: V.sub(from, to).map(Math.abs), center: V.mix(from, to, 0.5) }),
    apply: (p, op) => K.resizeBox(p, dims(op.value.size, 3, "box span")),
    pose: (me, rough, op) => ({ ...rough, t: op.value.center }),
    tell: () => ({ derived: ["size", "center"] }),
    measure: (p, { value }) => K.roomChecks(p, { ...Fr.ID, t: value.center }, value.size, true),
  });
  K.constructors.push(() => {
    const { box, rod } = API;
    API.box = (...args) => {
      const [name, opts] = K.specArgs([...args], "box");
      if (opts?.from === undefined && opts?.to === undefined) return box(...args);
      const { from, to, ...other } = opts;
      if (other.size !== undefined || !Array.isArray(from) || !Array.isArray(to)) throw new Error("box requires size or two opposite corners from and to");
      const p = box(name, { ...other, size: [1, 1, 1] });
      relate(p, "corners", { from: K.vec(from, "from"), to: K.vec(to, "to") });
      return p;
    };
    API.rod = (...args) => {
      const [name, o] = K.specArgs([...args], "rod");
      return o?.radius !== undefined && o.height === undefined ? make(name, "rod", o) : rod(...args);
    };
  });
})();

"use strict";
(() => {
  const { Fr, V, Piece, Spot, Anchor, dim, relate } = K;
  const info = new WeakMap(), member = new WeakMap();
  const countOf = K.patternCount = (n) => {
    if (!Number.isInteger(n) || n < 1 || n > 100000) throw new Error("Pattern count must be an integer from 1 to 100000");
    return n;
  };
  K.law("edge", { plain: true });
  K.memberOf = (p) => member.get(p);
  K.joinPattern = (p, at) => member.set(p, at);
  const link = (p, a, b, data) => {
    if (p instanceof Piece) relate(p, "edge", data, { ends: [a, b].filter((x) => x instanceof Piece || x instanceof Spot) });
    return p;
  };
  const many = (fn, who) => {
    if (typeof fn !== "function") throw new Error(who + " expects a callback");
    return fn;
  };
  const anchored = (l, who) => {
    if (!l.length || !l.every((x) => x instanceof Anchor)) throw new Error(who + " needs a pattern of positions, before map creates parts");
    const owner = K.cellOf(l[0]).owner;
    if (l.some((x) => K.cellOf(x).owner !== owner)) throw new Error(who + " needs positions on one part");
    return owner;
  };
  class Pattern extends Array {
    static get [Symbol.species]() { return Array; }
    get kind() { return info.get(this).kind; }
    get closed() { return info.get(this).closed; }
    get first() { return this[0]; }
    get last() { return this[this.length - 1]; }
    map(fn, self) {
      const all = this, out = Array.prototype.map.call(this, (a, i) => {
        const item = fn.call(self, a, i, all), at = a instanceof Anchor ? K.cellOf(a) : undefined;
        for (const p of item instanceof Piece ? [item] : []) if (at) member.set(p, { cell: at, index: a.index, count: all.length });
        return item;
      });
      const next = pattern(out, { ...info.get(this) });
      return out.length && out.every((x) => x === undefined) ? K.made("map", next) : next;
    }
    pick(list) {
      const { at, sides, ...rest } = info.get(this);
      return pattern(list.map((i) => this[i]), { ...rest, at: at && list.map((i) => at[i]) });
    }
    filter(fn, self) { return this.pick(Array.from(this.keys()).filter((i) => fn.call(self, this[i], i, this))); }
    slice(a, b) { const l = Array.from(this.keys()).slice(a, b), next = this.pick(l); if (l.length < this.length) info.get(next).closed = false; return next; }
    reverse() { return this.pick(Array.from(this.keys()).reverse()); }
    rotate(n = 1) { const l = Array.from(this.keys()), k = ((n % l.length) + l.length) % l.length; return this.pick([...l.slice(k), ...l.slice(0, k)]); }
    alternate(...fns) {
      if (Number.isInteger(fns[0]) && fns.length === 1) return Array.from({ length: countOf(fns[0]) }, (_, k) => this.filter((_, i) => i % fns[0] === k));
      fns.forEach((fn) => many(fn, "alternate"));
      if (fns.length < 2) throw new Error("alternate expects a count, or two or more callbacks to take turns");
      return this.map((x, i, all) => fns[i % fns.length](x, i, all));
    }
    edges(o, fn) {
      const go = many(fn ?? o, "edges"), { sides = [], closed, at } = info.get(this), skip = fn && o?.except != null ? [].concat(o.except) : [];
      if (skip.some((x) => !sides.includes(x) && !Number.isInteger(x))) throw new Error("Unknown edge in except");
      const ties = at ? this.links() : Array.from({ length: closed && this.length > 2 ? this.length : this.length - 1 }, (_, i) => [i, (i + 1) % this.length]);
      const out = ties.flatMap(([a, b], i) => (skip.includes(sides[i] ?? i) || skip.includes(i) ? [] : [link(go(this[a], this[b], i, sides[i]), this[a], this[b], { closed, index: i, count: this.length, side: sides[i] })]));
      return pattern(out, { kind: "edges", closed: closed && !skip.length });
    }
    links() {
      const { at } = info.get(this), key = (r, c) => r + "," + c, where = new Map(at.map(([r, c], i) => [key(r, c), i]));
      return at.flatMap(([r, c], i) => [key(r, c + 1), key(r + 1, c)].filter((k) => where.has(k)).map((k) => [i, where.get(k)]));
    }
    neighbors(i) {
      const { at, closed } = info.get(this), n = this.length;
      if (at) return this.links().filter((l) => l.includes(i)).map(([a, b]) => this[a === i ? b : a]);
      return [...new Set([i - 1, i + 1].map((k) => (closed ? (k + n) % n : k)))].filter((k) => k >= 0 && k < n && k !== i).map((k) => this[k]);
    }
    opposite(i) {
      const n = this.length;
      if (!this.closed || n % 2) throw new Error("opposite needs a closed pattern with an even count");
      return this[(i + n / 2) % n];
    }
    get rows() { return lines(this, 0); }
    get columns() { return lines(this, 1); }
    get boundary() {
      const { at, closed } = info.get(this);
      if (!at) return closed ? this.pick([...this.keys()]) : this.pick(this.length > 1 ? [0, this.length - 1] : [...this.keys()]);
      const [r, c] = [0, 1].map((k) => [Math.min(...at.map((x) => x[k])), Math.max(...at.map((x) => x[k]))]);
      return this.filter((_, i) => r.includes(at[i][0]) || c.includes(at[i][1]));
    }
    pairs(fn) { return API.pairs(this, fn); }
    loop(o, fn) { return API.loop(this, o, fn); }
    transform(o) {
      K.options(o, ["shift", "spin", "scale"], "transform");
      const owner = anchored(this, "transform");
      return placed("moved", { shift: o.shift, spin: o.spin ?? 0, scale: o.scale ?? 1 }, { from: [...this] }, owner, info.get(this));
    }
    mirror(across = "left") {
      if (!["left", "right", "front", "back", "top", "bottom"].includes(across)) throw new Error("mirror expects left, front or top: the direction to reflect");
      const n = this.length, { kind } = info.get(this), twins = Array.from({ length: n }, (_, i) => [i, n + i]);
      if (this.every((x) => x instanceof Piece)) return pattern([...this, ...Array.from(this, (p) => K.reflected(p, across))], { kind: "mirror", closed: false, twins });
      const owner = anchored(this, "mirror"), far = placed("mirrored", { across }, { from: [...this] }, owner, { kind, closed: false });
      return pattern([...this, ...far], { kind: "mirror", closed: false, twins });
    }
    project(target, along = "down") {
      const owner = target instanceof Piece ? target : target instanceof Spot ? target.piece : null, d = K.WORDS[along] ?? along;
      anchored(this, "project");
      if (!owner || !Array.isArray(d)) throw new Error("project(part, \"down\") casts these positions onto a part along a direction");
      return placed("projected", { along: V.norm(d) }, { from: [...this], target: owner }, owner, info.get(this));
    }
    get twins() { return (info.get(this).twins ?? []).map(([a, b]) => [this[a], this[b]]); }
    cross(other, fn) {
      if (!Array.isArray(other) || !other.length) throw new Error("cross expects another pattern");
      const at = [...this.keys()].flatMap((r) => Array.from(other, (_, c) => [r, c]));
      if (fn) return pattern(at.map(([r, c]) => many(fn, "cross")(this[r], other[c], r, c)), { kind: "grid", closed: false, at });
      const owner = anchored(this, "cross");
      anchored(other, "cross");
      return placed("crossed", {}, { a: [...this], b: [...other] }, owner, { kind: "grid", closed: false, at });
    }
    set(change) {
      const cell = this.length && K.cellOf(this[0]);
      if (!cell || this.some((x) => !(x instanceof Anchor))) throw new Error("set edits a pattern of positions, e.g. mounts.set({ radius: \"70%\" })");
      K.reviseCell(cell, change);
      return this;
    }
  }
  const lines = (p, k) => {
    const { at } = info.get(p);
    if (!at) throw new Error("This pattern has no rows and columns");
    return [...new Set(at.map((x) => x[k]))].sort((a, b) => a - b).map((n) => { const next = p.filter((_, i) => at[i][k] === n); Object.assign(info.get(next), { at: undefined, kind: "line" }); return next; });
  };
  const pattern = K.pattern = (list, how) => {
    const p = new Pattern();
    for (const x of list) p.push(x);
    info.set(p, how);
    for (const [i, s] of (how.sides ?? []).entries()) Object.defineProperty(p, s, { get: () => [p[i], p[(i + 1) % p.length]] });
    return p;
  };
  K.Pattern = Pattern;
  const placed = K.placedPattern = (kind, data, refs, owner, how) => {
    const cell = new K.Cell(kind, data, refs, { owner });
    return pattern(cell.value.items.map((_, i) => new Anchor(cell, i)), { ...how, kind: how?.kind ?? kind });
  };
  const listed = (l, who) => {
    if (!Array.isArray(l)) throw new Error(who + " expects an array and a callback");
    return pattern(l, { kind: "line", closed: false });
  };
  API.pairs = (list, fn) => listed(list, "pairs").edges(fn);
  API.cycle = (list, fn) => { const l = listed(list, "cycle"); info.get(l).closed = true; return l.edges(fn); };
  API.loop = (list, o, fn) => {
    if (typeof o === "function") return API.cycle(list, o);
    const t = o?.along;
    if (!(Number.isFinite(t) && t >= 0 && t <= 1)) throw new Error("loop along must be between 0 and 1");
    return API.cycle(list, (a, b, i) => fn(a.along(t), b.along(t), i));
  };

  const mount = (face, unit) => {
    const it = K.faceOf(face), { s, size, mid } = K.faceFrame(it, unit), [u, v] = K.faceAxes(it), lift = it.piece ?? null;
    return { it, size, mid, owner: lift, make: (x, y, from = [0, 0]) => ({ ...K.onFace(it, x / s, y / s), radial: V.norm(V.add(V.mul(it.m[u], x - from[0]), V.mul(it.m[v], y - from[1])), it.m[v]) }) };
  };
  K.law("ring", { fields: ["radius", "from", "span"], fixed: { count: "the number of positions" }, solve({ count, radius, from, span }, { face }, { unit }) {
    const { it, size, make } = mount(face, unit), r = dim(K.amount(radius, Math.min(...size) / 2, "ring"), "ring radius", true), closed = Math.abs(span) === 360;
    if (!Number.isFinite(from) || !Number.isFinite(span) || !span || Math.abs(span) > 360) throw new Error("Invalid ring angle or span");
    return { normal: K.faceNormal(it), items: Array.from({ length: count }, (_, i) => { const a = from + span * i / (closed ? count : Math.max(1, count - 1)); return make(r * API.sind(a), r * API.cosd(a)); }) };
  } });
  API.ring = (face, o) => {
    K.options(o, ["count", "radius", "from", "span"], "ring");
    const { count, radius = "100%", from = 0, span = 360 } = o;
    return placed("ring", { count: countOf(count), radius, from, span }, { face }, K.faceOf(face).piece, { kind: "ring", closed: Math.abs(span) === 360 });
  };
  K.law("corners-of", { fields: ["inset"], as: "corners", solve({ inset }, { face }, { unit }) {
    const { it, size, mid, make } = mount(face, unit), [x, y] = Array.isArray(inset) ? inset : [inset, inset], k = it.disc ? Math.SQRT1_2 : 1;
    const a = size[0] / 2 * k - dim(x, "inset", true), b = size[1] / 2 * k - dim(y, "inset", true);
    if (!(a > 0 && b > 0)) throw new Error("Corner inset exceeds half the surface size");
    return { items: [[a, b], [-a, b], [-a, -b], [a, -b]].map(([x, y]) => make(mid[0] + x, mid[1] + y, mid)) };
  } });
  const corners = (face, o = {}) => {
    K.options(o, ["inset"], "corners");
    const it = K.faceOf(face), [u, v] = K.faceAxes(it), box = K.facesOfBox;
    return placed("corners-of", { inset: o.inset ?? 0 }, { face }, it.piece, { kind: "corners", closed: true, sides: [box[v], box[u + 3], box[v + 3], box[u]] });
  };
  const gridLines = (width, height, { rows, columns, gap = 0 }) => {
    dim(gap, "grid gap", true);
    const w = dim((width - gap * (columns - 1)) / columns, "cell width"), h = dim((height - gap * (rows - 1)) / rows, "cell height");
    const x = (i) => (columns - 1 - 2 * i) * (w + gap) / 2, y = (i) => (rows - 1 - 2 * i) * (h + gap) / 2, cells = [], vertical = [], horizontal = [];
    for (let j = 0; j < rows; j++) for (let i = 0; i < columns; i++) cells.push([x(i), y(j), w, h]);
    if (gap > 0) {
      for (let i = 1; i < columns; i++) vertical.push([x(i - 0.5), 0, gap, height]);
      for (let j = 1; j < rows; j++) for (let i = 0; i < columns; i++) horizontal.push([x(i), y(j - 0.5), w, gap]);
    }
    return { cells, vertical, horizontal };
  };
  K.law("grid", { fields: ["gap", "depth"], fixed: { rows: "the number of cells", columns: "the number of cells" }, solve(o, { face, from }, { of, unit }) {
    if (from) {
      const v = of(from), l = gridLines(v.size[0], v.size[1], o), part = ([x, y, w, h]) => ({ f: { ...v.f, t: Fr.point(v.f, [x, y, 0]) }, size: [w, h, v.size[2]], axis: 2, normal: v.normal });
      return Object.fromEntries(Object.entries(l).map(([k, c]) => [k, c.map(part)]));
    }
    const { it, size, mid, make } = mount(face, unit), { f } = K.faceFrame(it, unit), [u, v] = K.faceAxes(it), l = gridLines(size[0], size[1], o);
    const part = ([x, y, w, h]) => {
      const at = [0, 0, 0], span = [0, 0, 0], normal = [0, 0, 0];
      normal[it.axis] = it.sign;
      at[it.axis] = it.sign * o.depth / 2; at[u] = mid[0] + x; at[v] = mid[1] + y;
      span[it.axis] = o.depth; span[u] = w; span[v] = h;
      return { f: { ...f, t: Fr.point(f, at) }, size: span, axis: it.axis, normal };
    };
    return { ...Object.fromEntries(Object.entries(l).map(([k, c]) => [k, c.map(part)])), items: l.cells.map(([x, y]) => make(mid[0] + x, mid[1] + y, mid)) };
  } });
  const grid = (cell, { rows, columns }, meta, anchors) => {
    const at = Array.from({ length: rows * columns }, (_, i) => [Math.floor(i / columns), i % columns]), { owner } = cell;
    const rooms = (list, how) => pattern(cell.value[list].map((_, index) => K.room(new K.Cell("cell", { index, list }, { from: cell }, { owner }), meta)), how);
    const cells = rooms("cells", { kind: "grid", closed: false, at }), line = { kind: "line", closed: false };
    return { cells, rows: cells.rows, columns: cells.columns, boundary: cells.boundary, vertical: rooms("vertical", line), horizontal: rooms("horizontal", line), ...(anchors && { anchors: pattern(cells.map((_, i) => new Anchor(cell, i)), { kind: "grid", closed: false, at }) }) };
  };
  const gridded = (o, who) => {
    K.options(o, ["rows", "columns", "gap", "depth"], who);
    countOf(countOf(o.rows) * countOf(o.columns));
    return { rows: o.rows, columns: o.columns, gap: o.gap ?? 0 };
  };
  K.gridRooms = (r, o) => grid(K.roomAfter(r, "grid", gridded(o, "grid")), o, { name: r.name });
  API.gridOn = (face, o) => grid(new K.Cell("grid", { ...gridded(o, "gridOn"), depth: dim(o.depth ?? 0.01, "grid depth") }, { face }, { owner: K.faceOf(face).piece }), o, {}, true);

  const itemOf = (x, unit, space) => {
    const it = K.cellOf(x).at(unit, space).items[x.index], { owner } = K.cellOf(x);
    return { ...it, p: V.add(it.p, V.mul(x.off3, owner ? unit / K.scaleOf(owner) : 1)) };
  };
  const middle = (l) => V.mul(l.reduce((s, it) => V.add(s, it.p), [0, 0, 0]), 1 / l.length);
  K.law("moved", { loose: true, fields: ["shift", "spin", "scale"], solve({ shift, spin, scale }, { from }, { unit, cell, space }) {
    const l = from.map((x) => itemOf(x, unit, space)), c = middle(l), k = cell.owner ? unit / K.scaleOf(cell.owner) : 1, off = V.mul(K.offset(shift, () => 0, "transform", l[0].n), k);
    const turn = (v, n) => V.turn(v, n, spin);
    return { items: l.map((it) => ({ ...it, p: V.add(V.add(c, V.mul(turn(V.sub(it.p, c), l[0].n), scale)), off), n: turn(it.n, l[0].n), radial: it.radial && turn(it.radial, l[0].n) })) };
  } });
  K.law("mirrored", { loose: true, solve({ across }, { from }, { unit, cell, space }) {
    const d = K.WORDS[across], mid = cell.owner ? cell.owner.mid : [0, 0, 0], flip = (v) => V.sub(v, V.mul(d, 2 * V.dot(v, d)));
    return { items: from.map((x) => { const it = itemOf(x, unit, space); return { ...it, p: V.add(mid, flip(V.sub(it.p, mid))), n: flip(it.n), radial: it.radial && flip(it.radial) }; }) };
  } });
  K.law("projected", { fields: ["along"], solve({ along }, { from, target }, { unit, space }) {
    const from2 = from.map((x) => { const { p } = x.find(space); return [...p, ...V.norm(Fr.dirBack(target.seen(null), along))]; }), hits = K.castOn(target, from2);
    if (hits.some((h) => !h)) throw new Error("project: " + hits.filter((h) => !h).length + " of " + hits.length + " positions miss " + K.say(target));
    return { items: hits.map((h) => ({ p: h.p, n: V.norm(h.n) })), unit };
  } });
  K.law("crossed", { loose: true, solve: (_, { a, b }, { unit, space }) => {
    const [l, r] = [a, b].map((q) => q.map((x) => itemOf(x, unit, space))), c = middle(r);
    return { items: l.flatMap((it) => r.map((q) => ({ ...it, p: V.add(it.p, V.sub(q.p, c)) }))) };
  } });
  K.law("line", { loose: true, fields: ["inset"], fixed: { count: "the number of positions" }, solve({ along, count, ends, inset = 0 }, { face, a, b }, { unit, space }) {
    const t = (i) => (count === 1 ? 0.5 : ends ? i / (count - 1) : (i + 1) / (count + 1));
    if (!face) {
      const [p, q] = [a, b].map((x) => K.spot(x, "mid0").find(space));
      return { items: Array.from({ length: count }, (_, i) => ({ p: V.mix(p.p, q.p, t(i)), n: V.norm(V.mix(p.n, q.n, t(i))) })) };
    }
    const { it, size, mid, make } = mount(face, unit), d = K.WORDS[along], axes = K.faceAxes(it), k = axes.findIndex((i) => Math.abs(V.dot(it.m[i], d)) > 0.7);
    if (k < 0) throw new Error("line along must lie in the face");
    const way = Math.sign(V.dot(it.m[axes[k]], d)), long = dim(size[k] - 2 * inset, "line length");
    return { items: Array.from({ length: count }, (_, i) => { const at = [...mid]; at[k] += way * long * (t(i) - 0.5); return make(at[0], at[1], mid); }) };
  } });
  API.line = (a, b, o) => {
    const face = o === undefined, set = face ? b : o, { owner } = face ? { owner: K.faceOf(a).piece } : { owner: undefined };
    K.options(set, ["count", "spacing", "ends", "along", "inset"], "line");
    const { spacing, ends = true, along = "right", inset } = set;
    if ((set.count === undefined) === (spacing === undefined)) throw new Error("line needs either count or spacing");
    const span = face ? (() => { const it = K.faceOf(a), i = K.faceAxes(it).findIndex((k) => Math.abs(V.dot(it.m[k], K.WORDS[along])) > 0.7); return K.faceFrame(it).size[Math.max(0, i)] - 2 * (inset ?? 0); })() : K.glance(() => V.len(V.sub(K.spot(a, "mid0").find(null).p, K.spot(b, "mid0").find(null).p)));
    const count = countOf(set.count ?? Math.max(1, Math.round(span / dim(spacing, "spacing")) + (ends ? 1 : -1)));
    return placed("line", { along: face ? along : undefined, count, ends, inset }, face ? { face: a } : { a, b }, owner, { kind: "line", closed: false });
  };
  K.constructors.push(() => {
    const was = { corners: API.corners, around: API.around, row: API.row, scatter: API.scatter, along: API.along };
    const kept = (l, how) => { const p = pattern(l, how), d = Object.getOwnPropertyDescriptor(l, "none"); return d ? Object.defineProperty(p, "none", d) : p; };
    API.corners = (a, ...args) => (K.isPlace(a) ? corners(a, ...args) : kept(was.corners(a, ...args), { kind: "corners", closed: true, sides: ["front", "right", "back", "left"] }));
    API.around = (a, ...args) => (K.isPlace(a) ? API.ring(a, args[0]).map(args[1]) : kept(was.around(a, ...args), { kind: "ring", closed: Math.abs(a?.span ?? 360) === 360 }));
    API.row = (...args) => kept(was.row(...args), { kind: "line", closed: !!args[0]?.along && K.isContour(args[0].along) });
    API.along = (...args) => kept(was.along(...args), { kind: "line", closed: args[1]?.path === "ring" });
    API.scatter = (...args) => kept(was.scatter(...args), { kind: "free", closed: false });
  });
  K.isPlace = (x) => x instanceof Spot;
})();

"use strict";
(() => {
  const { V, Fr, X, Y, Z, Piece, Spot, dim, relate } = K;
  const long = (l, closed) => { const at = [0]; for (let i = 1; i < l.length + (closed ? 1 : 0); i++) at.push(at[i - 1] + V.len(V.sub(l[i % l.length], l[i - 1]))); return at; };
  const walk = (l, closed, t) => {
    const at = long(l, closed), s = t * at.at(-1);
    let i = 1;
    while (i < at.length - 1 && at[i] < s) i++;
    return V.mix(l[i - 1], l[i % l.length], API.clamp((s - at[i - 1]) / Math.max(1e-15, at[i] - at[i - 1]), 0, 1));
  };
  const fraction = (t) => {
    if (!Number.isFinite(t) || t < 0 || t > 1) throw new Error("Path fraction must be between 0 and 1");
    return t;
  };
  const even = (n) => Array.from({ length: n }, (_, i) => i / (n - 1));
  const curve = (p, q, lift, smooth = true) => {
    const at = (t) => V.add(V.mix(p, q, t), [0, lift(t), 0]);
    return { at, points: even(33).map(at), closed: false, smooth };
  };
  const span = (p, q) => dim(V.len(V.flat(V.sub(q, p), Y)), "horizontal span");
  const find = (x, space) => K.spot(x, "mid0").find(space).p;
  const shaped = { loose: true, path: true };
  K.law("parabola", { ...shaped, fields: ["sag", "rise"], solve({ sag, rise = 0 }, { a, b }, { space }) {
    const p = find(a, space), q = find(b, space), h = sag === undefined ? dim(rise, "rise", true) : -dim(sag, "sag", true);
    span(p, q);
    return curve(p, q, (t) => 4 * h * t * (1 - t));
  } });
  K.law("arc", { ...shaped, fields: ["rise"], solve({ rise }, { a, b }, { space }) {
    const p = find(a, space), q = find(b, space), h = dim(rise, "arc rise"), s = span(p, q);
    if (Math.abs(p[1] - q[1]) > 1e-8) throw new Error("arc requires level ends");
    if (h > s / 2) throw new Error("arc rise exceeds half the span");
    const r = h / 2 + s * s / (8 * h);
    return curve(p, q, (t) => { const x = s * (t - 0.5); return h - x * x / (r + Math.sqrt(Math.max(0, r * r - x * x))); });
  } });
  K.law("polyline", { ...shaped, solve: ({ closed = false, smooth = false }, { through }, { space }) => {
    const l = through.map((x) => find(x, space));
    return { points: smooth ? K.curve(l) : l, closed, smooth: false };
  } });
  K.law("centerline", { ...shaped, solve(_, { piece }) {
    let p = piece, g = Fr.ID;
    while (p.husk) { g = Fr.then(g, p.kids[0].local()); p = p.kids[0]; }
    p = K.core(p);
    const l = p.path ? p.path().map((q) => V.had(q, p.stretch)) : even(2).map((t) => K.walk(p, t).at);
    return { points: l.map((q) => Fr.point(g, q)), closed: false, smooth: false };
  } });
  K.law("border", { ...shaped, solve(_, { region, face }, { of }) {
    const turned = (l, n) => { const area = l.reduce((s, p, i) => V.add(s, V.cross(p, l[(i + 1) % l.length])), [0, 0, 0]); return V.dot(area, n) < 0 ? [...l].reverse() : l; };
    const done = (l, n, round) => {
      const flat = K.contour(turned(l, n)), ring = round ? flat.round(round) : flat;
      return { points: ring.points, normal: ring.normal, closed: true, smooth: false };
    };
    if (face) {
      const it = K.faceOf(face);
      return done(it.outline.map(([x, y]) => K.facePoint(it, x, y)), K.faceNormal(it));
    }
    const { f, size, axis = 2, normal = Fr.ID.m[axis], round, outline } = of(region), [u, v] = [[2, 1], [0, 2], [0, 1]][axis], at = V.mul(V.had(normal, size), 0.5);
    const flat = outline ?? [[1, 1], [-1, 1], [-1, -1], [1, -1]].map(([x, y]) => [x * size[u] / 2, y * size[v] / 2]);
    return done(flat.map(([x, y]) => { const p = [...at]; p[u] += x; p[v] += y; return Fr.point(f, p); }), Fr.dir(f, normal), outline ? 0 : (round ?? 0) * f.s);
  } });
  const ring = (v, fn) => { const l = fn(K.contour(v.points)); return { points: l.points, normal: l.normal, closed: true, smooth: false }; };
  const shift = (l, distance, lift, up) => {
    const n = l.length - 1, way = l.slice(1).map((p, i) => V.norm(V.sub(p, l[i]))), side = way.map((d) => V.norm(V.cross(d, up)));
    return l.map((p, i) => {
      const a = side[Math.max(0, i - 1)], b = side[Math.min(n - 1, i)], k = 1 + V.dot(a, b);
      if (k < 0.125) throw new Error("This path turns too sharply for the offset");
      return V.add(V.add(p, V.mul(V.add(a, b), distance / k)), V.mul(up, lift));
    });
  };
  const upOf = (v) => {
    if (v.normal) return v.normal;
    const way = V.sub(v.points.at(-1), v.points[0]);
    return V.len(V.flat(way, Y)) > 1e-6 * V.len(way) ? Y : Z;
  };
  K.law("offset", { ...shaped, fields: ["distance", "lift"], solve({ distance, lift }, { from }, { of }) {
    const v = of(from);
    return v.closed ? ring(v, (c) => c.offset(distance, lift)) : { points: shift(v.points, distance, lift, upOf(v)), closed: false, smooth: v.smooth };
  } });
  K.law("rounded", { ...shaped, fields: ["radius"], solve: ({ radius, segs }, { from }, { of }) => ring(of(from), (c) => c.round(radius, segs ? { segs } : {})) });
  K.law("stretch", { ...shaped, as: "segment", fields: ["from", "to"], solve({ from: a, to: b }, { from }, { of }) {
    const v = of(from), at = v.at ?? ((t) => walk(v.points, v.closed, t));
    if (v.closed) return { points: K.contour(v.points).segment(a, b), closed: false, smooth: v.smooth };
    const marks = long(v.points), all = marks.at(-1), inner = v.at ? even(33).map((t) => at(API.lerp(a, b, t))).slice(1, -1) : v.points.filter((_, i) => marks[i] / all > a && marks[i] / all < b);
    return { at: v.at && ((t) => v.at(API.lerp(a, b, t))), points: [at(a), ...inner, at(b)], closed: false, smooth: v.smooth };
  } });
  K.law("reversed", { ...shaped, solve: (_, { from }, { of }) => { const v = of(from); return { ...v, at: v.at && ((t) => v.at(1 - t)), points: [...v.points].reverse(), normal: v.normal && V.mul(v.normal, -1) }; } });

  K.pathIn = (path, space) => {
    const cell = K.cellOf(path), { owner } = cell, v = cell.at(K.scaleOf(space ?? null), space ?? null);
    if (!owner) return v;
    const f = owner.seen(space ?? null);
    return { ...v, points: v.points.map((p) => Fr.point(f, p)), normal: v.normal && Fr.dir(f, v.normal), at: v.at && ((t) => Fr.point(f, v.at(t))) };
  };
  const world = (path) => K.glance(() => K.pathIn(path, null));
  class Path {
    get closed() { return world(this).closed; }
    get points() { return world(this).points; }
    get normal() { return upOf(world(this)); }
    get rim() { const { points, closed } = world(this); return closed ? [...points, points[0]] : points; }
    get length() { const { points, closed } = world(this); return long(points, closed).at(-1); }
    get span() { const { points } = world(this); return V.len(V.flat(V.sub(points.at(-1), points[0]), Y)); }
    at(t) { const v = world(this); return (v.at ?? ((k) => walk(v.points, v.closed, k)))(fraction(t)); }
    tangent(t) { return V.norm(V.sub(this.at(Math.min(1, t + 0.00001)), this.at(Math.max(0, t - 0.00001)))); }
    sample(o = {}) {
      const v = world(this);
      if (v.closed) return K.sampleContour(K.contour(v.points), o);
      K.options(o, ["count", "spacing"], "path sample");
      const n = K.patternCount(o.count ?? (o.spacing ? Math.round(this.length / dim(o.spacing, "spacing")) + 1 : 33));
      if (n < 2) throw new Error("Path sampling needs at least two points");
      return even(n).map((t) => this.at(t));
    }
    anchors(o = {}) { return K.stations(this, o); }
    offset(distance, lift = 0) { return next(this, "offset", { distance: K.signed(distance, "offset"), lift: K.signed(lift, "lift") }); }
    round(radius, o = {}) { return next(this, "rounded", { radius: dim(radius, "round radius"), segs: o.segs }); }
    segment(from, to) { return next(this, "stretch", { from: fraction(from), to: fraction(to) }); }
    reverse() { return next(this, "reversed", {}); }
    set(change) {
      K.reviseCell(K.cellOf(this), change);
      return this;
    }
  }
  const made = (kind, data, refs, owner) => {
    const cell = new K.Cell(kind, data, refs, { owner }), path = K.bindCell(new Path(), cell);
    K.glance(() => K.pathIn(path, null));
    return Object.freeze(path);
  };
  const next = (path, kind, data) => made(kind, data, { from: K.cellOf(path) }, K.cellOf(path).owner);
  K.Path = Path;
  const contour = K.isContour;
  K.isContour = (x) => contour(x) || x instanceof Path && x.closed;
  const path = API.path = (x, o = {}) => {
    K.options(o, ["closed", "smooth"], "path");
    if (x instanceof Path) return x;
    if (x instanceof K.Room) return K.roomBorder(x);
    if (x instanceof Piece) return made("centerline", {}, { piece: x }, x);
    if (contour(x)) return made("polyline", { closed: true }, { through: x.points });
    if (x instanceof K.Line && x.sides) return made("polyline", {}, { through: x.ends() }, undefined);
    if (x instanceof K.Edge) return x.face ? x.owner[K.sideWord(x.face)].border : made("polyline", {}, { through: x.points });
    if (x instanceof Spot) return x.border;
    if (!Array.isArray(x) || x.length < 2) throw new Error("path expects points, a long part, a face, a region, an edge or another path");
    return made("polyline", { closed: o.closed, smooth: o.smooth }, { through: [...x] });
  };
  const ends = (kind, keys) => (a, b, o = {}) => {
    K.options(o, keys, kind);
    return made(kind, { ...o }, { a, b });
  };
  const parabola = ends("parabola", ["sag", "rise"]);
  API.parabola = (a, b, o) => {
    if (o?.sag !== undefined && o.rise !== undefined) throw new Error("Choose sag or rise, not both");
    return parabola(a, b, o);
  };
  API.arc = ends("arc", ["rise"]);
  K.roomBorder = (r) => made("border", {}, { region: K.cellOf(r) }, K.cellOf(r).owner);
  Object.defineProperty(Spot.prototype, "border", { get() { return made("border", {}, { face: this }, K.faceOf(this).piece ?? undefined); } });

  K.law("stations", { loose: true, fields: ["start"], fixed: { count: "the number of positions" }, solve({ count, start = 0, ends: whole = true, normal = "up" }, { path: p }, { space }) {
    const v = K.pathIn(p, space), at = v.at ?? ((t) => walk(v.points, v.closed, t)), up = upOf(v);
    const ts = Array.from({ length: count }, (_, i) => (v.closed ? (start + i / count) % 1 : count === 1 ? 0.5 : whole ? i / (count - 1) : (i + 0.5) / count));
    return { items: ts.map((t) => {
      const way = V.norm(V.sub(at(v.closed ? (t + 1e-5) % 1 : Math.min(1, t + 1e-5)), at(v.closed ? (t + 1 - 1e-5) % 1 : Math.max(0, t - 1e-5)))), flat = V.flat(up, way), lift = V.len(flat) > 1e-3 ? V.norm(flat) : V.norm(V.flat(Math.abs(way[2]) < 0.9 ? Z : X, way)), out = V.cross(way, lift), n = normal === "up" ? lift : normal === "out" ? out : V.mul(out, -1);
      return { p: at(t), n, m: Fr.basis(n, way), radial: way, t };
    }) };
  } });
  K.stations = (p, o) => {
    K.options(o, ["count", "spacing", "start", "ends", "normal"], "anchors");
    const { spacing, count, ...more } = o;
    if ((count === undefined) === (spacing === undefined)) throw new Error("anchors needs either count or spacing");
    if (!["up", "out", "in", undefined].includes(more.normal)) throw new Error("anchors normal must be up, out or in");
    const { closed, length } = p, n = K.patternCount(count ?? Math.max(1, Math.round(length / dim(spacing, "spacing")) + (closed || more.ends === false ? 0 : 1)));
    return K.placedPattern("stations", { count: n, ...more }, { path: p }, K.cellOf(p).owner, { kind: "line", closed });
  };

  const beside = (cell) => [...cell.outputs].filter((c) => c.kind === "plank");
  K.law("plank", {
    fields: ["width", "thick", "gap", "follow"],
    tied: ["size"],
    solve({ index, count, width, thick, gap, follow }, { path: p }, { space }) {
      const v = K.pathIn(p, space), at = v.at ?? ((t) => walk(v.points, v.closed, t)), along = (t) => V.norm(V.sub(at(Math.min(1, t + 1e-5)), at(Math.max(0, t - 1e-5)))), t = (index + 0.5) / count, d = along(t);
      const level = V.flat(V.sub(at(1), at(0)), Y), pitch = (V.len(level) > 1e-6 ? V.len(level) : long(v.points).at(-1)) / count, length = dim(pitch - dim(K.amount(gap, pitch, "planks"), "plank gap", true), "plank length"), z = V.norm(V.cross(d, Y));
      const up = follow === "level" ? Y : V.norm(V.cross(z, d)), m = Fr.basis(up, z), flat = V.len(V.flat(m[0], Y));
      return { size: [length / (flat > 0.1 ? flat : 1), dim(thick, "thick"), dim(width, "width")], m, t: V.sub(at(t), V.mul(up, thick / 2)) };
    },
    apply: (p, op) => K.resizeBox(p, op.value.size),
    pose: (me, rough, { value: { m, t } }) => ({ ...rough, m, t }),
    spread: (op, change) => beside(K.cellOf(op.refs.path)).filter((x) => x !== op && x.data.set === op.data.set).map((x) => [x, change]),
    tell: ({ size }) => ({ size }),
    measure: (p, { value: { size, t, m } }) => K.roomChecks(p, { ...Fr.ID, t, m }, size, true),
  });
  let decks = 0;
  API.planks = (p, o) => {
    if (!(p instanceof Path) || p.closed) throw new Error("planks needs an open path such as arc, parabola or path([...])");
    const { count, width, gap = 0, follow = "tangent", thick = 0.04, name = "plank", ...style } = o, set = ++decks;
    if (!["tangent", "level"].includes(follow)) throw new Error("Expected tangent or level");
    return K.pattern(Array.from({ length: K.patternCount(count) }, (_, index) => {
      const q = API.box(name, { ...style, size: [1, 1, 1] });
      relate(q, "plank", { index, count, width, thick, gap, follow, set }, { path: p });
      return q;
    }), { kind: "line", closed: false });
  };

  const MATCHES = ["vertical", "across", "fraction", "nearest"];
  const spanned = (v) => v.at ?? ((t) => walk(v.points, v.closed, t));
  const locate = (at, d, s) => {
    const f = (t) => V.dot(at(t), d), rising = f(1) > f(0);
    let lo = 0, hi = 1;
    for (let i = 0; i < 52; i++) { const t = (lo + hi) / 2; if (f(t) < s === rising) lo = t; else hi = t; }
    return at((lo + hi) / 2);
  };
  const closest = (at, p) => {
    let best = 0, far = Infinity;
    for (let i = 0; i <= 200; i++) { const d = V.len(V.sub(at(i / 200), p)); if (d < far) [far, best] = [d, i / 200]; }
    for (let w = 1 / 200; w > 1e-10; w /= 2) for (const t of [best - w, best + w]) if (t >= 0 && t <= 1) { const d = V.len(V.sub(at(t), p)); if (d < far) [far, best] = [d, t]; }
    return at(best);
  };
  K.law("matched", { loose: true, fixed: { count: "the number of rungs" }, solve({ count, ends: whole, match }, { a, b }, { space }) {
    const [p, q] = [a, b].map((x) => spanned(K.pathIn(x, space))), flat = V.flat(V.sub(p(1), p(0)), Y), d = V.norm(V.len(flat) > 1e-9 ? flat : V.sub(p(1), p(0))), ends = (f) => [V.dot(f(0), d), V.dot(f(1), d)].sort((x, y) => x - y);
    const [lo, hi] = match === "vertical" || match === "across" ? [0, 1].map((k) => (k ? Math.min : Math.max)(ends(p)[k], ends(q)[k])) : [0, 1], rising = V.dot(p(1), d) >= V.dot(p(0), d);
    if (!(hi - lo > 1e-9)) throw new Error("These paths share no horizontal span to match");
    const pairs = Array.from({ length: count }, (_, i) => {
      const k = count === 1 ? 0.5 : whole ? i / (count - 1) : (i + 0.5) / count, s = rising ? lo + (hi - lo) * k : hi - (hi - lo) * k;
      if (match === "fraction") return [p(k), q(k)];
      if (match === "nearest") return [p(k), closest(q, p(k))];
      const pair = [locate(p, d, s), locate(q, d, s)];
      if (match === "vertical" && V.len(V.flat(V.sub(pair[0], pair[1]), Y)) > 1e-6) throw new Error("Vertical matching requires both paths in one vertical plane. Use match: \"across\" for paths side by side");
      return pair;
    });
    return { span: hi - lo, items: [...pairs.map(([p]) => p), ...pairs.map(([, q]) => q)].map((p) => ({ p, n: Y })) };
  } });
  K.law("rung", { as: "matched", tell: () => ({}), measure(p, { data: { match } }) {
    const c = K.core(p), f = p.local(), l = c.redo?.[1].path ?? c.path?.(), d = l && Fr.dir(f, V.sub(l.at(-1), l[0])), error = match === "vertical" && d ? V.len(V.flat(d, Y)) : 0;
    return [{ what: match === "vertical" ? "plumb offset" : "match", expected: 0, actual: error, error, unit: "m" }];
  } });
  const asPath = (x) => (x instanceof Path ? x : Array.isArray(x) && x.length === 2 ? path(x) : x instanceof Piece ? path(x) : null);
  const matched = (o, fn) => {
    K.options(o, ["between", "count", "spacing", "ends", "match"], "row");
    const [a, b] = (Array.isArray(o.between) ? o.between : []).map(asPath), { match, ends: whole = false } = o;
    if (!a || !b || !MATCHES.includes(match) || typeof fn !== "function") throw new Error("row match must be one of " + MATCHES.join(", ") + ", between two paths, long parts or endpoint pairs");
    if ((o.count === undefined) === (o.spacing === undefined)) throw new Error("Specify count or spacing");
    const first = (count) => new K.Cell("matched", { match, count, ends: whole }, { a, b }), room = o.count ? 0 : match === "vertical" || match === "across" ? first(1).value.span : a.length;
    const count = K.patternCount(o.count ?? Math.max(1, Math.round(room / dim(o.spacing, "spacing")) + (whole ? 1 : 0))), cell = first(count);
    cell.value;
    return K.pattern(Array.from({ length: count }, (_, index) => {
      const [p, q] = [new K.Anchor(cell, index), new K.Anchor(cell, count + index)], made = fn(p, index, q);
      if (made instanceof Piece) relate(made, "rung", { match, index, count }, { a: p, b: q });
      return made;
    }), { kind: "line", closed: false });
  };
  K.constructors.push(() => {
    const row = API.row;
    API.row = (o, ...args) => (o?.match !== undefined ? matched(o, ...args) : row(o, ...args));
  });
})();

"use strict";
(() => {
  const { relate } = K;
  const items = new WeakMap();
  const node = (spec) => {
    const token = Object.freeze({});
    items.set(token, spec);
    return token;
  };
  K.sectionOf = (x) => items.get(x);
  for (const [name, along] of Object.entries({ across: "right", down: "down", layers: "front", stack: "up" })) {
    API[name] = (...children) => {
      if (!children.length) throw new Error(name + " requires at least one section");
      return node({ along, children });
    };
  }
  API.space = (name, track = "1fr", content) => node({ name, track, content });
  API.repeat = (name, o) => {
    K.options(o, ["along", "count", "between", "content"], "repeat");
    K.patternCount(o.count);
    return node({ name, ...o });
  };
  K.law("layout", {
    plain: true,
    fields: ["size"],
    solve({ size }, { spaces }, { of }) {
      const root = of(spaces.inside);
      return { size, mid: root.f.t, spaces: Object.fromEntries(Object.entries(spaces).map(([name, r]) => [name, of(r)])) };
    },
    spread: (op, { size }) => (size ? [[op.refs.spaces.inside, { size }]] : []),
    envelope: (p) => { const [{ value: { mid, size } }] = K.relations(p).filter((op) => op.kind === "layout"); return { mid, size }; },
    tell: ({ size, spaces }) => ({ size, regions: Object.keys(spaces) }),
  });
  API.layout = (name, o, tree) => {
    const { size, mat, ...opts } = o, parts = [], spaces = Object.create(null), root = API.region("inside", { size });
    const remember = (s, r) => {
      if (typeof s !== "string" || !s.trim() || Object.hasOwn(spaces, s)) throw new Error("Missing or duplicate space name: " + s);
      spaces[s] = K.cellOf(r);
    };
    const read = (x) => items.get(x) ?? { board: K.panelSpec(x, "board") };
    const render = (spec, r, prefix) => {
      if (spec.board) {
        if (K.regionData(r).meta.axis === undefined) throw new Error("Place a board inside a directional section");
        const { name: label, thick, ...style } = spec.board;
        parts.push(r.fit(API.board(label, { thick, ...style })));
        return;
      }
      if (spec.children) {
        const children = spec.children.map(read), cells = r.split({ along: spec.along, tracks: children.map((item) => item.board?.thick ?? item.track ?? "1fr") });
        cells.forEach((cell, i) => render(children[i], cell, prefix));
        return;
      }
      const label = prefix + spec.name;
      if (spec.count) {
        const cells = r.split({ along: spec.along, count: spec.count, ...(spec.between !== undefined && { divider: spec.between }) });
        parts.push(...cells.dividers);
        cells.forEach((cell, i) => render({ name: spec.name + "#" + (i + 1), content: spec.content }, cell, prefix));
        return;
      }
      remember(label, r);
      if (spec.content === undefined) return;
      const inner = items.get(spec.content);
      if (!inner && (K.recipeOf(spec.content)?.title !== "board" && K.recipeOf(spec.content) || typeof spec.content === "function" && !K.recipeOf(spec.content))) parts.push(r.fit(spec.content));
      else render(read(spec.content), r.named(label), label + ".");
    };
    remember("inside", root);
    render(read(tree), root, "");
    if (!parts.length) throw new Error("layout(\"" + name + "\") contains no boards or parts");
    const host = API.group(name, parts, { ...opts, mat }), op = relate(host, "layout", { size: [...size] }, { spaces }, { owner: host });
    return K.openSpaces(host, op);
  };
})();

"use strict";
(() => {
  const { V, Fr, Piece, Spot, dim, dims, relate } = K;
  const openings = new WeakMap(), STYLE = ["mat", "key", "tags", "float", "through", "noise", "grain", "crease"];
  const limits = (l) => [0, 1].map((k) => { const v = l.map((p) => p[k]); return [Math.min(...v), Math.max(...v)]; });
  const outlineOf = (o) => {
    if (o.outline) return o.outline;
    if (o.slot) { const [w, h] = o.slot, r = Math.min(w, h) / 2; return [[1, 1], [-1, 1], [-1, -1], [1, -1]].map(([x, y]) => ({ at: [x * w / 2, y * h / 2], round: r * 0.9999 })); }
  };
  const ringOf = (o) => { const l = outlineOf(o); return l && K.ring(l, "feature outline"); };
  const KINDS = ["size", "radius", "outline", "slot"];
  const shapeOf = (o, who) => {
    const got = KINDS.filter((k) => o[k] !== undefined);
    if (got.length !== 1) throw new Error(who + " needs exactly one of " + KINDS.join(", "));
    if (o.size) dims(o.size, 2, who + " size");
    if (o.slot) dims(o.slot, 2, who + " slot");
    if (o.radius !== undefined) dim(o.radius, who + " radius");
    if (o.round !== undefined) dim(o.round, who + " round", true);
    if (o.size && o.round > Math.min(...o.size) / 2) throw new Error((who === "cutout" ? "Cutout" : who) + " round exceeds half its smaller dimension");
    if (o.round && !o.size) throw new Error(who + " round applies to size. Give rounded corners in the outline itself");
    if (o.outline) K.ring(o.outline, who + " outline");
    return got[0];
  };
  const spread = (o) => {
    if (o.size) return limits([[o.size[0] / 2, o.size[1] / 2], [-o.size[0] / 2, -o.size[1] / 2]]);
    if (o.radius !== undefined) return [[-o.radius, o.radius], [-o.radius, o.radius]];
    return limits(ringOf(o));
  };
  const settled = (o, { face, center }, { piece, unit }) => {
    const it = K.faceOf(face), { s, f, size: wide, mid } = K.faceFrame(it, unit), n = K.faceNormal(it), [u, v] = K.faceAxes(it), at = [...(o.at ?? [0, 0])];
    if (center) {
      const c = center.find(piece), d = V.mul(V.sub(c.p, it.t), s);
      at[0] += V.dot(d, it.m[u]);
      at[1] += V.dot(d, it.m[v]);
    }
    const [[x0, x1], [y0, y1]] = spread(o), room = [[mid[0] - wide[0] / 2, mid[0] + wide[0] / 2], [mid[1] - wide[1] / 2, mid[1] + wide[1] / 2]];
    const clear = at[0] + x0 >= room[0][0] - 1e-9 && at[0] + x1 <= room[0][1] + 1e-9 && at[1] + y0 >= room[1][0] - 1e-9 && at[1] + y1 <= room[1][1] + 1e-9;
    const point = [0, 0, 0];
    point[u] = at[0]; point[v] = at[1];
    const probe = it.flat ? [] : K.castOn(piece, [[0, 0], [x0, y0], [x1, y0], [x1, y1], [x0, y1]].map(([x, y]) => { const q = [0, 0, 0]; q[u] = at[0] + x; q[v] = at[1] + y; return [...V.add(Fr.point(f, q), V.mul(n, 0.001)), ...V.mul(n, -1)]; })).map((h) => (h ? (V.dot(V.sub(it.t, h.p), n)) * s : 0)), dip = Math.max(0, ...probe);
    return { it, s, f, n, u, v, clear, dip, origin: Fr.point(f, point), through: (V.dot(it.t, n) + piece.sup(V.mul(n, -1))) * s, above: Math.max(0, piece.sup(n) - V.dot(it.t, n)) * s };
  };
  const aim = ({ it, f, n, u, origin }, out) => {
    const up = it.m[K.faceAxes(it)[1]], x = V.cross(up, n), hand = Math.sign(V.dot(x, it.m[u])) || 1;
    return { hand, frame: (lift) => ({ m: out ? Fr.basis(n, up) : [x, up, n], t: V.add(origin, V.mul(n, lift * f.s)), s: f.s, flip: false }) };
  };
  const tools = {
    size: (name, o, deep, style) => API.box(name, { round: 0, ...style, size: [o.size[0], o.size[1], deep], ...(o.round && { round: o.round }) }),
    radius: (name, o, deep, style) => API.cyl(name, { round: 0, ...style, radius: o.radius, height: deep }),
    ring: (name, o, deep, style, hand) => API.plate(name, { round: 0, ...style, outline: ringOf(o).map(([x, y]) => [x * hand, y]), depth: deep }),
  };
  const matching = (data, like) => ({ ...data, ...Object.fromEntries(["size", "radius", "round", "slot", "outline"].filter((k) => like[k] !== undefined).map((k) => [k, k === "size" || k === "slot" ? (data.turned ? [...like[k]].reverse() : like[k]).map((x) => x + 2 * data.play) : k === "radius" ? like[k] + data.play : like[k]])), depth: like.height + data.room });
  const remake = (op, deep, hand) => {
    const { o: data } = op.value, kind = data.size ? "size" : data.radius !== undefined ? "radius" : "ring", key = JSON.stringify([data.size, data.radius, data.round, outlineOf(data), deep, hand]);
    if (op.made === key) return;
    op.made = key;
    const q = tools[kind](op.tool?.name ?? data.name, data, deep, op.style, hand);
    if (!op.tool) return op.tool = q;
    for (const k of ["kind", "spec", "opts", "born", "path", "raw"]) op.tool[k] = q[k];
    K.all.splice(K.all.lastIndexOf(q), 1);
    K.touch(op.tool);
  };
  const hold = (op, host) => {
    op.tool.place((me) => Fr.then(host.seen(me.parent ?? null), op.lay), "shape a feature");
    return op.tool;
  };
  const shaped = {
    solve(data, refs, ctx) {
      const o = refs.like ? matching(data, refs.like.data) : data, spot = settled(o, refs, ctx), depth = o.mode === "add" ? o.height : Math.min(o.depth ?? spot.through, spot.through), { it, f, u, v, n } = spot;
      if (!spot.clear && !o.free) throw new Error((o.mode === "add" ? "This feature" : "Cutout") + " exceeds face bounds");
      if (o.mode !== "add" && o.depth !== undefined && o.depth > spot.through + 1e-9) throw new Error("Cutout exceeds face bounds");
      const [[x0, x1], [y0, y1]] = spread(o), size = [0, 0, 0], at = [0, 0, 0], normal = [0, 0, 0], sign = o.mode === "add" ? 1 : -1;
      normal[it.axis] = it.sign;
      size[it.axis] = depth; size[u] = x1 - x0; size[v] = y1 - y0;
      at[it.axis] = sign * it.sign * depth / 2; at[u] = (x0 + x1) / 2; at[v] = (y0 + y1) / 2;
      const ring = o.radius !== undefined ? Array.from({ length: 48 }, (_, i) => [o.radius * API.cosd(i * 7.5), o.radius * API.sind(i * 7.5)]) : ringOf(o);
      const own = { f: { ...f, t: Fr.point({ ...f, t: spot.origin }, at) }, size, axis: it.axis, normal, round: o.round || undefined, outline: ring && ring.map(([x, y]) => [x - at[u], y - at[v]]) };
      return { o, spot, depth, cut: depth >= spot.through - 1e-9, spaces: { [o.name]: { ...own, f: { ...own.f, s: own.f.s * spot.s }, size: V.mul(size, 1 / spot.s) } }, n };
    },
    apply(p, op) {
      const { o: data, spot, depth, cut } = op.value, { hand, frame } = aim(spot, data.radius !== undefined), add = data.mode === "add", over = Math.max(1e-5, (data.round ?? 0) * 2);
      const rise = add ? 0 : over + (data.depth === undefined ? spot.above : 0), sink = spot.dip + (data.sink ?? 1e-5), deep = add ? depth + sink : depth + rise + (cut ? over : 0);
      remake(op, deep, hand);
      op.lay = frame(add ? (depth - sink) / 2 : rise - deep / 2);
      op.tool.fixed = null;
    },
    tell: ({ depth, cut }, { data }) => (data.mode === "add" ? {} : { depth, through: cut }),
    measure(p, op) {
      const { spot: { n, it, s, origin }, spaces, depth } = op.value, { size, f } = spaces[op.data.name], add = op.data.mode === "add", [u, v] = K.faceAxes(it), base = V.dot(origin, n), high = p.sup(n) + 0.001;
      const rays = [[0, 0], ...Array.from({ length: 8 }, (_, i) => [0.4 * API.cosd(i * 45), 0.4 * API.sind(i * 45)])].map(([x, y]) => { const q = [0, 0, 0]; q[u] = x * size[u]; q[v] = y * size[v]; const c = Fr.point({ ...f, s: 1 }, q); return [...V.add(c, V.mul(n, high - V.dot(c, n))), ...V.mul(n, -1)]; });
      const reach = K.castOn(p, rays).map((h) => (h ? (add ? 1 : -1) * (V.dot(h.p, n) - base) * s : add ? 0 : depth)), actual = Math.max(...reach);
      return [{ what: add ? "height" : "clear depth", expected: depth, actual, error: Math.max(0, depth - actual), least: true, tolerance: 1e-5, unit: "m" }];
    },
  };
  K.law("cutout", { ...shaped, fields: ["size", "radius", "round", "at", "depth", "slot", "outline", "play"] });
  K.law("boss", { ...shaped, fields: ["size", "radius", "round", "at", "height", "slot", "outline"] });
  const style = (o) => Object.fromEntries(Object.entries(o).filter(([k]) => STYLE.includes(k)));
  const clean = (o) => JSON.parse(JSON.stringify(o));
  const shape = K.shapeFace = (spot, name, options, mode, batch, like) => {
    const who = mode === "add" ? "boss" : "cutout", keys = [...KINDS, "round", "at", "free", ...(mode === "add" ? ["height", "sink"] : ["depth"]), ...STYLE];
    K.options(options, keys, who);
    const { at, ...more } = options, it = K.faceOf(spot), piece = it.piece, kind = like ? "size" : shapeOf(options, who);
    if (!piece) throw new Error(who + " needs a face of a part. Regions have no material");
    if (K.sealed(piece)) K.touch(piece);
    if (piece.ids) throw new Error(K.say(piece) + " is already built. Shape it before rendering or build()");
    const table = openings.get(piece) ?? new Map();
    if (typeof name !== "string" || !name.trim() || table.has(name)) throw new Error("Each " + who + " must have a unique name");
    if (at !== undefined && !(at instanceof Spot) && !(Array.isArray(at) && at.length === 2 && at.every(Number.isFinite))) throw new Error(who + " at must be a pair of offsets or a position");
    if (mode === "add") dim(options.height, "boss height");
    else if (options.depth !== undefined) dim(options.depth, "cutout depth");
    const data = clean({ ...Object.fromEntries(Object.entries(more).filter(([k]) => !STYLE.includes(k))), ...(mode === "add" && { mode }), name, at: at instanceof Spot ? [0, 0] : at ?? [0, 0] });
    if (like) Object.assign(data, { play: like.play, room: like.room, turned: like.turned || undefined });
    const op = relate(piece, who, data, { face: spot, ...(at instanceof Spot && { center: at }), ...(like && { like: like.op }) }, { style: style(options), owner: piece }), tool = hold(op, piece);
    if (batch) batch.push(tool);
    else if (mode === "add") piece.union(tool);
    else piece.subtract(tool);
    const room = K.room(new K.Cell("space", { name }, { host: op }, { owner: piece }), { name });
    table.set(name, room);
    openings.set(piece, table);
    return room;
  };
  Spot.prototype.cutout = function (name, o) { return shape(this, name, o, "cut"); };
  Spot.prototype.recess = function (name, o) {
    if (!(o?.depth > 0)) throw new Error("recess needs a depth. Use cutout to go all the way through");
    return shape(this, name, o, "cut");
  };
  Spot.prototype.boss = function (name, o) { return shape(this, name, o, "add"); };
  Piece.prototype.opening = function (name) {
    const r = openings.get(this)?.get(name);
    if (!r) throw new Error(K.say(this) + " has no opening named " + name + (openings.has(this) ? ". Available: " + [...openings.get(this).keys()].join(", ") : ""));
    return r;
  };
  K.openingsOf = (p) => openings.get(p) ?? new Map();
  K.keepOpening = (p, name, room) => { const t = openings.get(p) ?? new Map(); t.set(name, room); openings.set(p, t); };
  const many = (spot, list, mode) => {
    const batch = [], rooms = list.map(([name, o]) => shape(spot, name, o, mode, batch));
    if (batch.length) spot.piece[mode === "add" ? "union" : "subtract"](batch);
    return K.pattern(rooms, { kind: "line", closed: false });
  };
  Spot.prototype.vents = function (o) {
    const { count, size, gap, name = "vent", ...opts } = o, step = dims(size, 2, "vent size")[0] + dim(gap, "vent gap");
    if (count > 2048) throw new Error("At most 2048 vents per row");
    return many(this, Array.from({ length: K.patternCount(count) }, (_, i) => [name + (i + 1), { ...opts, size, at: [(i - (count - 1) / 2) * step, 0] }]), "cut");
  };
  Spot.prototype.drill = function (at, o = {}) {
    const { name = "hole", counterbore, countersink, radius, depth, ...more } = o, list = at instanceof Spot || Array.isArray(at) && typeof at[0] === "number" ? [at] : [...at];
    dim(radius, "drill radius");
    if (counterbore) K.options(counterbore, ["radius", "depth"], "counterbore");
    const holes = many(this, list.map((x, i) => [list.length > 1 ? name + (i + 1) : name, { ...more, radius, depth, at: x }]), "cut");
    if (counterbore) many(this, list.map((x, i) => [(list.length > 1 ? name + (i + 1) : name) + " seat", { ...more, radius: dim(counterbore.radius, "counterbore radius"), depth: dim(counterbore.depth, "counterbore depth"), at: x }]), "cut");
    if (countersink) for (const x of list) {
      const r = dim(countersink, "countersink radius"), cone = API.cone("countersink", { radius, top: r, height: dim(r - radius, "countersink depth"), round: 0 });
      cone.place((me) => {
        const it = K.faceOf(this), n = K.faceNormal(it), q = x instanceof Spot ? x.find(it.piece).p : K.facePoint(it, x[0], x[1]);
        return Fr.then(it.piece.seen(me.parent ?? null), { m: Fr.basis(n, it.m[K.faceAxes(it)[1]]), t: V.add(q, V.mul(n, (radius - r) / 2 + 1e-5)), s: 1, flip: false });
      }, "sink a screw head");
      this.piece.subtract(cone);
    }
    return holes;
  };
  const reachOf = (spot, along) => {
    const it = K.faceOf(spot), d = K.WORDS[along], k = d ? K.faceAxes(it).findIndex((i) => Math.abs(V.dot(it.m[i], d)) > 0.7) : -1;
    if (k < 0) throw new Error("along must name a direction that lies in this face");
    return [k, K.glance(() => K.faceFrame(it)).size[k]];
  };
  const bar = (spot, name, o, mode) => {
    const { along = "right", width, length, inset = 0, at = 0, ...more } = o, [k, all] = reachOf(spot, along), long = length ?? all - 2 * inset, size = k ? [width, long] : [long, width];
    dim(width, mode === "add" ? "rib width" : "groove width");
    return shape(spot, name, { ...more, size, at: k ? [at, 0] : [0, at] }, mode);
  };
  Spot.prototype.groove = function (name, o) {
    if (!(o?.along instanceof K.Path) && !K.isContour(o?.along)) return bar(this, name, { ...o, depth: dim(o?.depth, "groove depth") }, "cut");
    const { along, width, depth } = o, piece = this.piece, h = dim(depth, "groove depth"), w = dim(width, "groove width");
    return piece.subtract(API.sweep(name, { path: along, profile: [[-w / 2, -h], [w / 2, -h], [w / 2, h], [-w / 2, h]], up: this.normal }));
  };
  Spot.prototype.rib = function (name, o) { return bar(this, name, { ...o, height: dim(o?.height, "rib height") }, "add"); };
  Spot.prototype.feet = function (o) {
    const { inset, radius, height, name = "foot", ...more } = o;
    return API.corners(this, { inset }).map((point) => API.cyl(name, { ...more, radius, height }).under(point));
  };
  K.law("lip", {
    fields: ["thick", "height", "inset"],
    solve({ thick, height, inset = 0 }, { face }, { space }) {
      const it = K.faceOf(face), unit = K.scaleOf(space), { f, s } = K.faceFrame(it, unit), n = K.faceNormal(it), [u, v] = K.faceAxes(it), x = V.cross(it.m[v], n), hand = Math.sign(V.dot(x, it.m[u])) || 1;
      const flat = it.outline.map(([a, b]) => [a * s * hand, b * s]), ring = (d) => (d ? K.contour(flat.map(([a, b]) => [a, b, 0])).offset(-d).points.map(([a, b]) => [a, b]) : flat);
      const g = it.piece ? { ...Fr.then(it.piece.seen(space), { ...f, m: [x, it.m[v], n] }), s: 1 } : { ...f, m: [x, it.m[v], n] };
      return { outline: ring(inset), hole: ring(inset + thick), f: { ...g, t: V.add(g.t, V.mul(g.m[2], height / 2)) } };
    },
    apply(p, op) {
      const { outline, hole } = op.value;
      K.reshape(p, { outline, holes: [hole], depth: op.data.height });
    },
    pose: (me, rough, op) => Fr.then(op.value.f, rough),
    tied: ["outline", "holes", "depth"],
    tell: () => ({}),
    measure: (p, { value: { f } }) => { const g = p.local(), e = V.len(V.sub(g.t, f.t)); return [{ what: "seat", expected: 0, actual: e, error: e, unit: "m" }]; },
  });
  Spot.prototype.lip = function (o) {
    const { thick, height, inset = 0, name = "lip", ...more } = o;
    if (!K.faceOf(this).flat) throw new Error("lip needs a flat face");
    const p = API.plate(name, { round: 0, ...more, outline: [[-1, -1], [1, -1], [1, 1], [-1, 1]], holes: [[[-0.5, -0.5], [0.5, -0.5], [0.5, 0.5], [-0.5, 0.5]]], depth: dim(height, "lip height") });
    relate(p, "lip", { thick: dim(thick, "lip thickness"), height, inset }, { face: this });
    return p;
  };
  K.Room.prototype.rim = function (name = "rim", o = {}) {
    const { section, radius, ...more } = typeof name === "string" ? o : name;
    return K.runAlong(typeof name === "string" ? name : "rim", { section, radius, ...more }, this.border);
  };
})();

"use strict";
(() => {
  const { V, Fr, WORDS, Piece, Spot, dim, relate } = K;
  const ready = (p, what) => {
    if (p.ids) throw new Error(K.say(p) + " is already built. Call " + what + " before rendering or build()");
    return p;
  };
  const push = (p, step) => {
    K.hold(p);
    p.spec = { ...p.spec, steps: [...p.spec.steps, { n: 0, ...step }] };
    K.touch(p);
    return p.spec.steps.length - 1;
  };
  const swap = (p, at, how) => {
    p.spec = { ...p.spec, steps: p.spec.steps.map((s, i) => (i === at ? { ...s, how: { ...s.how, ...how } } : s)) };
    K.touch(p);
  };
  const facing = (dirs) => ({ any: dirs.map((dir) => ({ facing: { dir, deg: 10 } })) });
  K.work.shell = { say: "shell", run: (id, { how: { wall, open } }) => engine.call("mesh.shell", { id, thickness: wall, ...(open.length && { sel: facing(open) }) }) };
  K.law("shell", {
    fields: ["wall"],
    solve({ wall, open }, { body }, { unit }) {
      const k = K.scaleOf(body) / unit, full = body.stood ?? body, lo = V.mul([0, 1, 2].map((i) => full.sup(V.mul(Fr.ID.m[i], -1))), -k), hi = V.mul([0, 1, 2].map((i) => full.sup(Fr.ID.m[i])), k);
      for (const side of K.facesOfBox) if (!open.includes(side)) { const i = K.axisOfFace(side); if (WORDS[side][i] > 0) hi[i] -= wall; else lo[i] += wall; }
      const size = V.sub(hi, lo).map((x) => dim(x, "space inside the shell"));
      return { spaces: { inside: { size, f: { ...Fr.ID, t: V.mul(V.mix(lo, hi, 0.5), 1 / k) } } }, wall: wall / k };
    },
    apply: (p, op) => { if (op.step !== undefined) swap(p, op.step, { wall: op.value.wall }); },
    tell: ({ spaces }) => ({ inside: spaces.inside.size }),
    measure(p, { data: { wall, open }, value: { spaces: { inside: { size, f } } } }) {
      const s = p.size;
      return K.facesOfBox.filter((side) => !open.includes(side)).map((side) => {
        const d = WORDS[side], i = K.axisOfFace(side), [u, v] = [0, 1, 2].filter((k) => k !== i), far = p.stood.sup(d);
        const from = [[0, 0], [0.31, 0.27], [-0.29, 0.33], [0.33, -0.3], [-0.27, -0.31]].map(([a, b]) => { const q = [...f.t]; q[u] += a * size[u] / s; q[v] += b * size[v] / s; return [...q, ...d]; });
        const walls = K.castOn(p, from).filter(Boolean).map((h) => (far - V.dot(h.p, d)) * s), actual = walls.reduce((a, b) => (Math.abs(b - wall) < Math.abs(a - wall) ? b : a), walls[0] ?? 0);
        return { what: "wall " + side, expected: wall, actual, error: Math.abs(actual - wall), tolerance: wall * 0.02, unit: "m" };
      });
    },
  });
  Piece.prototype.shell = function (o) {
    K.options(o, ["wall", "open"], "shell");
    const wall = dim(o.wall, "shell wall"), open = o.open === false ? [] : [].concat(o.open ?? "top"), p = ready(this, "shell");
    open.forEach(K.axisOfFace);
    if (K.relations(p).some((op) => op.kind === "shell")) throw new Error(K.say(p) + " is already hollow");
    if (2 * wall >= Math.min(...K.glance(() => p.extent)) * K.scaleOf(p)) throw new Error(K.say(p) + " is too thin for a " + wall * 1000 + " mm wall");
    const step = push(p, { op: "shell", how: { wall: wall / K.scaleOf(p), open: open.map((side) => WORDS[side]) } }), op = relate(p, "shell", { wall, open }, { body: p }, { owner: p });
    op.step = step;
    return K.openSpaces(p, op);
  };

  const keepSharp = (p, pairs) => {
    const c = K.core(p);
    if (["box", "cylinder", "extrude"].includes(c.kind)) c.opts = { ...c.opts, keep: [...(c.opts.keep ?? []), ...pairs] };
  };
  K.work.edge = { say: "shape edges", run: (id, { how: { width, segments, pair, around } }) => engine.call("mesh.bevel", { id, width, segments, ...(around ? { face: [around] } : { sel: facing(pair) }) }) };
  const SIDES = ["left", "top", "front", "right", "bottom", "back"];
  const around = (p, d) => (K.core(p).kind === "cylinder" ? [[...d, ...d]] : SIDES.map((w) => WORDS[w]).filter((w) => !V.dot(w, d)).map((w) => [...d, ...w]));
  const trim = (p, dirs, width, segments) => {
    dim(width, segments > 1 ? "edge radius" : "chamfer width");
    ready(p, "edge shaping");
    const w = width / K.scaleOf(p);
    if (dirs.length > 1) keepSharp(p, [[...dirs[0], ...dirs[1]]]);
    else keepSharp(p, around(p, dirs[0]));
    push(p, { op: "edge", how: { width: w, segments, ...(dirs.length > 1 ? { pair: dirs } : { around: dirs[0] }) } });
    K.relate(p, segments > 1 ? "rounding" : "chamfer", { width, sides: dirs.map(K.sideWord) }, {}).step = p.spec.steps.length - 1;
    return p;
  };
  const shapedEdge = { plain: true, fields: ["width"], apply: (p, op) => { if (op.step !== undefined) swap(p, op.step, { width: op.data.width / K.scaleOf(p) }); } };
  K.law("chamfer", shapedEdge);
  K.law("rounding", shapedEdge);
  K.Line.prototype.chamfer = function (width) { return trim(this.piece, pair(this), width, 1); };
  K.Line.prototype.round = function (radius) { return trim(this.piece, pair(this), radius, 6); };
  const pair = (line) => {
    if (!line.sides || line.sides.length !== 2) throw new Error("Choose the edge where two faces meet: part.edge(\"top\", \"front\")");
    return line.sides;
  };
  K.Line.prototype.ends = function () {
    const [a, b] = pair(this), along = V.norm(V.cross(a, b)), words = (d) => SIDES.find((w) => V.dot(WORDS[w], d) > 1 - 1e-9);
    return [-1, 1].map((s) => this.piece.corner(words(a), words(b), words(V.mul(along, s))));
  };
  const one = (edge) => {
    if (!edge.face) throw new Error("Choose a whole face edge like part.edge(\"top\"), or two faces like part.edge(\"top\", \"front\")");
    return [edge.face];
  };
  K.Edge.prototype.chamfer = function (width) { return trim(this.owner, one(this), width, 1); };
  K.Edge.prototype.round = function (radius) { return trim(this.owner, one(this), radius, 6); };

  K.law("gusset", {
    fields: ["size", "thick", "at", "hollow"],
    tied: ["outline", "depth"],
    solve({ size: [w, h], at }, { a, b }, { space }) {
      const unit = K.scaleOf(space), [A, B] = [a, b].map((x) => { const it = K.faceOf(x), f = it.piece ? it.piece.seen(space) : Fr.ID; return { p: Fr.point(f, it.t), n: V.norm(Fr.dir(f, K.faceNormal(it))), it, f }; }), way = V.cross(B.n, A.n);
      if (Math.abs(V.dot(A.n, B.n)) > 1e-6) throw new Error("gusset needs two faces that meet at a right angle");
      const c = V.add(V.add(V.mul(A.n, V.dot(A.p, A.n)), V.mul(B.n, V.dot(B.p, B.n))), V.mul(way, V.dot(A.p, way) + (at ?? 0)));
      return { outline: [[0, 0], [w, 0], [0, h]], f: { m: [B.n, A.n, way], t: c, s: 1, flip: false }, unit };
    },
    apply(p, op) {
      const { size: [w, h], thick, hollow = 0 } = op.data, arc = Array.from({ length: 11 }, (_, i) => { const t = i / 10, k = 4 * t * (1 - t) * hollow / 2; return [w * (1 - t) * (1 - k), h * t * (1 - k)]; });
      K.reshape(p, { outline: hollow ? [[0, 0], ...arc] : op.value.outline, depth: thick });
    },
    pose: (me, rough, { value: { f } }) => ({ ...rough, m: f.m, t: f.t }),
    measure: (p, { value: { f } }) => { const e = V.len(V.sub(p.local().t, f.t)); return [{ what: "corner", expected: 0, actual: e, error: e, unit: "m" }]; },
  });
  API.gusset = (...args) => {
    const [name, a, b, o] = K.specArgs(args, "gusset"), { size, thick, at, hollow, ...style } = o ?? {};
    if (!(a instanceof Spot) || !(b instanceof Spot)) throw new Error("gusset(name, floor.top, wall.front, { size, thick }) needs two faces");
    const p = API.plate(name, { round: 0, ...style, outline: [[0, 0], [1, 0], [0, 1]], depth: dim(thick, "gusset thickness") });
    relate(p, "gusset", { size: typeof size === "number" ? [size, size] : K.dims(size, 2, "gusset size"), thick, at, hollow }, { a, b });
    return p;
  };

  const PLAY = { press: 0, snug: 0.0001, sliding: 0.0003, loose: 0.0006 };
  K.playOf = (x = "snug") => {
    if (typeof x === "number") return dim(x, "play", true);
    if (!(x in PLAY)) throw new Error("play must be meters per side or one of " + Object.keys(PLAY).join(", "));
    return PLAY[x];
  };
  API.mortise = (end, into, o = {}) => {
    K.options(o, ["size", "radius", "round", "depth", "play", "room", "name", "at"], "mortise");
    if (!(end instanceof Spot) || !(into instanceof Spot)) throw new Error("mortise(rail.tip, leg.front, { depth }) needs the end that enters, then the face it enters");
    const { name = "tenon", depth, play, room = 0, at = [0, 0], ...shape } = o, it = K.faceOf(end), full = K.glance(() => K.faceFrame(it).size), other = K.faceOf(into);
    if (!shape.size && shape.radius === undefined) {
      if (it.disc) shape.radius = it.disc * K.scaleOf(it.piece);
      else shape.size = full;
    }
    const facing = K.glance(() => V.dot(end.find(null).n, into.find(null).n));
    if (facing > -0.999) throw new Error("mortise needs the end to face straight into the part");
    const tenon = K.shapeFace(end, name, { ...shape, height: dim(depth, "tenon depth"), at }, "add"), op = K.relations(it.piece).at(-1);
    const turned = shape.size && K.glance(() => {
      const u = (f, q) => Fr.dir(q.seen(null), f.m[K.faceAxes(f)[0]]);
      return Math.abs(V.dot(u(it, it.piece), u(other, other.piece))) < 0.5;
    });
    const mark = new K.Anchor(new K.Cell("foot-of", {}, { face: end, room: tenon }, { owner: it.piece }));
    return { tenon, mortise: K.shapeFace(into, name + " in " + it.piece.name, { at: mark }, "cut", undefined, { op, play: K.playOf(play), room: dim(room, "mortise room", true), turned }) };
  };
  K.law("foot-of", { solve: (_, { face, room }, { of }) => {
    const it = K.faceOf(face), n = K.faceNormal(it), c = of(room).f.t;
    return { items: [{ p: V.sub(c, V.mul(n, V.dot(V.sub(c, it.t), n))), n }] };
  } });
})();

"use strict";
(() => {
  const { V, Fr, Piece, Spot, WORDS, relate } = K;
  const SHAPE = ["kind", "spec", "path", "raw", "pinned", "resetPath", "born", "redo", "own", "asis", "drawn"];
  const PUT = ["gap", "sink", "spin", "left", "right", "up", "down", "front", "back", "u", "v", "depth", "follow"];
  const plain = (x) => x !== null && typeof x === "object" && !Array.isArray(x) && !(x instanceof Piece) && !(x instanceof Spot) && K.plainData(x);
  const forget = (q) => {
    const i = K.all.lastIndexOf(q);
    if (i >= 0) K.all.splice(i, 1);
  };
  const wear = (c, q, keys) => {
    const was = c.spec;
    for (const k of SHAPE) c[k] = q[k];
    c.opts = { ...c.opts, ...Object.fromEntries(keys.filter((k) => k in q.opts).map((k) => [k, q.opts[k]])) };
    if (q.raw) K.pathOf(c, q.raw);
    return was;
  };
  K.reshape = (p, patch) => {
    const c = K.core(p), b = c.born;
    if (!b) throw new Error(K.say(p) + " has no editable dimensions");
    const key = K.first[b.title], [x, more] = b.args, { [key]: main, ...rest } = patch;
    const q = API[b.title](c.name, ...(key ? [main ?? x, { ...more, ...rest }] : [{ ...x, ...patch }])), was = wear(c, q, Object.keys(patch));
    forget(q);
    for (let g = p.stood; g; g = g.stood) if (g.spec === was) Object.assign(g, { spec: c.spec, born: c.born, kind: c.kind });
    K.touch(p);
    return p;
  };

  const usable = (cell) => cell.law.fields.filter((k) => !(cell.data.section && (k === "radius" || k === "top")) && !(cell.data.radius && k === "section") && !(k === "thick" && cell.kind === "fit" && cell.data.thick === undefined) && !(k === "size" && cell.data.size === undefined) && !(["height", "depth", "gap"].includes(k) && cell.kind === "frame" && cell.data.size));
  const tiedBy = (p) => K.relations(p).flatMap((op) => (typeof op.law.tied === "function" ? op.law.tied(op) : op.law.tied ?? []));
  const sizesOf = (p) => {
    const b = p.kind === "group" ? null : K.core(p).born;
    if (!b || b.title === "solid" || p.kind === "mesh" && !p.redo) return null;
    const key = K.first[b.title], all = key ? { [key]: b.args[0], ...b.args[1] } : { ...b.args[0] }, tied = tiedBy(p), mapped = K.relations(p).flatMap((op) => op.law.sizes ?? []);
    const data = Object.fromEntries(Object.entries(all).filter(([k, v]) => !["mat", "key", "tags", "path"].includes(k) && !tied.includes(k) && !mapped.includes(k) && (typeof v === "number" || Array.isArray(v) && v.length <= 4 && v.every(Number.isFinite))));
    return Object.keys(data).length ? data : null;
  };
  const controls = (p) => {
    if (K.sealed(p)) return [];
    const out = [], add = (id, kind, fields, data, change, cell) => { let n = id; for (let i = 2; out.some((c) => c.id === n); i++) n = id + "#" + i; if (fields.length) out.push({ id: n, kind, fields, data, change, cell }); };
    const cells = [...K.relations(p), ...K.originsOf(p).cells];
    for (const c of cells) add(c.law.as ?? c.kind, c.law.as ?? c.kind, usable(c), c.data, (patch) => amend(c, patch), c);
    const at = p.placing;
    if (at) {
      const [x, o = {}] = at.args, point = Array.isArray(x);
      add(at.method, at.method, [...(point ? ["at"] : []), ...PUT], { ...(point && { at: x }), ...o }, (patch) => {
        const { at: to, ...more } = patch;
        p.fixed = null;
        p[at.method](to ?? x, { ...o, ...more });
      });
    }
    for (const kind of ["hinge", "rail"]) if (p.game?.[kind]) {
      const j = p.game[kind];
      add(kind, kind, ["value", "range"], { value: j.value ?? 0, range: j.range }, (patch) => { p[kind](j.side, patch.range ?? j.range, { value: patch.value ?? j.value ?? 0 }); });
    }
    for (const r of p.mated?.rules ?? []) {
      if (r.joint) add(r.name, r.kind, ["value"], { value: p.mated.values[r.name] }, ({ value }) => { p.pose({ [r.name]: value }); });
      else if (r.value !== undefined || r.gap !== undefined) add(r.name ?? r.kind, r.kind, ["value", "gap"].filter((k) => r[k] !== undefined), r, (patch) => { Object.assign(r, patch); K.touch(p); });
    }
    const own = sizesOf(p);
    if (own) add("shape", "shape", Object.keys(own), own, (patch) => K.reshape(p, patch));
    return out;
  };
  K.controlsOf = controls;
  const values = K.valuesOf = (fields, data) => Object.fromEntries(fields.filter((k) => data[k] !== undefined || !PUT.includes(k) || k === "gap" || k === "spin").map((k) => [k, K.jsonOf({ v: data[k] }).v ?? null]));
  K.controls = (p) => Object.fromEntries(controls(p).map(({ id, fields, data }) => [id, values(fields, data)]));
  const amend = (cell, patch, seen = new Set()) => {
    if (seen.has(cell)) return;
    seen.add(cell);
    K.enlist([cell]);
    cell.data = cell.law.merge ? cell.law.merge(cell.data, patch) : { ...cell.data, ...patch };
    for (const [next, more] of cell.law.spread?.(cell, patch) ?? []) amend(K.cellOf(next), more, seen);
  };
  K.amend = amend;
  const allowed = (who, fields, fixed, change) => {
    if (!plain(change) || !Object.keys(change).length) throw new Error(who + ": change must name at least one field: " + fields.join(", "));
    for (const [k, v] of Object.entries(change)) {
      if (fixed?.[k]) throw new Error(who + ": " + k + " sets " + fixed[k] + " and adds or removes parts. Change it in the script and run again");
      if (!fields.includes(k)) throw new Error(who + " does not recognize " + k + ". Editable: " + fields.join(", "));
      if (typeof v === "number" && !Number.isFinite(v)) throw new Error(who + ": " + k + " must be finite");
    }
  };
  const checked = (cell, change) => {
    const { law, data } = cell;
    allowed(law.as ?? cell.kind, usable(cell), law.fixed, change);
    if (change.tracks && (!Array.isArray(change.tracks) || change.tracks.length !== data.tracks?.length)) throw new Error("split: tracks must keep " + (data.tracks?.length ?? "its count of") + " cells. Change the number of cells in the script");
  };
  const names = () => new Map(K.everyPiece(K.roots()).map(([p, path]) => [p, path.join(".")]));
  const report = (updated) => {
    const paths = names();
    const changed = new Set(updated);
    return { updated: [...paths].filter(([p]) => changed.has(p)).map(([, path]) => path), revision: K.tick };
  };
  const driver = (cell) => {
    while (cell && !cell.law.fields.length && (cell.refs.from ?? cell.refs.host ?? cell.refs.region)) cell = K.cellOf(cell.refs.from ?? cell.refs.host ?? cell.refs.region);
    return cell;
  };
  K.reviseCell = (part, change) => {
    const cell = driver(part);
    checked(cell, change);
    return report(K.transact([cell], () => amend(cell, change)).updated);
  };
  const choose = (edit) => {
    K.options(edit, ["path", "target", "relation", "change", "revision"], "revise");
    const { target, relation, change, revision } = edit, p = target ?? K.locate(edit.path, true);
    if (!(p instanceof Piece)) {
      const cell = driver(K.cellOf(p instanceof K.Pattern ? p[0] : p));
      if (!cell) throw new Error("revise requires path, or target: a part, region, pattern or path");
      checked(cell, change);
      return { start: cell, run: () => amend(cell, change) };
    }
    if (revision !== undefined && revision !== (p.revision ?? 0)) throw new Error("Stale design revision for " + K.say(p) + ": now " + (p.revision ?? 0) + ", edit was made for " + revision);
    const all = controls(p), keys = Object.keys(change ?? {});
    const exact = all.filter((c) => c.id === relation), got = relation ? (exact.length ? exact : all.filter((c) => c.kind === relation || c.data.name === relation)) : all.filter((c) => keys.length && keys.every((k) => c.fields.includes(k)));
    const told = all.map((c) => c.id + "(" + c.fields.slice(0, 6).join(", ") + ")").join(", ");
    if (!got.length) throw new Error(K.say(p) + (relation ? " has no relation " + relation : " has no relation with " + (keys.join(", ") || "that change")) + ". Editable: " + (told || "nothing; change the script"));
    if (got.length > 1 && !relation) throw new Error(K.say(p) + ": " + keys.join(", ") + " fits several relations. Add relation: " + got.map((c) => JSON.stringify(c.id)).join(" or "));
    const [c] = got;
    if (c.cell) checked(c.cell, change);
    else allowed(K.say(p) + " " + c.id, c.fields, undefined, change);
    return { start: c.cell ?? p, run: () => c.change(change) };
  };
  K.revise = (edits) => {
    const jobs = [].concat(edits).map(choose);
    if (!jobs.length) throw new Error("revise expects design edits: { path, relation, change }");
    return report(K.transact(jobs.map((j) => j.start), () => jobs.forEach((j) => j.run())).updated);
  };
  const direct = K.editScene;
  K.editScene = (edits) => {
    if (!Array.isArray(edits) || !edits.some((e) => e?.change)) return direct(edits);
    if (edits.some((e) => !e?.change)) throw new Error("Use separate lists for design edits (change) and geometry edits (set, shift, color)");
    K.revise(edits);
    engine.call("__unit", { op: "edited", edits: edits.map(({ path, relation, change }) => ({ path, relation, fields: Object.keys(change) })) });
  };

  const swap = (x, map) => {
    if (x instanceof Piece) return map.get(x) ?? x;
    if (x instanceof Spot && x.piece && map.has(x.piece) && !K.cellOf(x)) return Object.assign(Object.create(Object.getPrototypeOf(x)), x, { piece: map.get(x.piece) });
    if (Array.isArray(x) && !(x instanceof K.Pattern)) return x.map((y) => swap(y, map));
    return plain(x) ? Object.fromEntries(Object.entries(x).map(([k, v]) => [k, swap(v, map)])) : x;
  };
  const differs = (p) => { throw new Error(K.say(p) + " changes its parts at this size, so it cannot be resized in place. Change the value in the script and run again"); };
  const pairUp = (a, b, map) => {
    if (a.kind !== b.kind || a.name !== b.name || a.kids.length !== b.kids.length || K.relations(a).filter((op) => !op.data.fills).length !== K.relations(b).length) differs(a);
    map.set(b, a);
    a.kids.forEach((k, i) => pairUp(k, b.kids[i], map));
  };
  const cellPairs = (a, b, out = new Map()) => {
    const from = [...K.nodesOf(a)], to = [...K.nodesOf(b)];
    from.forEach((x, i) => {
      const y = to[i];
      if (!(x instanceof K.Cell) || !(y instanceof K.Cell) || x === y || out.has(x)) return;
      if (x.kind !== y.kind) throw new Error("This callback builds different relations at the new size. Run the script again");
      out.set(x, y);
      cellPairs(x.refs, y.refs, out);
    });
    return out;
  };
  const reconcile = (p, q) => {
    const map = new Map(), cells = new Map();
    pairUp(p, q, map);
    for (const [fresh, old] of map) {
      const ops = K.relations(old).filter((op) => !op.data.fills), next = K.relations(fresh);
      ops.forEach((op, i) => { cells.set(op, next[i]); cellPairs(op.refs, next[i].refs, cells); });
      if (old.placing && fresh.placing) cellPairs(old.placing.args[0], fresh.placing.args[0], cells);
    }
    K.enlist([...cells.keys(), ...map.values()]);
    for (const [old, fresh] of cells) old.data = fresh.data;
    for (const [fresh, old] of map) {
      if (old.kind !== "group" && old.kind !== "csg" && !K.relations(old).some((op) => op.law.apply)) { wear(old, fresh, Object.keys(fresh.opts).filter((k) => k !== "mat")); K.touch(old); }
      if (old !== p && old.placing && fresh.placing) { const { method, args } = fresh.placing; old[method](...args.map((x) => swap(x, map))); }
      else if (old !== p && fresh.how && !fresh.placing && !K.relations(old).some((op) => op.law.pose)) old.how = fresh.how;
      forget(fresh);
      for (const n of K.nodesOf(K.relations(fresh).map((op) => op.refs))) if (n instanceof K.Cell) n.off = true;
      K.relations(fresh).forEach((op) => { op.off = true; });
      fresh.gone = fresh.hidden = true;
    }
  };
  K.refill = (p, op, words) => {
    const own = K.sizeable(p), size = [words.width, words.height, words.depth];
    if (own) return own.data.size.every((x, i) => Math.abs(x - size[i]) < 1e-12) ? undefined : amend(own, { size });
    if (!op.make) throw new Error(K.say(p) + " was restored without the function that built it, so it cannot be resized. Edit it in the original script");
    const from = K.all.length, q = op.make(words);
    if (!(q instanceof Piece)) throw new Error("fit expects a part. If using a function, return the part");
    reconcile(p, q);
    for (const x of K.all.slice(from)) if (!x.parent && !x.gone) x.hidden = x.gone = true;
  };
  const inside = (p) => (K.sealed(p) ? [p] : [p, ...p.kids.flatMap(inside)]);
  K.lawOf("fit").also = (op) => (op.data.fills ? inside(op.piece).flatMap((q) => [q, ...K.relations(q)]).filter((x) => x !== op) : []);

  const copyShape = (c, p) => {
    const q = p.clone(), i = K.all.lastIndexOf(q);
    K.all.splice(i, 1);
    for (const k of [...SHAPE, "stretch", "opts", "soft"]) c[k] = q[k];
    c.kids.forEach((k) => { k.gone = k.hidden = true; });
    c.kids.splice(0, c.kids.length, ...q.kids);
    c.kids.forEach((k) => { k.parent = c; });
    K.touch(c);
  };
  const reflect = (f, across) => {
    const d = WORDS[across], r = (v) => V.sub(v, V.mul(d, 2 * V.dot(v, d)));
    return { m: [V.mul(r(f.m[0]), -1), r(f.m[1]), r(f.m[2])], t: r(f.t), s: f.s, flip: !f.flip };
  };
  const same = { apply: (c, op) => { if (op.ready) copyShape(c, K.sourcesOf(op.refs)[0]); op.ready = true; } };
  K.law("instance", { ...same, plain: true });
  K.law("reflection", { ...same, pose: (me, rough, { data, refs }) => reflect(refs.of.seen(me.parent), data.across), measure: (p, { data, refs }) => {
    const a = p.local(), b = reflect(refs.of.seen(p.parent), data.across), error = V.len(V.sub(a.t, b.t));
    return [{ what: "symmetry", expected: 0, actual: error, error, unit: "m" }];
  } });
  K.reflected = (p, across) => {
    const c = p.clone(p.name);
    K.adoptRules(c, []);
    Object.assign(c, { how: null, nudges: [], flip: false, placing: undefined });
    relate(c, "reflection", { across }, { of: p });
    return c;
  };
  K.law("follow", {
    fields: ["count"],
    tied: ["path"],
    solve: ({ count }, { path }, { space }) => {
      const v = K.pathIn(path, space);
      return { closed: v.closed, points: count && v.at ? Array.from({ length: count }, (_, i) => v.at(i / (count - 1))) : v.points };
    },
    apply: (p, op) => { if (op.ready) K.reshape(p, { path: op.value.points }); op.ready = true; },
    tell: ({ points, closed }) => ({ points: points.length, closed }),
    measure: (p, { value: { points, closed } }) => {
      const c = K.core(p), f = p.local(), l = (c.redo?.[1].path ?? c.path()).map((q) => Fr.point(f, q)), ends = closed ? [0] : [0, -1], error = Math.max(...ends.map((i) => V.len(V.sub(l.at(i), points.at(i)))));
      return [{ what: "path", expected: 0, actual: error, error, unit: "m" }];
    },
  });
  K.runAlong = (name, { section, radius, top, ...style }, path, o = {}) => {
    if (!section) return API.tube(name, { ...style, radius, path, ...o });
    const [w, h] = section;
    return API.sweep(name, { ...style, path, profile: [[-w / 2, -h / 2], [w / 2, -h / 2], [w / 2, h / 2], [-w / 2, h / 2]], ...o });
  };
  K.constructors.push(() => {
    const proto = Piece.prototype, { set, instance } = proto;
    proto.set = function (o) {
      const tied = tiedBy(this), bad = Object.keys(o).find((k) => tied.includes(k)), ops = K.relations(this).filter((op) => op.law.sizes);
      if (bad) throw new Error(K.say(this) + ": " + bad + " follows from its " + K.relations(this).map((op) => op.law.as ?? op.kind).join(", ") + " relation. Change that relation with scene.revise, or the parts it depends on");
      const op = ops.find((x) => Object.keys(o).some((k) => x.law.sizes?.includes(k)));
      if (!op) return set.call(this, o);
      const mine = Object.fromEntries(Object.entries(o).filter(([k]) => op.law.sizes.includes(k))), rest = Object.fromEntries(Object.entries(o).filter(([k]) => !op.law.sizes.includes(k)));
      K.transact([op], () => { amend(op, op.law.take?.(mine) ?? mine); if (Object.keys(rest).length) set.call(this, rest); });
      return this;
    };
    proto.instance = function (name, o) {
      const c = instance.call(this, name, o);
      relate(c, "instance", {}, { of: this });
      return c;
    };
    for (const title of ["tube", "limb", "ribbon", "sweep"]) {
      const make = API[title], { define } = make;
      const fn = API[title] = (...args) => {
        const head = typeof args[0] === "string" ? [args[0]] : [], [x, more] = args.slice(head.length), o = x instanceof K.Path ? { path: x, ...more } : x;
        if (!(o?.path instanceof K.Path)) return make(...args);
        const { path, ...style } = o, v = K.glance(() => K.pathIn(path, null)), ring = v.closed && (title === "sweep" || style.section) ? { loop: true } : {};
        const p = make(...head, { ...style, ...ring, path: v.closed && !ring.loop ? [...v.points, v.points[0]] : v.points, ...(v.smooth || title === "sweep" ? {} : { curve: false }) });
        relate(p, "follow", {}, { path });
        return p;
      };
      if (define) Object.defineProperty(fn, "define", { value: define });
    }
    API.strip = (...args) => {
      const [name, { section, ...style }] = K.specArgs(args, "strip");
      K.dims(section, 2, "strip section");
      return K.markRecipe(Object.freeze({ along: (path, o) => K.runAlong(name, { section, ...style }, path, o) }), { make: API.strip, title: "strip", defaults: { section, ...style } });
    };
  });
})();

"use strict";
(() => {
  const { V, Fr, Piece, Spot, Y, relate } = K;
  const SIZES = ["width", "height", "depth"], ENDS = [["left", "right"], ["top", "bottom"], ["front", "back"]];
  const NEAR = 1e-6, TOUCH = 1e-4;
  const restOf = (p) => {
    const value = p.game?.rail?.value ?? p.game?.hinge?.value;
    return value ? K.jointFrame(p, p.local(), -value) : p.local();
  };
  const solid = K.solidOf = (p) => (p.kind === "csg" && p.spec.chain ? K.core(p) : p);
  K.roomChecks = (p, f, size, exact, gap = 0) => {
    const [body, own] = K.bodyIn(p), at = Fr.then(Fr.then(Fr.inv(f), restOf(p)), own), q = solid(body), reach = (d) => V.dot(at.t, d) + at.s * q.sup(Fr.dirBack(at, d)), axes = Fr.ID.m.map((d) => [reach(d), reach(V.mul(d, -1))]);
    if (exact) return axes.flatMap(([a, b], i) => {
      const actual = a + b, shift = (a - b) / 2;
      return [{ what: SIZES[i], expected: size[i], actual, error: Math.abs(actual - size[i]), unit: "m" }, { what: SIZES[i] + " position", expected: 0, actual: shift, error: Math.abs(shift), unit: "m" }];
    });
    const sides = axes.flatMap((l, i) => l.map((far, k) => {
      const side = ENDS[i][k], need = typeof gap === "number" ? gap : gap[side] ?? 0, actual = size[i] / 2 - far;
      return { what: "clearance " + side, expected: need, actual, error: Math.max(0, need - actual), least: true, unit: "m" };
    })), worst = sides.reduce((a, b) => (b.actual - b.expected < a.actual - a.expected ? b : a));
    return [...new Set([worst, ...sides.filter((c) => c.error > NEAR)])];
  };
  K.sizeChecks = (p, size, axes = [0, 1, 2]) => {
    const now = K.core(p).kind === "box" ? V.had(K.core(p).spec.size, K.core(p).stretch) : p.extent;
    return axes.map((i) => ({ what: SIZES[i], expected: size[i], actual: now[i], error: Math.abs(now[i] - size[i]), unit: "m" }));
  };
  const TOUCHES = ["on", "under", "hang", "against", "beside", "connect"];
  const touching = (p) => {
    const kind = p.wiring ? "connect" : p.placement;
    if (!p.base || !TOUCHES.includes(kind)) return null;
    const more = { kind, sources: [p.base] };
    if (p.through) return { ...more, reason: "passes through" };
    if (p.nudges.length) return { ...more, reason: "moved after ." + kind };
    if (p.game?.rail?.value || p.game?.hinge?.value) return { ...more, reason: "opened along its joint" };
    const { gap = 0 } = p.placementData ?? {};
    return { ...more, checks: () => {
      const { distance } = p.distanceTo(p.base), least = Math.max(0, gap), facets = [p, p.base].reduce((s, q) => s + (K.sealed(q) ? 0 : K.slackOf(q)), 0);
      return [{ what: "contact", expected: least, actual: distance, error: Math.max(0, distance - least, least ? least - distance : 0), tolerance: TOUCH + least * 0.02 + facets * 2, unit: "m" }];
    } };
  };
  const shown = (v, unit) => {
    if (typeof v !== "number") return String(v);
    if (unit !== "m") return +v.toPrecision(4) + (unit ? " " + unit : "");
    return Math.abs(v) < 1 ? +(v * 1000).toFixed(3) + " mm" : +v.toFixed(4) + " m";
  };
  const say = (path, relation, c, sources) => path + " · " + relation + ": " + c.what + " should be " + (c.least ? "at least " : c.most ? "at most " : "") + shown(c.expected, c.unit) + ", is " + shown(c.actual, c.unit) + " (off by " + shown(c.error, c.unit) + ")" + (sources.length ? "; follows " + sources.join(", ") : "");
  K.verify = (roots, o = {}) => {
    K.options(o, ["tolerance", "contact", "limit"], "checkDesign");
    const { tolerance = NEAR, contact = true, limit = 200 } = o, issues = [], pending = [], count = { satisfied: 0, violated: 0, unchecked: 0, unresolved: 0 };
    if (!(tolerance >= 0)) throw new Error("checkDesign tolerance must be nonnegative meters");
    K.visitParts(roots, (p, name) => {
      if (K.sealed(p)) return;
      const path = name(p), resolve = (l) => [...new Set(l.filter((q) => q !== p).map((q) => name(K.inner(q)[0] ?? q) ?? q.name))];
      const judge = (relation, sources, checks, from, idle = "nothing to measure at this size") => {
        let list;
        try { list = [].concat(checks()); } catch (e) {
          count.unresolved++;
          return issues.push({ path, relation, kind: relation, status: "unresolved", reason: String(e.message ?? e), sources });
        }
        if (!list.length) return wait(relation, idle, sources);
        const bad = list.filter((c) => !Number.isFinite(c.error) || c.error > Math.max(tolerance, c.tolerance ?? 0));
        count[bad.length ? "violated" : "satisfied"]++;
        const edit = bad.length && from ? K.controlsOf(p).filter((c) => c.cell === from || sources.length && c.cell && !c.cell.piece).map((c) => [c.id, K.valuesOf(c.fields, c.data)]) : [];
        for (const c of bad) issues.push({ path, relation, kind: relation, status: "violated", what: c.what, expected: c.expected, actual: c.actual, error: c.error, tolerance: Math.max(tolerance, c.tolerance ?? 0), unit: c.unit, sources, ...(edit.length && { editable: Object.fromEntries(edit) }), message: say(path, relation, c, sources) });
      };
      const wait = (relation, reason, sources = []) => { count.unchecked++; pending.push({ path, relation, reason, sources }); };
      for (const op of K.relations(p)) {
        const { law } = op, kind = law.as ?? op.kind, sources = resolve(K.sourcesOf(op.refs));
        if (law.measure) judge(op.data.name && kind === "require" ? "require " + op.data.name : kind, sources, () => law.measure(p, op), op);
        else if (!law.plain) wait(kind, "no measurement for this relation", sources);
      }
      const met = touching(p);
      if (met) {
        if (met.reason) wait(met.kind, met.reason, resolve(met.sources));
        else if (!contact) wait(met.kind, "contact checks are off", resolve(met.sources));
        else judge(met.kind, resolve(met.sources), met.checks);
      }
      for (const kind of ["hinge", "rail"]) if (p.game?.[kind]) {
        const { range: [lo, hi], value = API.clamp(0, lo, hi) } = p.game[kind];
        judge(kind, [], () => rangeCheck(value, lo, hi, kind === "rail" ? "m" : "deg"));
      }
      if (p.mated) for (const { rule, checks } of K.mateChecks(p)) judge(rule.name ?? K.toldRule(rule), resolve(rule.ends.flatMap((x) => (x instanceof Piece ? [x] : x?.piece ? [x.piece] : []))), checks, undefined, "only the joint solver checks this rule");
    });
    return { ok: !count.violated && !count.unresolved, checked: count.satisfied + count.violated, ...count, issues: issues.slice(0, limit), pending: pending.slice(0, limit) };
  };
  const rangeCheck = K.rangeCheck = (value, lo, hi, unit) => (value < lo ? { what: "joint value", expected: lo, actual: value, error: lo - value, least: true, unit } : { what: "joint value", expected: hi, actual: value, error: Math.max(0, value - hi), most: true, unit });

  const bound = (what, actual, want, unit) => {
    const [lo, hi] = Array.isArray(want) ? want : [want, want];
    return [...(lo !== undefined && lo !== null ? [{ what, expected: lo, actual, error: Math.max(0, lo - actual), least: lo !== hi, unit }] : []), ...(hi !== undefined && hi !== null && hi !== lo ? [{ what, expected: hi, actual, error: Math.max(0, actual - hi), most: true, unit }] : lo === hi ? [{ what, expected: hi, actual, error: Math.abs(actual - hi), unit }] : [])];
  };
  const axisOf = (p, d) => V.norm(Fr.dir(p.world(), d));
  const CHECKS = {
    clearance: (p, { to, min, max }) => [].concat(to).flatMap((q) => bound("clearance to " + q.name, p.distanceTo(q).distance, [min, max], "m")),
    contact: (p, to) => [].concat(to).map((q) => { const { distance } = p.distanceTo(q); return { what: "contact with " + (q.name ?? "ground"), expected: 0, actual: distance, error: distance, tolerance: TOUCH, unit: "m" }; }),
    size: (p, want) => Object.entries(want).flatMap(([k, v]) => bound(k, K.glance(() => p.extent[SIZES.indexOf(k)]) * K.scaleOf(p), v, "m")),
    level: (p, most) => { const a = API.acosd(API.clamp(V.dot(axisOf(p, Y), Y), -1, 1)), limit = most === true ? 0 : most; return [{ what: "tilt", expected: limit, actual: a, error: Math.max(0, a - limit), most: true, unit: "deg", tolerance: 1e-4 }]; },
    flush: (p, [a, b]) => { const [x, y] = [a, b].map((s) => K.glance(() => s.find(null))), gap = V.dot(V.sub(x.p, y.p), V.norm(y.n)); return [{ what: "flush offset", expected: 0, actual: gap, error: Math.abs(gap), unit: "m" }]; },
    inside: (p, box) => { const r = box instanceof Piece ? API.region(box) : box; return K.glance(() => { const { f, size } = K.roomIn(r, p.parent); return K.roomChecks(p, f, size, false); }); },
    test: (p, fn) => { const r = fn(p); return typeof r === "boolean" ? [{ what: "test", expected: true, actual: r, error: r ? 0 : 1 }] : [{ what: "test", error: Math.abs((r.actual ?? 0) - (r.expected ?? 0)), ...r }]; },
  };
  K.law("require", { measure: (p, { data, refs }) => Object.keys(refs).flatMap((k) => CHECKS[k](p, refs[k])).map((c) => ({ ...c, tolerance: data.tolerance ?? c.tolerance })), tell: (_, { refs }) => K.jsonOf(refs) });
  const needs = [];
  K.requireDesign = (who, spec) => {
    const list = K.flat(typeof who === "string" ? API.scene.get(who) : who), { name, tolerance, ...refs } = spec ?? {};
    if (!list.length || !list.every((p) => p instanceof Piece)) throw new Error("scene.require expects a part, then what must hold: scene.require(drawer, { clearance: { to: side, min: mm(2) } })");
    K.options(refs, Object.keys(CHECKS), "scene.require");
    if (!Object.keys(refs).length) throw new Error("scene.require needs at least one of " + Object.keys(CHECKS).join(", "));
    if (refs.size) for (const k of Object.keys(refs.size)) if (!SIZES.includes(k)) throw new Error("scene.require size accepts width, height and depth");
    if (refs.flush && !(Array.isArray(refs.flush) && refs.flush.length === 2 && refs.flush.every((x) => x instanceof Spot))) throw new Error("scene.require flush expects two faces");
    list.forEach((p) => { relate(p, "require", { name, tolerance }, refs); needs.push(p); });
    return who;
  };
  K.tellNeeds = () => {
    if (!needs.length) return;
    const { issues } = K.verify([...new Set(needs)], { contact: false });
    for (const c of issues) if (c.relation.startsWith("require")) engine.call("__warn", c.message ?? c.path + " · " + c.relation + ": " + c.reason);
  };
})();

"use strict";
(() => {
  const f = {};
  const { mm } = API, dims = (o, d) => ({ ...d, ...Object.fromEntries(Object.entries(o ?? {}).filter(([, v]) => v !== undefined)) });
  const named = (args, name) => (typeof args[0] === "string" ? args : [name, ...args]);
  const plank = (x, mat) => API.board(typeof x === "number" ? { thick: x, mat } : { mat, ...x });
  f.pull = (...args) => {
    const [name, o] = named(args, "pull"), { length, section, reach, mat } = dims(o, { length: mm(96), section: mm([10, 10]), reach: mm(28) });
    const grip = API.box("grip", { size: [length, section[1], section[0]], round: mm(2) }).center([0, 0, reach - section[0] / 2]);
    const posts = [-1, 1].map((s) => API.box("post", { size: [section[0], section[1], reach - section[0] + mm(0.2)] }).center([s * (length / 2 - section[0]), 0, (reach - section[0]) / 2]));
    return API.group(name, [grip, posts], { mat });
  };
  f.knob = (...args) => {
    const [name, o] = named(args, "knob"), { radius, height, mat } = dims(o, { radius: mm(14), height: mm(24) });
    return API.lathe(name, { mat, profile: [{ radius: radius * 0.45, height: 0 }, { radius: radius * 0.4, height: height * 0.45 }, { radius, height: height * 0.7, round: radius * 0.25 }, { radius: radius * 0.85, height, round: radius * 0.3 }, { radius: 0, height }] }).lay("front");
  };
  const fitted = (handle, mat) => (handle === false ? null : typeof handle === "function" ? handle() : handle === "knob" ? f.knob({ mat }) : f.pull({ mat }));
  f.drawer = (...args) => {
    const [name, o] = named(args, "drawer"), { wall, bottom, front, mat, handle, metal, travel, open, play } = dims(o, { wall: mm(12), bottom: mm(6), front: mm(18), play: mm(2), open: 0 });
    return API.recipe(({ width, height, depth }) => {
      const box = API.tray("box", { size: [width - 2 * play, height - 2 * play, depth - play], wall: plank(wall, mat), bottom: plank(bottom, mat), front: plank(front, mat) }), grip = fitted(handle, metal), run = travel ?? depth * 0.85;
      const parts = grip ? [box, grip.against(box.wall("front").front)] : [box];
      return API.group(name, parts, { slots: { body: box }, float: true }).rail("front", [0, run], { value: open * run });
    });
  };
  f.door = (...args) => {
    const [name, o] = named(args, "door"), { thick, side, mat, panel, handle, metal, open, limit, play } = dims(o, { thick: mm(18), side: "left", open: 0, limit: 110, play: mm(2) });
    if (!["left", "right"].includes(side)) throw new Error("furniture.door side must be left or right");
    return API.recipe(({ width, height, depth }) => {
      if (thick > depth) throw new Error("This space is shallower than the door. Fit the door into space.face(\"front\", thickness)");
      const size = [width - 2 * play, height - 2 * play, thick], leaf = panel ? f.panelled("leaf", { size, mat, ...(panel === true ? {} : panel) }) : API.box("leaf", { size, mat }), grip = fitted(handle, metal), far = side === "left" ? "right" : "left";
      const parts = grip ? [leaf, grip.against(leaf.front, { [far]: size[0] / 2 - mm(40), spin: handle === "knob" ? 0 : 90 })] : [leaf];
      return API.group(name, parts, { slots: { body: leaf }, float: true }).hinge(side, [0, limit], { value: open * limit });
    });
  };
  f.panelled = (...args) => {
    const [name, o] = named(args, "panelled"), { size, rail, inset, mat, glass } = dims(o, { rail: mm(60), inset: mm(6) }), slab = API.box("frame", { size, mat });
    const cut = slab.front.cutout("panel", { size: [size[0] - 2 * rail, size[1] - 2 * rail] });
    const fill = cut.face("front", size[2] - inset).fit(API.board("panel", mm(6), { mat: glass ?? mat }));
    return API.group(name, [slab, fill]);
  };
  f.shelves = (room, o) => {
    const { count, thick, mat } = dims(o, { count: 2, thick: mm(18) });
    return room.split({ along: "up", count: count + 1, divider: plank(thick, mat) });
  };
  f.cabinet = (...args) => {
    const [name, o] = named(args, "cabinet"), { size, panel, back, plinth, overhang, columns, rows, mat, fill } = dims(o, { panel: mm(18), back: mm(6), plinth: 0, overhang: 0 });
    const side = plank(panel, mat), body = API.frame("case", { size, left: side, right: side, top: side.derive({ overhang }), bottom: side.derive({ up: plinth }), back: plank(back, mat) });
    const split = (room, along, t) => (t === undefined ? [room] : room.split({ along, ...(Array.isArray(t) ? { tracks: t } : { count: t }), divider: side }));
    const parts = [];
    split(body.inside, "right", columns).forEach((column, c) => split(column, "down", typeof rows === "function" ? rows(c) : rows).forEach((cell, r) => {
      const made = fill?.(cell, c, r);
      if (made) parts.push(API.kindOf(made) === "recipe" ? cell.fit(made) : made);
    }));
    return API.group(name, [body, ...parts], { slots: { case: body } });
  };
  f.table = (...args) => {
    const [name, o] = named(args, "table"), { size, thick, leg, inset, splay, apron, round, mat } = dims(o, { thick: mm(30), leg: mm([48, 48]), inset: mm(60), splay: 0, apron: mm([22, 90]), round: mm(4) }), [w, h, d] = size;
    const top = API.board("top", { size: [w, d], thick, mat, round }).pin([0, h, 0], { by: "top" }), at = API.corners(top.bottom, { inset }), legs = at.map((p) => (typeof leg === "number" ? API.rod("leg", { radius: leg / 2, top: leg / 2, mat }) : API.post("leg", { section: leg, mat })).support(p, { to: API.ground, splay }));
    const across = typeof leg === "number" ? leg / 2 : leg[0] / 2, rails = apron ? at.edges((a, b) => API.beam("apron", { section: apron, mat }).between(a, b, { below: top, trim: across })) : [];
    return API.group(name, [top, legs, rails], { slots: { top } });
  };
  f.stool = (...args) => {
    const [name, o] = named(args, "stool"), { height, radius, thick, legs: count, splay, rung, mat } = dims(o, { height: 0.46, radius: 0.17, thick: mm(34), legs: 3, splay: 9, rung: 0.36 });
    const seat = API.cyl("seat", { radius, height: thick, round: thick / 3, mat }).pin([0, height, 0], { by: "top" }), legs = API.ring(seat.bottom, { count, radius: "66%" }).map((at) => API.rod("leg", { radius: mm(13), top: mm(18), mat }).support(at, { to: API.ground, splay, sink: mm(4) }));
    return API.group(name, [seat, legs, rung ? legs.loop({ along: rung }, (a, b) => API.tube("rung", { path: [a, b], radius: mm(8.5), mat })) : []]);
  };
  API.furniture = Object.freeze(f);
})();

"use strict";
(() => {
  const b = {};
  const { mm } = API, dims = (o, d) => ({ ...d, ...Object.fromEntries(Object.entries(o ?? {}).filter(([, v]) => v !== undefined)) });
  const named = (args, name) => (typeof args[0] === "string" ? args : [name, ...args]);
  b.wall = (...args) => {
    const [name, o] = named(args, "wall"), { length, height, thick, mat, openings } = dims(o, { height: 2.7, thick: 0.2, openings: {} }), wall = API.box(name, { size: [length, height, thick], mat, round: 0 });
    for (const [label, { size: [w, h], sill = 0, at = 0, ...more }] of Object.entries(openings)) {
      if (sill + h > height) throw new Error("building.wall opening " + label + " is taller than the wall");
      wall.front.cutout(label, { size: [w, h], at: [at, sill + h / 2 - height / 2], free: sill === 0, ...more });
    }
    return wall;
  };
  b.window = (...args) => {
    const [name, o] = named(args, "window"), { frame, depth, rows, columns, bar, glass, mat, pane, sill } = dims(o, { frame: mm(50), depth: mm(70), rows: 1, columns: 1, bar: mm(28), glass: mm(6) });
    return API.recipe((size) => {
      const deep = Math.min(depth, size.depth), space = API.region("opening", { size: [size.width, size.height, deep], center: [0, 0, 0] }), side = API.board({ thick: frame, mat }), rail = API.board({ thick: bar, mat });
      const body = API.frame("frame", { size: [size.width, size.height, deep], left: side, right: side, top: side, bottom: side }).center(space.center), inner = body.inside.split({ along: "down", count: rows, divider: rail });
      const cells = inner.flatMap((row) => [...row.split({ along: "right", count: columns, divider: rail })]), panes = cells.map((cell) => cell.face("front", deep / 2 + glass / 2).face("back", glass).fit(API.board("pane", glass, { mat: pane ?? API.mat.glass(), round: 0 })));
      const ledge = sill ? [API.box("sill", { size: [size.width, mm(30), deep + sill], mat }).center([0, -size.height / 2 + mm(15), sill / 2])] : [];
      return API.group(name, [body, ...panes, ...ledge], { slots: { body } });
    });
  };
  b.door = (...args) => {
    const [name, o] = named(args, "door"), { frame, depth, thick, side, open, limit, mat, leaf, handle, metal, play } = dims(o, { frame: mm(45), depth: mm(100), thick: mm(40), side: "left", open: 0, limit: 95, play: mm(3) });
    return API.recipe((size) => {
      const deep = Math.min(depth, size.depth), jamb = API.board({ thick: frame, mat }), body = API.frame("frame", { size: [size.width, size.height, deep], left: jamb, right: jamb, top: jamb }).center([0, 0, 0]);
      const gap = { left: play, right: play, top: play, bottom: play * 2 }, far = side === "left" ? "right" : "left", swing = body.inside.face("front", thick).fit(({ width, height, depth: d }) => {
        const panel = API.box("leaf", { size: [width, height, d], mat: leaf ?? mat });
        const grip = handle === false ? [] : [handle?.() ?? API.furniture.knob({ mat: metal ?? API.mat.steel() })].map((p) => p.against(panel.front, { [far]: width / 2 - mm(60), down: height / 2 - 1 }));
        return API.group("swing", [panel, ...grip], { slots: { body: panel }, float: true });
      }, { gap });
      return API.group(name, [body, swing.hinge(side, [0, limit], { value: open * limit })], { slots: { body } });
    });
  };
  b.room = (...args) => {
    const [name, o] = named(args, "room"), { size, thick, floor, mat, floorMat, openings } = dims(o, { thick: 0.2, floor: 0.15, openings: {} }), [w, h, d] = size;
    const wall = (side, length) => b.wall(side, { length, height: h, thick, mat, openings: openings[side] });
    const walls = { front: wall("front", w).at([0, 0, (d - thick) / 2]), back: wall("back", w).at([0, 0, -(d - thick) / 2], { spin: 180 }), left: wall("left", d - 2 * thick).at([(w - thick) / 2, 0, 0], { spin: 90 }), right: wall("right", d - 2 * thick).at([-(w - thick) / 2, 0, 0], { spin: -90 }) };
    const slab = API.box("floor", { size: [w, floor, d], mat: floorMat ?? mat, round: 0 }).at([0, -floor, 0]);
    return API.group(name, [slab, ...Object.values(walls)], { slots: { floor: slab, ...walls } });
  };
  b.fill = (wall, recipes) => Object.entries(recipes).map(([label, recipe]) => wall.opening(label).fit(recipe));
  b.railing = (...args) => {
    const [name, along, o] = typeof args[0] === "string" ? args : ["railing", ...args], { height, spacing, post, rail, lines, mat } = dims(o, { height: 1, spacing: 0.9, post: mm(18), rail: mm(22), lines: 2 }), base = API.path(along);
    const top = base.offset(0, height), posts = base.anchors({ spacing }).map((at) => API.rod("post", { radius: post, height, mat }).pin(at, { by: "root" }));
    const wires = Array.from({ length: lines }, (_, i) => API.tube("line", { path: base.offset(0, height * (i + 1) / (lines + 1)), radius: mm(4), mat, through: true }));
    return API.group(name, [posts, API.tube("handrail", { path: top, radius: rail, mat, through: true }), wires]);
  };
  b.truss = (...args) => {
    const [name, lower, upper, o] = typeof args[0] === "string" ? args : ["truss", ...args], { bays, chord, web, mat } = dims(o, { bays: 6, chord: mm(40), web: mm(22) }), [a, c] = [API.path(lower), API.path(upper)];
    const low = a.sample({ count: bays + 1 }), high = c.sample({ count: bays + 1 }), rod = (label, p, q) => API.rod(label, { radius: web, mat, through: true }).between(p, q);
    return API.group(name, [API.tube("lower chord", { path: a, radius: chord, mat, through: true }), API.tube("upper chord", { path: c, radius: chord, mat, through: true }), low.map((p, i) => rod("post", p, high[i])), low.slice(1).map((p, i) => (i < bays / 2 ? rod("diagonal", low[i + 1], high[i]) : rod("diagonal", low[i], high[i + 1])))]);
  };
  API.building = Object.freeze(b);
})();

"use strict";
(() => {
  const m = {};
  const { mm } = API, dims = (o, d) => ({ ...d, ...Object.fromEntries(Object.entries(o ?? {}).filter(([, v]) => v !== undefined)) });
  const named = (args, name) => (typeof args[0] === "string" && !/^M\d/.test(args[0]) ? args : [name, ...args]);
  const METRIC = { M2: [2, 4, 1.4, 1.6, 3.8, 2], "M2.5": [2.5, 5, 1.7, 2, 4.5, 2.5], M3: [3, 5.5, 2, 2.4, 5.5, 3], M4: [4, 7, 2.8, 3.2, 7, 4], M5: [5, 8, 3.5, 4.7, 8.5, 5], M6: [6, 10, 4, 5.2, 10, 6], M8: [8, 13, 5.3, 6.8, 13, 8], M10: [10, 16, 6.4, 8.4, 16, 10], M12: [12, 18, 7.5, 10.8, 18, 12], M16: [16, 24, 10, 14.8, 24, 16], M20: [20, 30, 12.5, 18, 30, 20] };
  m.metric = (size) => {
    const row = METRIC[size];
    if (!row) throw new Error("Unknown thread " + size + ". Options: " + Object.keys(METRIC).join(", "));
    const [d, flats, head, nut, cap, capHeight] = row;
    return { radius: mm(d / 2), clearance: mm(d / 2 + Math.max(0.2, d * 0.05)), tapped: mm(d * 0.425), flats: mm(flats), head: mm(head), nut: mm(nut), cap: mm(cap / 2), capHeight: mm(capHeight) };
  };
  const hex = (flats) => Array.from({ length: 6 }, (_, i) => [flats / Math.sqrt(3) * API.cosd(i * 60), flats / Math.sqrt(3) * API.sind(i * 60)]);
  const steel = () => API.mat.steel();
  m.bolt = (...args) => {
    const [name, size, o] = named(args, "bolt"), { length, head, mat } = dims(o, { length: mm(20), head: "hex" }), g = m.metric(size);
    const top = head === "hex" ? API.slab("head", { outline: hex(g.flats), depth: g.head, round: g.head * 0.08 }).at([0, 0, 0]) : API.cyl("head", { radius: g.cap, height: g.capHeight, round: mm(0.4) }).at([0, 0, 0]);
    if (head === "socket") top.subtract(API.slab("key", { outline: hex(g.radius * 1.6), depth: g.capHeight }).at([0, g.capHeight * 0.45, 0]));
    const shank = API.cyl("shank", { radius: g.radius, height: length, round: g.radius * 0.2 }).at([0, -length, 0]);
    return API.group(name, [top, shank], { mat: mat ?? steel(), through: true, spots: { seat: [0, 0, 0], tip: [0, -length, 0], axis: shank.axis } }).port("seat", { axis: shank.axis, seat: shank.top, type: "plug", size: g.radius * 2, play: (g.clearance - g.radius) * 2 });
  };
  m.nut = (...args) => {
    const [name, size, o] = named(args, "nut"), { mat } = dims(o, {}), g = m.metric(size);
    return API.slab(name, { outline: hex(g.flats), depth: g.nut, round: g.nut * 0.08, holes: [Array.from({ length: 28 }, (_, i) => [g.radius * API.cosd(i * 360 / 28), g.radius * API.sind(i * 360 / 28)])], mat: mat ?? steel(), through: true });
  };
  m.washer = (...args) => {
    const [name, size, o] = named(args, "washer"), { mat } = dims(o, {}), g = m.metric(size), r = g.clearance, out = g.flats * 0.62, h = g.radius * 0.35;
    return API.lathe(name, { mat: mat ?? steel(), through: true, profile: [{ radius: r, height: 0 }, { radius: out, height: 0 }, { radius: out, height: h }, { radius: r, height: h }, { radius: r, height: 0 }] });
  };
  m.fasten = (face, at, size, o) => {
    const { length, head, washer, mat, hole, depth } = dims(o, { length: mm(20), head: "hex", washer: true, hole: "hole" }), g = m.metric(size), list = Array.isArray(at) && typeof at[0] !== "number" ? at : [at];
    const holes = face.drill(list, { name: hole, radius: g.clearance, depth });
    return holes.map(({ mouth }) => {
      const ring = washer ? [m.washer(size, { mat }).on(mouth, { follow: true, by: "origin" })] : [], bolt = m.bolt(size, { length, head, mat }).on(mouth, { follow: true, by: "origin", gap: washer ? g.radius * 0.35 : 0 });
      return API.group("fastener", [bolt, ...ring], { through: true });
    });
  };
  m.standoff = (...args) => {
    const [name, size, o] = named(args, "standoff"), { height, mat, radius } = dims(o, { height: mm(8) }), g = m.metric(size);
    const post = API.cyl(name, { radius: radius ?? g.radius * 2.1, height, mat, round: mm(0.3) });
    post.top.drill([0, 0], { radius: g.tapped, depth: height * 0.85 });
    return post;
  };
  m.bearing = (...args) => {
    const [name, o] = named(args, "bearing"), { bore, outer, width, balls, mat } = dims(o, { bore: mm(8), outer: mm(22), width: mm(7), balls: 8 }), a = bore / 2, d = outer / 2, wall = (d - a) * 0.28, mid = (a + d) / 2, r = (d - a) / 2 - wall * 0.55;
    const ring = (label, from, to) => API.lathe(label, { profile: [{ radius: from, height: -width / 2 }, { radius: to, height: -width / 2, round: wall * 0.2 }, { radius: to, height: width / 2, round: wall * 0.2 }, { radius: from, height: width / 2 }, { radius: from, height: -width / 2 }] });
    const inner = ring("inner", a, a + wall), outerRing = ring("outer", d - wall, d), set = Array.from({ length: balls }, (_, i) => API.ball("ball", { radius: r, through: true }).center([mid * API.sind(i * 360 / balls), 0, mid * API.cosd(i * 360 / balls)]));
    return API.group(name, [inner, outerRing, set], { mat: mat ?? steel(), spots: { axis: inner.axis } }).port("bore", { axis: inner.axis, seat: inner.top, type: "plug", size: bore, play: mm(0.05) }).port("seat", { axis: outerRing.axis, seat: outerRing.bottom, type: "plug", size: outer, play: mm(0.05) });
  };
  m.shaft = (...args) => {
    const [name, o] = named(args, "shaft"), { radius, length, chamfer, mat } = dims(o, { chamfer: mm(0.5) }), rod = API.cyl(name, { radius, height: length, mat: mat ?? steel(), round: 0 });
    if (chamfer) rod.edge("top").chamfer(chamfer).edge("bottom").chamfer(chamfer);
    return rod.port("end", { axis: rod.axis, seat: rod.top, type: "plug", size: radius * 2, play: mm(0.05) });
  };
  m.flange = (...args) => {
    const [name, o] = named(args, "flange"), { radius, thick, bore, bolts, size, hub, mat } = dims(o, { thick: mm(8), bore: 0, bolts: 4, size: "M6" }), g = m.metric(size), disc = API.cyl(name, { radius, height: thick, mat: mat ?? steel(), round: mm(0.5) });
    if (hub) disc.top.boss("hub", { radius: hub.radius, height: hub.height });
    if (bore) disc.top.cutout("bore", { radius: bore });
    const inner = hub?.radius ?? bore;
    disc.top.drill(API.ring(disc.top, { count: bolts, radius: (radius + inner) / 2 }), { name: "bolt", radius: g.clearance });
    return disc;
  };
  m.bracket = (...args) => {
    const [name, o] = named(args, "bracket"), { size, thick, holes, thread, gusset, mat } = dims(o, { thick: mm(4), holes: 2, thread: "M4" }), [w, h, d] = size, g = m.metric(thread);
    const foot = API.box("foot", { size: [w, thick, d] }).at([0, 0, 0]), back = API.box("back", { size: [w, h, thick] }).at([0, 0, (thick - d) / 2]);
    for (const face of [foot.top, back.front]) face.drill(API.line(face, { along: "right", count: holes, inset: w * 0.18 }), { radius: g.clearance });
    const ribs = gusset ? [-1, 1].map((s) => API.gusset("gusset", foot.top, back.front, { size: Math.min(h, d) * 0.45, thick, at: s * (w / 2 - thick / 2) })) : [];
    return API.union(name, foot, back, ...ribs, { mat: mat ?? steel() });
  };
  API.machine = Object.freeze(m);
})();

"use strict";
(() => {
  const c = {};
  const { mm } = API, dims = (o, d) => ({ ...d, ...Object.fromEntries(Object.entries(o ?? {}).filter(([, v]) => v !== undefined)) });
  const named = (args, name) => (typeof args[0] === "string" ? args : [name, ...args]);
  c.standoffs = (floor, at, o) => {
    const { height, radius, thread, name } = dims(o, { height: mm(6), thread: "M3", name: "standoff" }), g = API.machine.metric(thread), list = [...at];
    const posts = list.map((x, i) => floor.boss(name + (i + 1), { radius: radius ?? g.radius * 2, height, at: x }));
    return posts;
  };
  c.enclosure = (...args) => {
    const [name, o] = named(args, "enclosure"), { size, wall, lid, lip, round, mat, lidMat, play, screws, vents, feet, board } = dims(o, { wall: mm(2), lid: mm(6), lip: mm(2), round: mm(2), play: mm(0.2) }), [w, h, d] = size, body = h - lid;
    const base = API.box("base", { size: [w, body, d], mat, round: 0 }).round(round, ["upright", "bottom"]).at([0, 0, 0]).shell({ wall, open: "top" });
    const cover = API.box("lid", { size: [w, lid, d], mat: lidMat ?? mat, round: 0 }).round(round, ["upright", "top"]).at([0, body, 0]).shell({ wall, open: "bottom" });
    const inner = base.inside, parts = [base, cover];
    if (lip) parts.push(API.region("lip", { size: [w - 2 * wall - 2 * play, lip * 2, d - 2 * wall - 2 * play], center: [0, body, 0] }).fit(({ width, height, depth }) => API.shell("lip", { size: [width, height, depth], wall: wall * 0.6, open: ["top", "bottom"], mat: lidMat ?? mat, through: true })));
    if (screws) {
      const { thread = "M3", inset = mm(7) } = screws, g = API.machine.metric(thread), marks = [[1, 1], [-1, 1], [-1, -1], [1, -1]].map(([x, z]) => [x * (w / 2 - inset), z * (d / 2 - inset)]);
      const posts = marks.map(([x, z]) => API.cyl("post", { radius: g.radius * 2, height: body - wall, mat, round: 0, through: true }).at([x, wall, z]));
      posts.forEach((p) => p.top.drill([0, 0], { radius: g.tapped, depth: mm(10) }));
      parts.push(posts);
      cover.top.drill(marks, { name: "screw", radius: g.clearance, counterbore: { radius: g.cap + mm(0.3), depth: Math.min(wall * 0.6, g.capHeight) } });
    }
    if (vents) { const { side = "back", count = 8, size: slot = mm([2, 24]), gap = mm(3) } = vents; base[side].vents({ count, gap, size: slot, round: slot[0] * 0.45, depth: wall * 1.5 }); }
    if (feet) parts.push(base.bottom.feet({ inset: mm(12), radius: mm(6), height: mm(3), mat: API.mat.rubber(), ...(feet === true ? {} : feet) }));
    if (board) {
      const { size: [bw, bd], rise = mm(5), thick = mm(1.6), mat: green } = board;
      parts.push(API.box("board", { size: [bw, thick, bd], mat: green ?? { color: "#1f6b45", rough: 0.5 } }).at([0, wall + rise, 0]), [[1, 1], [-1, 1], [-1, -1], [1, -1]].map(([x, z]) => API.cyl("spacer", { radius: mm(2.5), height: rise, mat, round: 0 }).at([x * (bw / 2 - mm(4)), wall, z * (bd / 2 - mm(4))])));
    }
    const host = API.group(name, parts, { slots: { base, lid: cover } });
    return Object.defineProperty(host, "space", { value: inner });
  };
  API.casing = Object.freeze(c);
})();

"use strict";
(() => {
  const { Fr, Piece, Spot, Point } = K;
  const FLAGS = ["afloat", "through", "crew", "hidden", "husk", "slight", "asis", "own", "hung", "tagged", "key", "soft"];
  const keep = (o, keys) => Object.fromEntries(keys.filter((k) => o[k] !== undefined && o[k] !== false && o[k] !== null).map((k) => [k, o[k]]));
  const tidy = (x) => (typeof x === "number" ? (Number.isFinite(x) ? +x.toPrecision(12) : null) : x);
  const recorder = (full) => {
    const ids = new Map(), parts = [], cells = new Map(), list = [], notes = [], wait = [];
    const outer = (p) => (p.parent?.kind === "csg" && p.parent.spec.chain && p.parent.kids[0] === p ? p.parent : p);
    const note = (p, why) => { notes.push({ part: p.name, reason: why }); return undefined; };
    const part = (p) => {
      if (!ids.has(p)) {
        ids.set(p, ids.size);
        wait.push(p);
        if (p.parent) part(outer(p.parent));
      }
      return ids.get(p);
    };
    const cell = (c) => {
      if (cells.has(c)) return cells.get(c);
      const id = cells.size, row = { id, kind: c.kind };
      cells.set(c, id);
      if (c.piece) part(c.piece);
      const refs = enc(c.refs), { ready, step, lay, made, style, tool } = c;
      Object.assign(row, { data: enc(c.data), refs, ...(c.owner && { owner: part(c.owner) }), ...(c.piece && { part: part(c.piece) }) }, enc(keep({ ready, step, lay, made, style, tool }, ["ready", "step", "lay", "made", "style", "tool"])));
      if (c.make) row.lost = "builder";
      list.push(row);
      return id;
    };
    const look = (m) => {
      const s = K.stockOf(m);
      if (s) { const c = s.cut ? s.cut() : s; return { $stock: [c.stock.kind, c.stock.spec, c.how, c.finish] }; }
      const id = typeof m === "string" ? m : m.mat, own = K.selfOf(id);
      return own ? { $look: [own[0], own[1]] } : { $mat: id };
    };
    const words = (dirs) => dirs.map((d) => K.sideWord(d));
    const spot = (x) => {
      const c = K.cellOf(x);
      if (c) return { $at: cell(c), index: x.index, off: x.off3 };
      if (x === API.ground) return { $ground: 1 };
      if (x instanceof K.Socket) return { $socket: part(x.piece), name: x.name };
      if (x instanceof K.Line) return x.sides ? { $edge: part(x.piece), sides: words(x.sides), off: x.off } : x.label === "axis" ? { $axis: part(x.piece), off: x.off } : { $hole: part(x.piece), name: x.label, back: x.back };
      if (x instanceof K.Corner) return { $corner: part(x.piece), sides: words(x.dirs) };
      if (x instanceof K.Middle) return { $mid: part(x.piece) };
      if (x instanceof K.RowPoint) return { $between: [enc(x.a), enc(x.b)], t: x.t };
      if (x instanceof K.ContourPoint) return { $place: [x.p, x.m[1], x.m[2]] };
      if (x instanceof K.Inner) return { $inner: part(x.piece), at: x.at };
      if (x instanceof Point) return { $point: [x.p, x.n], ...(x.piece && { part: part(x.piece) }) };
      return { $face: part(x.piece), d: x.d, ...keep({ off: Object.keys(x.off).length ? x.off : undefined, turns: x.turns.length ? x.turns : undefined, end: x.end, sky: x.sky }, ["off", "turns", "end", "sky"]), ...(x.end === 0 && { end: 0 }) };
    };
    const enc = (x) => {
      if (x === null || ["string", "boolean", "number"].includes(typeof x)) return tidy(x);
      if (x === undefined || typeof x === "symbol") return undefined;
      if (x instanceof Piece) return { $part: part(outer(x)) };
      if (x === API.ground || x instanceof Spot || x instanceof Point) return spot(x);
      if (x instanceof K.Cell) return { $cell: cell(x) };
      if (x instanceof K.Room) return { $room: cell(K.cellOf(x)), name: x.name, attach: K.regionData(x).meta.attach };
      if (x instanceof K.Path) return { $path: cell(K.cellOf(x)) };
      if (K.isContour(x)) return { $contour: x.points };
      if (K.stockOf(x) || typeof x.mat === "string") return look(x);
      if (Array.isArray(x)) return Array.from(x, (v) => enc(v) ?? null);
      if (typeof x === "function" || !K.plainData(x)) return undefined;
      return Object.fromEntries(Object.entries(x).map(([k, v]) => [k, enc(v)]).filter(([, v]) => v !== undefined));
    };
    const rest = (p) => {
      const value = p.game?.rail?.value ?? p.game?.hinge?.value, f = p.local(), g = value ? K.jointFrame(p, f, -value) : f;
      return [g.m, g.t, g.s, g.flip ? 1 : 0].map((x) => (Array.isArray(x) ? x.flat().map(tidy) : x));
    };
    const solid = (c) => {
      if (!full || c.kind !== "mesh" || c.redo && (c.redo[0] !== "mesh.kept" || c.redo[1].sheet && !c.redo[1].sheet.edges)) return {};
      const f = c.ids && !c.redo ? c.world() : undefined, from = c.redo ? { key: c.redo[1].key } : { id: c.ids?.[0] ?? c.spec.id, ...(f && { frame: { m: f.m, t: f.t, s: f.s, flip: f.flip }, stretch: c.stretch }) };
      const got = c.shared && !c.redo ? null : K.tellOff("__feel", { op: "pack", ...from }, K.say(c));
      if (!got?.data) note(c, got ? "has too many triangles to save, so only its box is saved" : "has no mesh to save, so only its box is saved");
      else if (!c.redo && c.opts.mat == null) note(c, "keeps its shape, but not the materials it was imported with");
      return got ? { mesh: got.data ?? undefined, box: got.box } : {};
    };
    const body = (c) => ({ kind: c.kind, spec: enc({ ...c.spec, box: undefined, steps: undefined, chain: undefined }), opts: enc({ ...c.opts, mat: undefined }), ...(c.stretch.some((k) => k !== 1) && { stretch: c.stretch }), ...(c.raw ? { raw: enc(c.raw) } : c.path && !c.raw ? { path: c.path() } : {}), ...(c.redo && { redo: enc(c.redo) }), ...(c.born && { born: { title: c.born.title, args: enc(c.born.args), own: c.born.own } }), ...keep(c, ["own", "asis", "drawn"].filter((k) => typeof c[k] === "boolean")), ...solid(c) });
    const surface = (p, stock = p.stock) => (stock && p.opts.mat != null ? look(stock) : p.opts.mat != null ? look(p.opts.mat) : undefined);
    const record = (p) => {
      const kids = p.kids, at = p.placing, moves = p.nudges.map((n) => n.data), stepped = p.kind === "csg", chain = stepped && p.spec.chain, core = chain ? K.core(p) : p, out = { id: ids.get(p), name: p.name, ...keep(p, FLAGS), ...(p.size !== 1 && { size: p.size }), ...(p.flip && { flip: true }), frame: rest(p), ...(p.parent && { parent: part(outer(p.parent)) }), ...(chain && core.husk && { husk: true }) };
      const cutter = p.parent?.kind === "csg";
      if (at && !cutter && !(p.stood?.how ?? p.how)?.op && !moves.some((m) => m === undefined)) Object.assign(out, { placing: { method: at.method, args: at.args.slice(0, at.args.findLastIndex((x) => x !== undefined) + 1).map(enc) }, ...(moves.length && { moves: enc(moves) }) });
      else if (p.nudges.length && !cutter) note(p, "was nudged by a function, so its position is saved as a fixed frame");
      out.body = p.kind === "group" ? { kind: "group", opts: enc({ ...p.opts, mat: undefined }) } : chain ? body(core) : stepped ? { kind: "csg", opts: enc({ ...p.opts, mat: undefined }) } : body(p);
      const mat = surface(p), inner = chain ? surface(core, core.stock ?? p.stock) : undefined, extents = p.kind === "mesh" ? p.extent : undefined;
      if (mat) out.mat = mat;
      if (inner) out.coreMat = inner;
      if (extents) out.extent = extents;
      if (stepped) out.steps = p.spec.steps.map((s) => enc(s));
      const ids2 = (l) => l.filter((k) => !k.gone).map(part);
      if (kids.length) out.kids = ids2(chain ? kids.slice(1) : kids);
      if (chain && core.kids.length) out.coreKids = ids2(core.kids);
      if (p.game) out.game = enc(p.game);
      const slots = kids.map((k) => [K.groupSlot(k)?.name, k]).filter(([n, k]) => n && k.parent === p);
      if (slots.length) out.slots = Object.fromEntries(slots.map(([n, k]) => [n, part(k)]));
      if (p.spots) out.spots = Object.fromEntries(Object.entries(p.spots).map(([k, s]) => [k, s instanceof K.Socket ? { $how: enc({ ...s.how, at: s.how.at }) } : enc(s)]));
      const ports = K.portsOf(p);
      if (ports.length) out.ports = ports.map(({ owner, ...x }) => enc(x));
      const rooms = [...K.openingsOf(p)];
      if (rooms.length) out.openings = rooms.map(([name, r]) => [name, cell(K.cellOf(r))]);
      if (p.mated) {
        if (p.mated.rules.some(K.planned)) note(p, "uses stairs, a roof or a route, so its joints are saved as fixed frames");
        else out.mated = p.mated.rules.map(({ kind, ends, joint, name, value, ...more }) => enc({ [kind]: kind === "fix" ? [ends] : ends, ...(name && { name }), ...more, ...(joint ? { value: p.mated.values[name] } : value !== undefined && { value }) }));
      }
      if (p.states || p.clicks) note(p, "has click states, which are not saved");
      if (p.unit) out.unit = { id: p.unit.id, params: enc(p.unit.params), error: p.unit.error, game: enc(p.unit.game) };
      const rulesOf = K.relations(p);
      if (rulesOf.length) out.rules = rulesOf.map(cell);
      const at2 = K.memberOf(p);
      if (at2) out.member = { cell: cell(at2.cell), index: at2.index, count: at2.count };
      parts.push(out);
    };
    return { part, run() { while (wait.length) record(wait.pop()); return { parts: parts.sort((a, b) => a.id - b.id), cells: list.sort((a, b) => a.id - b.id), notes }; }, ids, cells };
  };
  const taken = (full) => K.glance(() => {
    const r = recorder(full), roots = K.roots();
    roots.forEach(r.part);
    return { r, roots, data: r.run() };
  });
  K.snapshot = (full = true) => {
    const { r, roots, data } = taken(full);
    return JSON.parse(JSON.stringify({ format: "livwerk.design", version: 1, tick: K.tick, roots: roots.map((p) => r.ids.get(p)), ...data }));
  };

  const ROLE = { region: "region space bounds inset side slice avoid split cell between extrude", pattern: "ring corners-of grid line moved mirrored projected crossed stations matched", path: "parabola arc polyline centerline border offset rounded stretch reversed", position: "point foot-of" };
  const roleOf = (kind) => Object.keys(ROLE).find((k) => ROLE[k].split(" ").includes(kind)) ?? "relation";
  K.graph = (o = {}) => {
    K.options(o, ["only"], "graph");
    const only = o.only === undefined ? null : [].concat(o.only), roles = ["piece", "region", "pattern", "path", "position", "relation", "joint", "port"];
    if (only?.some((k) => !roles.includes(k))) throw new Error("graph only accepts " + roles.join(", "));
    const { r } = taken(), nodes = [], edges = [], name = new Map(), paths = new Map(K.everyPiece(K.roots()).map(([p, at]) => [p, at.join(".")])), idOf = (x) => (x instanceof K.Cell ? "#" + r.cells.get(x) : name.get(x) ?? "part:" + r.ids.get(x));
    for (const p of r.ids.keys()) name.set(p, paths.get(K.inner(p)[0] ?? p) ?? "part:" + r.ids.get(p));
    K.glance(() => {
      for (const p of r.ids.keys()) {
        const id = name.get(p), c = K.sealed(p) ? p : K.core(p);
        if (nodes.some((n) => n.id === id)) continue;
        nodes.push({ id, kind: "piece", shape: p.kind === "group" ? "group" : c.born?.title ?? c.kind, recipe: p.unit?.id, revision: p.revision ?? 0, editable: K.controls(p) });
        if (p.parent && name.get(p.parent) !== id) edges.push({ from: name.get(p.parent), to: id, kind: "contains" });
        for (const q of K.followed(p)) edges.push({ from: idOf(q), to: id, kind: "places", how: p.placing?.method });
        for (const port of K.portsOf(p)) { nodes.push({ id: id + ":" + port.name, kind: "port", type: port.type }); edges.push({ from: id, to: id + ":" + port.name, kind: "offers" }); }
        for (const [kind, j] of Object.entries(p.game ?? {})) if (kind !== "collide") { nodes.push({ id: id + "/" + kind, kind: "joint", type: kind, range: j.range, value: j.value }); edges.push({ from: id + "/" + kind, to: id, kind: "moves" }); }
        for (const rule of p.mated?.rules ?? []) {
          const ends = rule.ends.map((x) => (x instanceof Piece ? x : x?.piece)).filter(Boolean).map((q) => name.get(q) ?? q.name), jid = id + "/" + (rule.name ?? K.toldRule(rule));
          nodes.push({ id: jid, kind: "joint", type: rule.kind, range: rule.range, value: p.mated.values[rule.name] });
          ends.forEach((e) => edges.push({ from: jid, to: e, kind: "joins" }));
        }
      }
      for (const c of r.cells.keys()) {
        nodes.push({ id: idOf(c), kind: roleOf(c.kind), type: c.law.as ?? c.kind, of: c.owner && name.get(c.owner), data: K.tellCell(c), editable: c.law.fields.length ? K.valuesOf(c.law.fields, c.data) : undefined });
        for (const n of K.nodesOf(c.refs)) edges.push({ from: idOf(n), to: idOf(c), kind: "drives" });
        if (c.piece) edges.push({ from: idOf(c), to: name.get(c.piece), kind: "shapes" });
      }
      for (const p of r.ids.keys()) { const at = K.memberOf(p); if (at) edges.push({ from: idOf(at.cell), to: name.get(p), kind: "member", index: at.index }); }
    });
    const shown = only ? nodes.filter((n) => only.includes(n.kind)) : nodes, ids = new Set(shown.map((n) => n.id));
    return { version: 2, nodes: shown, edges: edges.filter((e) => ids.has(e.from) && ids.has(e.to)) };
  };
  K.frameOf = ([m, t, s, flip]) => ({ ...Fr.ID, m: [m.slice(0, 3), m.slice(3, 6), m.slice(6, 9)], t: [...t], s, flip: !!flip });
})();

"use strict";
(() => {
  const { V, Fr, Spot, Point } = K;
  const SHAPES = ["ball", "box", "cylinder", "torus", "lathe", "extrude", "limb"];
  const builder = (data) => {
    const rows = new Map(data.parts.map((p) => [p.id, p])), cellRows = new Map(data.cells.map((c) => [c.id, c])), parts = new Map(), cells = new Map(), notes = [];
    const part = (id) => {
      const p = parts.get(id);
      if (!p) throw new Error("This design refers to a missing part " + id);
      return p;
    };
    const spot = (x) => {
      if ("$at" in x) return new K.Anchor(cell(x.$at), x.index, x.off);
      if ("$ground" in x) return API.ground;
      if ("$socket" in x) return part(x.$socket).socket(x.name);
      if ("$edge" in x) return Object.assign(part(x.$edge).edge(...x.sides), { off: x.off });
      if ("$axis" in x) return Object.assign(part(x.$axis).axis, { off: x.off });
      if ("$hole" in x) { const h = part(x.$hole).hole(x.name); return x.back ? h.far : h; }
      if ("$corner" in x) return part(x.$corner).corner(...x.sides);
      if ("$mid" in x) return part(x.$mid).mid0;
      if ("$between" in x) return new K.RowPoint(...x.$between.map(dec), x.t);
      if ("$place" in x) return new K.ContourPoint(...x.$place);
      if ("$inner" in x) return new K.Inner(part(x.$inner), x.at);
      if ("$point" in x) return x.part === undefined ? new Point(...x.$point) : K.spot({ point: x.$point[0], of: { piece: part(x.part), p: x.$point[0], n: x.$point[1] } });
      if ("$face" in x) return new Spot(part(x.$face), x.d, { off: x.off ?? {}, turns: x.turns ?? [], ...(x.end !== undefined && { end: x.end }), ...(x.sky && { sky: true }) });
    };
    const look = (x) => {
      if (x.$look) return K.surface(x.$look[0], x.$look[1] ?? undefined);
      if (x.$stock) { const [kind, spec, how, finish] = x.$stock; return Object.entries(finish).reduce((c, [k, v]) => c[k](v), API[kind](spec).cut(how)); }
      notes.push({ part: "", reason: "material " + x.$mat + " is a photographic asset and was left out" });
      return undefined;
    };
    const dec = (x) => {
      if (x === null || typeof x !== "object") return x;
      if (Array.isArray(x)) return x.map(dec);
      const tag = Object.keys(x)[0];
      if (tag?.[0] !== "$") return Object.fromEntries(Object.entries(x).map(([k, v]) => [k, dec(v)]));
      if (tag === "$part") return part(x.$part);
      if (tag === "$cell") return cell(x.$cell);
      if (tag === "$room") return K.room(cell(x.$room), { name: x.name, attach: x.attach });
      if (tag === "$path") return Object.freeze(K.bindCell(new K.Path(), cell(x.$path)));
      if (tag === "$contour") return K.contour(x.$contour);
      if (["$look", "$stock", "$mat"].includes(tag)) return look(x);
      return spot(x);
    };
    const cell = (id) => {
      if (cells.has(id)) return cells.get(id);
      const c = cellRows.get(id);
      if (!c) throw new Error("This design refers to a missing relation " + id);
      if (!K.lawOf(c.kind)) throw new Error("This build does not know the relation " + c.kind + ". Update Livwerk");
      const { ready, step, lay, made, style, tool } = c, made2 = new K.Cell(c.kind, dec(c.data), dec(c.refs), { ...(c.owner !== undefined && { owner: part(c.owner) }), ...(c.part !== undefined && { piece: part(c.part) }), ...(ready && { ready }), ...(step !== undefined && { step }), ...(lay && { lay: dec(lay) }), ...(made && { made }), ...(style && { style: dec(style) }), ...(tool && { tool: part(tool.$part) }), ...(c.lost && { lost: true }) });
      cells.set(id, made2);
      return made2;
    };
    const CORNERS = [0, 1, 2, 3, 4, 5, 6, 7].map((k) => [k & 1, k >> 1 & 1, k >> 2]), SIDES = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]].flatMap(([a, b, c, d]) => [a, b, c, a, c, d]);
    const redone = (row, body) => {
      const [make, how] = body.redo ?? [];
      if (body.mesh) {
        const got = K.tellOff("__feel", { op: "unpack", data: body.mesh }, "“" + row.name + "”");
        return { spec: { id: K.fresh("_back"), box: got.box }, redo: ["mesh.kept", { key: got.key, ...(how?.cut !== undefined && { cut: dec(how.cut) }) }, ...(body.redo?.[2] ? [true] : [])] };
      }
      if (body.box) {
        notes.push({ part: row.name, reason: "was saved as a box" });
        return { spec: { id: K.fresh("_back"), box: body.box }, redo: ["mesh.raw", { pos: CORNERS.map((c) => c.map((k, i) => body.box[k][i])), tris: SIDES }] };
      }
      if (make === "mesh.kept" && how.sheet) {
        const { sheet } = how, { thick } = body.opts, got = K.tellOff("__feel", { op: "sheet", sheet, thick, coarse: K.detail > 1 ? K.detail : undefined });
        return { spec: { id: K.fresh("_sheet"), box: got.box }, redo: [make, { ...how, key: got.key }, ...(body.redo[2] ? [true] : [])] };
      }
      return make && make !== "mesh.kept" ? { spec: { ...body.spec, id: K.fresh("_back") }, redo: body.redo } : null;
    };
    const shape = (row) => {
      const { body } = row, opts = dec(body.opts ?? {});
      if (body.kind === "group") return K.make(row.name, "group", {}, opts);
      if (body.kind === "csg") return K.make(row.name, "csg", { steps: [] }, opts);
      const again = body.kind === "mesh" ? redone(row, body) : null;
      if (body.kind === "mesh" && !again || !SHAPES.includes(body.kind) && body.kind !== "mesh") {
        notes.push({ part: row.name, reason: "could not be rebuilt and stands in as a box" });
        return K.make(row.name, "box", { size: (row.extent ?? [0.1, 0.1, 0.1]).map((x) => Math.max(x, 1e-4)) }, {});
      }
      const p = K.make(row.name, body.kind, again?.spec ?? body.spec, opts);
      for (const k of ["own", "asis", "drawn"]) if (body[k]) p[k] = true;
      if (again) Object.assign(p, { redo: again.redo, own: true });
      if (body.stretch) p.stretch = body.stretch;
      if (body.path) { const l = body.path; p.path = () => l; }
      return p;
    };
    const wire = (row) => {
      const p = part(row.id), { body } = row;
      if (body.raw) { const l = body.raw.map(dec); K.pathOf(p, l); }
      if (body.born) p.born = { ...body.born, args: dec(body.born.args) };
    };
    const open = (row) => {
      const p = part(row.id);
      for (const k of ["afloat", "through", "crew", "hidden", "husk", "slight", "hung", "tagged", "key", "soft"]) if (row[k] !== undefined) p[k] = row[k];
      if (row.size) p.size = row.size;
      if (row.flip) p.flip = true;
      if (row.coreMat) K.wear(p, look(row.coreMat));
      if (row.mat && !row.steps) K.wear(p, look(row.mat));
      if (row.game) p.game = row.game;
    };
    const carve = (row) => {
      const p = part(row.id), tools = (row.kids ?? []).map(part), steps = dec(row.steps);
      if (row.body.kind !== "csg") K.hold(p);
      for (const t of tools) { t.parent = p; p.kids.push(t); }
      p.spec = { ...p.spec, steps };
      if (row.mat) K.wear(p, look(row.mat));
      K.touch(p);
    };
    const fixed = (row) => {
      const p = part(row.id), f = K.frameOf(row.frame);
      Object.assign(p, { how: () => f, rest: f.s, nudges: [] });
      if ((row.rules ?? []).some((id) => ["span", "support"].includes(cellRows.get(id).kind) && cellRows.get(id).data.section)) K.longBoxes.add(p);
    };
    const place = (row) => {
      const p = part(row.id), f = K.frameOf(row.frame), still = () => { p.how = () => f; p.rest = f.s; p.nudges = []; };
      if (!row.placing || row.mated) return;
      const was = p.placement, { method, args } = row.placing;
      try {
        const to = args.map(dec);
        p.how = null;
        p.rest = undefined;
        p[method](...to);
        for (const m of dec(row.moves ?? [])) m.shift ? p.shift(m.shift) : p.nudges.push((g) => ({ ...g, m: g.m.map((v) => V.turn(v, K.Y, m.spin)) }));
        return () => {
          const g = K.glance(() => { const now = p.local(), v = p.game?.rail?.value ?? p.game?.hinge?.value; return v ? K.jointFrame(p, now, -v) : now; });
          if (V.len(V.sub(g.t, f.t)) > 1e-5 || g.m.some((c, i) => V.len(V.sub(c, f.m[i])) > 1e-6)) { still(); notes.push({ part: p.name, reason: "its ." + method + " position could not be repeated exactly and is fixed in place" }); }
        };
      } catch (e) {
        still();
        p.placement = was;
        notes.push({ part: p.name, reason: "its position is fixed: " + e.message });
      }
    };
    const relate = (row) => {
      const p = part(row.id), ops = (row.rules ?? []).map(cell).filter((op) => op.kind !== "port");
      K.adoptRules(p, ops);
      for (const op of ops) {
        if (op.kind === "span" || op.kind === "support") if (op.data.section) K.longBoxes.add(p).add(K.core(p));
        if (op.law.pose && !(op.kind === "frame" && op.data.size) && !(op.kind === "reflection" && !op.refs.of)) p.how = Object.assign((me, rough) => op.law.pose(me, rough, op), { op });
        if (["frame", "layout", "shell"].includes(op.kind)) K.openSpaces(p, op);
        if (op.tool) { const { tool } = op; tool.how = (me) => Fr.then(p.seen(me.parent ?? null), op.lay); }
      }
      if (ops.some((op) => op.kind === "frame")) Object.defineProperty(p, "walls", { value: Object.freeze(Object.fromEntries(p.kids.flatMap((k) => { const w = K.relations(k).find((op) => op.kind === "wall") ?? (rows.get(idOf(k))?.rules ?? []).map(cell).find((op) => op.kind === "wall"); return w ? [[w.data.side, k]] : []; }))) });
    };
    const idOf = (p) => [...parts].find(([, q]) => q === p)?.[0];
    const finish = (row) => {
      const p = part(row.id);
      for (const [name, s] of Object.entries(row.spots ?? {})) {
        if (s.$how) { const { at, way, ...more } = dec(s.$how); p.socket(name, { ...more, at, ...(way && { facing: way }) }); } else if (s.$inner !== undefined) K.hooks(p, { [name]: s.at });
        else K.hooks(p, { [name]: dec(s) });
      }
      for (const { name, ...x } of row.ports ?? []) p.port(name, dec(x));
      for (const [name, id] of row.openings ?? []) K.keepOpening(p, name, K.room(cell(id), { name }));
      if (row.member) K.joinPattern(p, { cell: cell(row.member.cell), index: row.member.index, count: row.member.count });
    };
    return { notes, parts, run() {
      const order = [...data.parts].sort((a, b) => a.id - b.id), from = K.all.length;
      for (const row of order) parts.set(row.id, shape(row));
      for (const row of order) if (row.body.kind === "group") {
        const p = part(row.id), slots = row.slots && Object.fromEntries(Object.entries(row.slots).map(([k, id]) => [k, part(id)]));
        p.adopt((row.coreKids ?? row.kids ?? []).map(part), "restore");
        if (slots) K.slotGroup(p, slots);
      }
      order.forEach(wire);
      order.forEach(open);
      order.forEach(fixed);
      const checks = order.map(place);
      order.forEach(finish);
      for (const row of order) if (row.steps) carve(row);
      order.forEach(relate);
      for (const row of order) if (row.mated) K.assembleOn(part(row.id), row.mated.map(dec));
      K.tick++;
      K.epoch++;
      checks.forEach((check) => check?.());
      K.all.slice(from).forEach((p) => { p.fixed = null; });
      return data.roots.map(part);
    } };
  };
  const valid = (data) => {
    if (data?.format !== "livwerk.design" || data.version !== 1 || !Array.isArray(data.parts) || !Array.isArray(data.cells) || !Array.isArray(data.roots)) throw new Error("Expected a design saved by scene.snapshot()");
    return data;
  };
  K.restore = (saved) => {
    const from = K.all.length, links = K.links.length, job = builder(valid(saved));
    try {
      const roots = job.run();
      return { roots, parts: Object.fromEntries(K.everyPiece(roots).map(([p, at]) => [at.join("."), p])), notes: [...saved.notes, ...job.notes] };
    } catch (e) {
      K.all.length = from;
      K.links.length = links;
      throw e;
    }
  };
  const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
  K.syncDesign = (saved) => {
    valid(saved);
    const now = K.snapshot(false), pathsOf = (d) => { const rows = new Map(d.parts.map((p) => [p.id, p])), at = new Map(); const walk = (list, head) => { const count = new Map(); list.forEach((id) => { const { name } = rows.get(id); count.set(name, (count.get(name) ?? 0) + 1); }); const nth = new Map(); for (const id of list) { const row = rows.get(id), k = (nth.get(row.name) ?? 0) + 1; nth.set(row.name, k); const path = head + row.name + (row.key !== undefined ? "#" + row.key : count.get(row.name) > 1 ? "#" + k : ""); at.set(path, row); if (row.kids) walk(row.kids, path + "."); } }; walk(d.roots, ""); return at; };
    const [old, mine] = [saved, now].map(pathsOf), cellOf = (d) => new Map(d.cells.map((c) => [c.id, c])), [oldCells, newCells] = [saved, now].map(cellOf), live = new Map(K.everyPiece(K.roots()).map(([p, at]) => [at.join("."), p])), edits = [], missing = [];
    for (const [path, row] of old) {
      const here = mine.get(path), p = live.get(path);
      if (!here || !p) { missing.push(path); continue; }
      (row.rules ?? []).forEach((id, i) => {
        const a = oldCells.get(id), b = newCells.get(here.rules?.[i]), op = K.relations(p)[i];
        if (!a || !b || a.kind !== b.kind || !op) return missing.push(path + " " + (a?.kind ?? "relation"));
        const change = Object.fromEntries(op.law.fields.filter((k) => !same(a.data[k], b.data[k]) && a.data[k] !== undefined).map((k) => [k, a.data[k]]));
        if (Object.keys(change).length) edits.push({ cell: op, change });
      });
    }
    if (!edits.length) return { updated: [], missing };
    const { updated } = K.transact(edits.map((e) => e.cell), () => edits.forEach((e) => K.amend(e.cell, e.change))), names = new Set(updated);
    return { updated: [...live].filter(([, p]) => names.has(p)).map(([path]) => path), missing };
  };
})();

"use strict";
(() => {
  const { Piece } = K;
  K.adaptAll();
  for (const install of K.constructors) install();
  const SAME = { sphere: "ball", cylinder: "cyl", extrude: "plate", revolve: "lathe", pipe: "tube", mesh: "solid", text: null };
  for (const [name, own] of Object.entries(SAME)) if (own && API[name] === undefined) {
    const make = API[own];
    Object.defineProperty(API, name, { value: (...a) => make(...a), enumerable: false, writable: true, configurable: true });
  }
  API.boolean = Object.freeze({ union: API.union, subtract: API.subtract, intersect: API.intersect });
  const names = Object.getOwnPropertyNames(API);
  API.f = Object.freeze(Object.fromEntries(names.map((n) => [n, API[n]])));

  const flat = (x, out = []) => {
    if (x instanceof Piece) out.push(x);
    else if (Array.isArray(x)) x.forEach((y) => flat(y, out));
    else if (x?.each && x.left) flat([x.left, x.right], out);
    else if (K.crowds?.has(x)) out.push(x);
    else return null;
    return out;
  };
  K.entry = (x) => {
    if (typeof x === "function") {
      if (K.factoryModel(x)) x = K.solo(x);
      else if (!K.roots().length) x = x({});
      else return;
    }
    if (x === undefined || x === null) return;
    const list = flat(x);
    if (!list?.length) throw new Error("export default must return a scene: a part, an array of parts or group(…). Got " + (typeof x === "object" ? "another object" : typeof x));
    if (K.manual) return;
    K.manual = true;
    for (let p of list) {
      while (p.parent) p = p.parent;
      p.added = true;
      p.hidden = false;
    }
    K.epoch++;
  };
})();


  }
}
;})();
