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
