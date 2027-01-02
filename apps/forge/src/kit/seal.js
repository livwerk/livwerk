"use strict";
(() => {
  const { V, Fr, Piece } = K;
  const HELD = ["kids", "stood", "spec", "opts", "spots", "path", "soft", "mated", "born", "redo", "raw", "pinned", "zones", "gauges"];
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
  K.dress = (from, to) => {
    const q = K.make(from.name, from.kind, {}, {});
    K.all.splice(K.all.indexOf(q), 1);
    Object.defineProperties(to, Object.getOwnPropertyDescriptors(q));
    shut(from.unit, from.seal, from.run, to);
    for (const [k, d] of Object.entries(Object.getOwnPropertyDescriptors(from))) if ("value" in d) to[k] = d.value;
    return to;
  };
  const shut = (unit, r, run, p = K.make(r.name, r.kind, {}, {})) => {
    HELD.forEach((k) => Object.defineProperty(p, k, { configurable: true, enumerable: true, get: () => { open(p, run); return p[k]; }, set: (v) => { open(p, run); p[k] = v; } }));
    return Object.assign(p, { unit, seal: r, run, key: r.identity, own: r.own, asis: r.asis, slight: r.slight, locked: r.locked, afloat: r.afloat, through: r.through, crew: r.crew, tagged: r.tagged, phys: r.phys });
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
    Object.assign(r, { name: p.name, identity: p.key, own: p.own, asis: p.asis, slight: p.slight, locked: p.locked, kind: p.kind, afloat: p.afloat, through: p.through, crew: p.crew, tagged: p.tagged, phys: p.phys, mats: [...rec.mats].map(([id, m]) => [m[0], m[1], id, m[2]]) });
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
    [p.seal, p.run, p.site] = [r, run, new Error()];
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
