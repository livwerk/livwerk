"use strict";
(() => {
  const { Piece, Spot, Point } = K;
  const recipes = new WeakMap(), pivots = new WeakMap();
  (K.keyed ??= []).push(pivots);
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
