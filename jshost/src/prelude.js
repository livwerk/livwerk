"use strict";
(() => {
  const native = globalThis.__native;
  delete globalThis.__native;

  const { EngineError, toArgs, makeScripts } = globalThis.__scripts;
  delete globalThis.__scripts;
  const scripts = makeScripts(native);
  globalThis.__stepProfile = scripts.profile;
  globalThis.__pickFast = scripts.pickFast;

  const text = (x) => {
    if (typeof x === "string") return x;
    if (x instanceof Error) return x.stack || String(x);
    try {
      return JSON.stringify(x) ?? String(x);
    } catch {
      return String(x);
    }
  };
  const say = (prefix) => (...args) => native.log(prefix + args.map(text).join(" "));
  globalThis.console = { log: say(""), info: say(""), debug: say(""), warn: say("[警告] "), error: say("[错误] ") };
  globalThis.performance = { now: () => native.now(), heap: () => JSON.parse(native?.heap?.() ?? "null") };
  globalThis.queueMicrotask = (fn) => void Promise.resolve().then(fn);

  let generation = 0;
  let current = null;

  const timers = new Map();
  let nextTimer = 1;
  const timer = (every) => (fn, ms = 0, ...args) => {
    const id = nextTimer++;
    timers.set(id, { at: native.now() + ms, fn, args, every: every ? Math.max(1, ms) : 0, gen: generation });
    return id;
  };
  globalThis.setTimeout = timer(false);
  globalThis.setInterval = timer(true);
  globalThis.clearTimeout = globalThis.clearInterval = (id) => void timers.delete(id);

  const handlers = new Map();
  const frameFns = new Set();
  const frame = { dt: 0, frameMs: 0, engineMs: 0 };
  const safely = (what, fn) => {
    try {
      fn();
    } catch (e) {
      native.log(`[engine] ${what} 出错:${text(e)}`);
    }
  };

  const base = {
    frame,
    canvas: undefined,
    info: () => (scripts.guard("engine.info"), native.info()),
    call(name, args) {
      scripts.guard("engine.call");
      const res = JSON.parse(native.call(name, toArgs(args)));
      if (res.err) throw new EngineError(res.err.code, res.err.msg, name, res.err);
      return res.ok;
    },
    callRaw: (name, argsJson) => (scripts.guard("engine.call"), native.call(name, argsJson)),
    putBlob: (id, bytes) => (scripts.guard("engine.putBlob"), native.blobPut(id, bytes)),
    takeBlob: (id) => (scripts.guard("engine.takeBlob"), native.blobTake(id)),
    async loadBlob(id, url) {
      scripts.guard("engine.loadBlob");
      const bytes = native.readFile(String(url));
      native.blobPut(id, bytes);
      return bytes.byteLength;
    },
    on(type, fn) {
      if (!handlers.has(type)) handlers.set(type, new Set());
      handlers.get(type).add(fn);
      return () => void handlers.get(type)?.delete(fn);
    },
    onFrame(fn) {
      frameFns.add(fn);
      return () => void frameFns.delete(fn);
    },
  };
  Object.assign(base, { system: scripts.system, state: scripts.state, command: scripts.command, view: scripts.view, scriptsClear: () => scripts.clear() });
  globalThis.__system = scripts.runSystem;
  globalThis.__command = scripts.runCommand;

  const makeScope = () => {
    const undo = [];
    return {
      ...base,
      scope: makeScope,
      on: (type, fn) => (undo.push(base.on(type, fn)), undo[undo.length - 1]),
      onFrame: (fn) => (undo.push(base.onFrame(fn)), undo[undo.length - 1]),
      listen(target, type, fn, options) {
        target?.addEventListener?.(type, fn, options);
        undo.push(() => target?.removeEventListener?.(type, fn, options));
      },
      onDispose: (fn) => void undo.push(fn),
      dispose() {
        for (const f of undo.splice(0).reverse()) safely("作用域清理", f);
      },
    };
  };
  globalThis.engine = { ...base, scope: makeScope };
  globalThis.EngineError = EngineError;

  globalThis.__frame = (dt, frameMs, engineMs) => {
    frame.dt = dt;
    frame.frameMs = frameMs;
    frame.engineMs = engineMs;
    const now = native.now();
    for (const [id, t] of [...timers]) {
      if (t.at > now) continue;
      if (t.every) t.at = now + t.every;
      else timers.delete(id);
      safely("定时器", () => t.fn(...t.args));
    }
    for (const fn of frameFns) safely("帧回调", () => fn(frame));
  };
  globalThis.__events = (json) => {
    for (const e of JSON.parse(json)) {
      for (const fn of handlers.get(e.type) ?? []) safely(`事件 ${e.type} 的回调`, () => fn(e));
    }
  };
  globalThis.__start = (mod) => {
    if (typeof mod.init !== "function") throw new Error("入口模块没有导出 init(engine, saved)");
    generation = 1;
    current = { mod, scope: makeScope() };
    return mod.init(current.scope, undefined);
  };
  globalThis.__reload = (mod) => {
    if (typeof mod.init !== "function") throw new Error("新的入口模块没有导出 init(engine, saved),接着用旧的");
    let saved;
    if (current) {
      safely("旧业务层的 dispose", () => void (saved = current.mod.dispose?.()));
      current.scope.dispose();
    }
    for (const [id, t] of [...timers]) if (t.gen <= generation) timers.delete(id);
    scripts.clear();
    generation++;
    current = { mod, scope: makeScope() };
    native.log(`[热更新] 第 ${generation} 代业务层`);
    return mod.init(current.scope, saved);
  };
})();
