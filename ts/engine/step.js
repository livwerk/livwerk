export class EngineError extends Error {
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
export const toArgs = (args) => {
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

export function makeScripts(native) {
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
