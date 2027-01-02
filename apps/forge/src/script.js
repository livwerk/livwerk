"use strict";
(() => {
  const host = (name, args) => engine.call("__" + name, args);
  const fm = {};
  Error.stackTraceLimit = 24;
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
