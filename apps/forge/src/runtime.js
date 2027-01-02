(native, standardMath = Math) => {
  const Math = Object.create(Object.getPrototypeOf(standardMath), Object.getOwnPropertyDescriptors(standardMath));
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
      case "gathered": return JSON.stringify(K.gathered());
      case "lined": K.lined(); break;
      case "season": K.season(); break;
      case "extract": return JSON.stringify(K.extractCode(...args));
      case "preview": return JSON.stringify(K.preview(...args));
      case "lookUp": return JSON.stringify(K.lookUp(...args));
      case "world": return JSON.stringify(K.worldAsk(args));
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
    LIVWERK_KIT();
  }
}
