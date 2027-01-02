"use strict";
(() => {
  const asked = engine.call("__asked", null).gather;
  if (!asked) return;
  const { Piece, Spot, Point } = K, found = [], lost = new Set(), adrift = new WeakSet(), SKIP = {}, until = performance.now() + 4000;
  const WORDING = /does not recognize|has no option/;
  const ghost = new Proxy(() => {}, {
    get: (_, k) => (k === Symbol.toPrimitive ? () => NaN : k === Symbol.iterator ? () => Array(8).fill(ghost)[Symbol.iterator]() : k === "then" ? undefined : ghost),
    apply: () => ghost, construct: () => ghost, set: () => true, getPrototypeOf: () => Piece.prototype,
  });
  const any = (x, test, deep = 0) => test(x) || deep < 4 && x !== ghost && (Array.isArray(x) || K.isPlain(x)) && Object.values(x).some((v) => any(v, test, deep + 1));
  const spoilt = (x) => x === ghost || found.length > 0 && Number.isNaN(x) || typeof x === "string" && lost.has(x);
  const loose = (x) => adrift.has(x instanceof Spot ? x.piece : x instanceof Piece ? x : SKIP);
  const stub = new WeakSet(), made = (x, like) => { adrift.add(x); if (like) stub.add(x); return x; };
  let inside = false;
  const guard = (fn, naming) => function (...args) {
    if (inside) return fn.apply(this, args);
    if (performance.now() > until) throw SKIP;
    const name = naming && typeof args[0] === "string" ? args[0] : null, back = (e) => {
      if (e && e !== SKIP && (WORDING.test(e.message) || ![this, ...args].some((x) => any(x, loose)))) found.push(e);
      if (this instanceof Piece) {
        if (e) this.how = undefined;
        return made(this);
      }
      if (!naming) return ghost;
      if (e && e !== SKIP && K.defs[naming]?.shape) return made(spare(name ?? naming), true);
      if (name) lost.add(name);
      return ghost;
    };
    if ((name ? args.slice(1) : args).some((x) => any(x, spoilt))) return back();
    const call = (f) => (...l) => {
      inside = false;
      try {
        const r = f(...l);
        if (any(r, spoilt)) throw SKIP;
        return r;
      } finally {
        inside = true;
      }
    };
    inside = true;
    try {
      const r = fn.apply(this, args.map((x) => (typeof x === "function" && !K.factoryModel(x) ? call(x) : x)));
      if (r === this && r.how) K.glance(() => r.world());
      if (r instanceof Piece) return r !== this && [this, ...args].some((x) => any(x, loose)) ? made(r, stub.has(this) || args.some((x) => any(x, (y) => stub.has(y)))) : r;
      return stub.has(this) && !(r instanceof Spot) ? ghost : r;
    } catch (e) {
      if (e instanceof Error && / is not (defined|a function)$/.test(e.message) && !e.stack.split("\n")[1].includes("engine:")) throw e;
      return back(e);
    } finally {
      inside = false;
    }
  };
  const wrap = (on, names, naming) => {
    for (const k of names) {
      const fn = Object.getOwnPropertyDescriptor(on, k)?.value;
      if (typeof fn !== "function" || /^(constructor|toString|toJSON)$/.test(k) || /^class\b/.test(Function.prototype.toString.call(fn))) continue;
      Object.defineProperty(on, k, { value: Object.assign(guard(fn, naming?.(k) && k), fn), writable: true, configurable: true, enumerable: true });
    }
    return on;
  };
  const box = API.box, spare = (name) => box(name, { size: 0.1, mat: { color: "#888888" }, float: true, through: true });
  for (const k of ["width", "height", "depth"]) {
    const was = Object.getOwnPropertyDescriptor(Piece.prototype, k)?.get;
    if (was) Object.defineProperty(Piece.prototype, k, { get() { return !inside && stub.has(this) ? ghost : was.call(this); }, configurable: true });
  }
  for (const k of ["scene", "mat"]) API[k] = wrap(Object.defineProperties({}, Object.getOwnPropertyDescriptors({ ...API[k] })), Object.keys(API[k]));
  wrap(API, Object.getOwnPropertyNames(API), (k) => K.defs[k]?.shape || ["group", "rope", "chain", "pour", "splash"].includes(k));
  for (const k of ["settle", "simulate"]) API[k] = () => ghost;
  for (const c of [Piece, Spot, Point]) wrap(c.prototype, Object.getOwnPropertyNames(c.prototype));
  for (const k of asked.names) {
    API[k] ??= ghost;
    globalThis[k] ??= API[k];
  }
  for (const k of asked.methods) Piece.prototype[k] ??= function () { return adrift.add(this), this; };
  K.end = () => {};
  K.gathered = () => found.map((e) => e.stack || String(e));
})();
