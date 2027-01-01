"use strict";
(() => {
  const { V, Fr, Piece, Spot } = K;
  const rules = new WeakMap(), pivots = new WeakMap();
  (K.keyed ??= []).push(pivots, Object.assign(rules, { carry: (p, fresh = [], home) => rules.set(p, [...fresh, ...(rules.get(p) ?? []).slice(home.rules)]) }));
  K.ruleCount = (p) => rules.get(p)?.length ?? 0;
  K.constructors = [];
  K.designRule = (p, kind, data, refs = [], measure) => {
    if (K.watching.length) for (const rec of K.watching) rec.dynamic = true;
    const targets = [...new Set(refs.map((x) => x instanceof Piece ? x : x?.piece).filter((x) => x instanceof Piece && x !== p))];
    const list = rules.get(p) ?? [];
    list.push({ kind, data, targets, measure });
    rules.set(p, list);
    return p;
  };
  const json = (data) => JSON.parse(JSON.stringify(data, (_, v) => v instanceof Piece ? v.name : v instanceof Spot ? v.piece?.name : v));
  const explain = K.explain = (p, name) => {
    const resolve = (q) => name(K.inner(q)[0] ?? q) ?? q.name;
    const out = (rules.get(p) ?? []).map(({ kind, data, targets }) => ({ kind, ...json(data), sources: targets.map(resolve) }));
    if (K.sealed(p)) return out;
    if (p.placement && !p.base) out.push({ kind: p.placement, ...p.placementData, sources: [] });
    if (p.base) out.push({ kind: p.wiring ? "connect" : p.placement ?? "place", socket: p.wiring?.name, ...p.placementData, sources: [resolve(p.base)] });
    if (p.raw?.some((x) => x instanceof Spot)) {
      const pts = p.raw.filter((x) => x instanceof Spot);
      out.push({ kind: "path", along: pts.map((x) => x.end ?? null), sources: pts.map((x) => x.piece && resolve(x.piece)).filter(Boolean) });
    }
    for (const kind of ["rail", "hinge"]) {
      const j = p.game?.[kind];
      if (j) out.push({ kind, side: j.side, range: [...j.range], value: j.value, sources: [] });
    }
    for (const r of p.mated?.rules ?? []) {
      const sources = r.ends.flatMap((x) => {
        const piece = x instanceof Piece ? x : x?.piece;
        return typeof x === "string" ? [x] : piece ? [resolve(piece)] : [];
      });
      out.push({ kind: r.kind, name: r.name, range: r.range?.slice(), value: p.mated.values[r.name], sources });
    }
    if (p.parent?.shell) out.push(...explain(p.parent, name));
    return out;
  };
  const visit = (roots, fn) => K.glance(() => {
    const paths = new Map(K.everyPiece(K.roots()).map(([p, path]) => [p, path.join(".")]));
    const seen = new Set(), name = (x) => paths.get(x) ?? x?.name;
    const walk = (p) => {
      if (!(p instanceof Piece)) throw new Error("design expects parts or part names");
      if (seen.has(p) || p.hidden) return;
      seen.add(p);
      if (!p.shell && !(p.kind === "group" && p.name === "pair")) fn(p, name);
      if (p.kind === "group") p.kids.forEach(walk);
    };
    roots.forEach(walk);
  });
  K.design = (roots) => {
    const parts = [];
    visit(roots, (p, name) => {
      const s = p.spec;
      const size = p.kind === "box" ? [...s.size] : undefined;
      let parent = p.parent;
      while (parent?.shell || parent?.kind === "group" && parent.name === "pair") parent = parent.parent;
      parts.push({ path: name(p), parent: name(parent), kind: p.kind, size, relations: explain(p, name) });
    });
    return { parts };
  };
  K.dependents = (roots, options = {}) => {
    K.options(options, ["deep"], "dependents");
    const { parts } = K.design(K.roots()), edges = new Map();
    for (const { path, relations } of parts) {
      for (const { sources } of relations) for (const source of sources) {
        if (!edges.has(source)) edges.set(source, new Set());
        edges.get(source).add(path);
      }
    }
    const input = new Set(K.design(roots).parts.map((p) => p.path));
    const reached = new Set(input), pending = [...input];
    for (const name of pending) for (const item of edges.get(name) ?? []) if (!reached.has(item)) {
      reached.add(item);
      if (options.deep !== false) pending.push(item);
    }
    return [...reached].filter((name) => !input.has(name));
  };
  K.checkDesign = (roots) => {
    const issues = [];
    let checked = 0;
    visit(roots, (p, name) => {
      for (const { kind, measure } of rules.get(p) ?? []) if (measure) {
        checked++;
        const error = measure(p);
        if (!Number.isFinite(error) || error > 1e-6) issues.push({ path: name(p), kind, error });
      }
    });
    return { ok: !issues.length, checked, issues };
  };
  K.roomError = (p, f, size, exact) => {
    const value = p.game?.rail?.value ?? p.game?.hinge?.value;
    const rest = value ? Fr.then(p.parent?.world() ?? Fr.ID, K.jointFrame(p, p.local(), -value)) : p.world();
    const local = Fr.then(Fr.inv(f), rest);
    return Math.max(0, ...Fr.ID.m.flatMap((axis, i) => [axis, V.mul(axis, -1)].map((d) => {
      const delta = V.dot(local.t, d) + local.s * p.sup(Fr.dirBack(local, d)) - size[i] / 2;
      return exact ? Math.abs(delta) : delta;
    })));
  };
  const length = (factor) => (x) => {
    const convert = (v) => {
      if (!Number.isFinite(v)) throw new Error("Length requires a finite number");
      return v / factor;
    };
    return Array.isArray(x) ? x.map(convert) : convert(x);
  };
  API.mm = length(1000);
  API.cm = length(100);
  K.dim = (v, name, zero = false) => {
    if (!Number.isFinite(v) || (zero ? v < 0 : v <= 0)) throw new Error(name + " must be " + (zero ? "nonnegative" : "positive") + " meters");
    return v;
  };
  K.dims = (size, n, name) => {
    if (!Array.isArray(size) || size.length !== n) throw new Error(name + " requires " + n + " dimensions");
    return Array.from(size, (x) => K.dim(x, name));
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
  K.define = (make, defaults) => {
    const base = { ...defaults };
    const fn = (...args) => {
      const head = typeof args[0] === "string" ? [args.shift()] : [];
      return make(...head, { ...base, ...args[0] });
    };
    return Object.assign(fn, { derive: (o) => K.define(make, { ...base, ...o }) });
  };
  API.recipe = (make, defaults = {}) => {
    if (typeof make !== "function") throw new Error("recipe requires a factory");
    return K.define(make, defaults);
  };
  Piece.prototype.port = function (name, target) {
    if (typeof name !== "string" || !name.trim()) throw new Error("A port requires a name");
    const table = pivots.get(this) ?? new Map();
    if (target === undefined) {
      if (!table.has(name)) throw new Error(K.say(this) + " has no port named " + name);
      return table.get(name);
    }
    if (table.has(name)) throw new Error("Duplicate port: " + name);
    const { axis, seat } = target;
    if (!(axis instanceof K.Line) || !(seat instanceof Spot)) throw new Error("A pivot port needs an axis and a seat");
    for (const ref of [axis, seat]) {
      let q = ref.piece;
      while (q && q !== this) q = q.parent;
      if (!q) throw new Error("Port endpoints must belong to " + K.say(this));
    }
    table.set(name, Object.freeze({ name, axis, seat }));
    pivots.set(this, table);
    return K.designRule(this, "port", { name }, [axis, seat]);
  };
  API.hinge = (name, still, moving, { seat, ...o } = {}) => {
    const asPair = (x) => {
      if (!(x instanceof Piece)) return x;
      let core = x;
      while (core.shell) core = core.kids[0];
      return { axis: x.axis, face: core.kind === "cylinder" || core.path };
    };
    const a = asPair(still), b = asPair(moving);
    const fixedFace = a.face ? still.tip : a.seat, movingFace = b.face ? moving.root : b.seat;
    const faces = seat ?? (fixedFace && movingFace ? [fixedFace, movingFace] : undefined);
    return { ...o, name, hinge: [b.axis ?? b, a.axis ?? a], ...(faces && { seat: [faces[1], faces[0]] }) };
  };
})();
