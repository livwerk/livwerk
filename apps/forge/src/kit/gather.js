"use strict";
(() => {
  const asked = engine.call("__asked", null).gather;
  if (!asked) return;
  const { Piece, Spot, Point } = K, found = [], lost = new Set(), adrift = new WeakSet(), stub = new WeakSet(), SKIP = {}, until = performance.now() + 4000;
  const LONG = ["tube", "limb", "ribbon"], WORDING = /does not recognize|has no option/;
  let inside = false, reads = 0;
  const ghost = K.ghost = new Proxy(() => {}, {
    get(_, k) {
      if (++reads > 1e5 || performance.now() > until) throw SKIP;
      return k === Symbol.toPrimitive ? () => NaN : k === Symbol.iterator ? () => Array(8).fill(ghost)[Symbol.iterator]() : k === "then" ? undefined : ghost;
    },
    apply: (_, __, args) => (lure(args), ghost), construct: () => ghost, set: () => true, getPrototypeOf: () => Piece.prototype,
  });
  const any = (x, test, deep = 0) => test(x) || deep < 4 && x !== ghost && (Array.isArray(x) || K.isPlain(x)) && Object.values(x).some((v) => any(v, test, deep + 1));
  const spoilt = (x) => x === ghost || found.length > 0 && Number.isNaN(x) || typeof x === "string" && lost.has(x);
  const loose = (x) => adrift.has(x instanceof Spot ? x.piece : x instanceof Piece ? x : SKIP);
  const made = (x, like) => { adrift.add(x); if (like) stub.add(x); return x; };
  const unknown = (e) => e instanceof Error && / is not (defined|a function)$/.test(e.message) && !e.stack.split("\n")[1].includes("engine:");
  const outside = (f) => {
    const was = inside;
    inside = false;
    try { return f(); } finally { inside = was; }
  };
  const lure = (args) => {
    for (const f of args) if (typeof f === "function" && f !== ghost && !K.factoryModel(f)) {
      try { outside(() => f(ghost, ghost, ghost, ghost)); } catch (e) { if (unknown(e)) throw e; }
    }
  };
  const box = API.box, spare = (name) => made(box(name, { size: 0.1, mat: { color: "#888888" }, float: true, through: true }), true);
  const swap = (x) => (x === ghost ? spare("unknown") : Array.isArray(x) ? x.map(swap) : x);
  const words = (title, name, args) => {
    const main = K.first[title], o = args.find((x, i) => i > 0 && K.isPlain(x)) ?? {};
    try { K.vet(title, name, main && !(main in o) ? { [main]: ghost, ...o } : o); } catch (e) { found.push(e); }
  };
  const guard = (fn, naming) => function (...args) {
    if (inside) return fn.apply(this, args);
    if (performance.now() > until) throw SKIP;
    const shape = K.defs[naming]?.shape, name = naming && typeof args[0] === "string" ? args[0] : null, back = (e) => {
      const own = e instanceof TypeError && e.stack.split("\n")[1]?.includes("engine:");
      if (e && e !== SKIP && !(own && found.length) && (WORDING.test(e.message) || ![this, ...args].some((x) => any(x, loose)))) found.push(e);
      if (this instanceof Piece) {
        if (e) this.how = undefined;
        return made(this);
      }
      if (shape) {
        const path = args.flatMap((x) => [x, x?.path]).find((x) => x !== ghost && Array.isArray(x)) ?? [];
        try { K.points(path.filter((x) => !any(x, spoilt)), "“" + (name ?? naming) + "” path"); } catch (x) { if (LONG.includes(naming)) found.push(x); }
        return spare(name ?? naming);
      }
      if (name) lost.add(name);
      return ghost;
    };
    const bad = () => (name ? args.slice(1) : args).some((x) => any(x, spoilt));
    if (bad()) {
      lure(args);
      if (shape) return words(naming, name, args), back();
      args = args.map(swap);
      if (bad()) return back();
    }
    const call = (f) => (...l) => {
      const r = outside(() => f(...l));
      if (any(r, spoilt)) throw SKIP;
      return r;
    };
    inside = true;
    const had = K.all.length;
    try {
      const r = fn.apply(this, args.map((x) => (typeof x === "function" && !K.factoryModel(x) ? call(x) : x)));
      if (r === this && r?.how) K.glance(() => r.world());
      if (r instanceof Piece) return r !== this && [this, ...args].some((x) => any(x, loose)) ? made(r, stub.has(this) || args.some((x) => any(x, (y) => stub.has(y)))) : r;
      return stub.has(this) && !(r instanceof Spot) ? ghost : r;
    } catch (e) {
      if (unknown(e)) throw e;
      K.all.slice(had).forEach((p) => adrift.add(p));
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
  for (const k of ["width", "height", "depth"]) {
    const was = Object.getOwnPropertyDescriptor(Piece.prototype, k)?.get;
    if (was) Object.defineProperty(Piece.prototype, k, { get() { return !inside && stub.has(this) ? ghost : was.call(this); }, configurable: true });
  }
  for (const k of ["scene", "mat"]) API[k] = wrap(Object.defineProperties({}, Object.getOwnPropertyDescriptors({ ...API[k] })), Object.keys(API[k]));
  wrap(API, Object.getOwnPropertyNames(API), (k) => K.defs[k]?.shape || ["group", "rope", "chain", "pour", "splash"].includes(k));
  for (const k of ["settle", "simulate"]) API[k] = () => ghost;
  for (const c of [Piece, Spot, Point]) wrap(c.prototype, Object.getOwnPropertyNames(c.prototype));
  for (const [k, like] of Object.entries(asked.names)) {
    API[k] ??= like && API[like] || ghost;
    globalThis[k] ??= API[k];
  }
  for (const [k, like] of Object.entries(asked.methods)) Piece.prototype[k] ??= function (...args) { return like ? this[like](...args) : made(this); };
  K.end = () => {
    try { K.glance(() => K.outsized((p) => adrift.has(p))); } catch (e) { if (e.sited) found.push(e); }
  };
  K.gathered = () => found.map((e) => e.stack || String(e));
})();
