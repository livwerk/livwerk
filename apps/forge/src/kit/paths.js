"use strict";
(() => {
  const { V, Fr, X, Y, Z, Piece, Spot, dim, relate } = K;
  const long = (l, closed) => { const at = [0]; for (let i = 1; i < l.length + (closed ? 1 : 0); i++) at.push(at[i - 1] + V.len(V.sub(l[i % l.length], l[i - 1]))); return at; };
  const walk = (l, closed, t) => {
    const at = long(l, closed), s = t * at.at(-1);
    let i = 1;
    while (i < at.length - 1 && at[i] < s) i++;
    return V.mix(l[i - 1], l[i % l.length], API.clamp((s - at[i - 1]) / Math.max(1e-15, at[i] - at[i - 1]), 0, 1));
  };
  const fraction = (t) => {
    if (!Number.isFinite(t) || t < 0 || t > 1) throw new Error("Path fraction must be between 0 and 1");
    return t;
  };
  const even = (n) => Array.from({ length: n }, (_, i) => i / (n - 1));
  const curve = (p, q, lift, smooth = true) => {
    const at = (t) => V.add(V.mix(p, q, t), [0, lift(t), 0]);
    return { at, points: even(33).map(at), closed: false, smooth };
  };
  const span = (p, q) => dim(V.len(V.flat(V.sub(q, p), Y)), "horizontal span");
  const find = (x, space) => K.spot(x, "mid0").find(space).p;
  const shaped = { loose: true, path: true };
  K.law("parabola", { ...shaped, fields: ["sag", "rise"], solve({ sag, rise = 0 }, { a, b }, { space }) {
    const p = find(a, space), q = find(b, space), h = sag === undefined ? dim(rise, "rise", true) : -dim(sag, "sag", true);
    span(p, q);
    return curve(p, q, (t) => 4 * h * t * (1 - t));
  } });
  K.law("arc", { ...shaped, fields: ["rise"], solve({ rise }, { a, b }, { space }) {
    const p = find(a, space), q = find(b, space), h = dim(rise, "arc rise"), s = span(p, q);
    if (Math.abs(p[1] - q[1]) > 1e-8) throw new Error("arc requires level ends");
    if (h > s / 2) throw new Error("arc rise exceeds half the span");
    const r = h / 2 + s * s / (8 * h);
    return curve(p, q, (t) => { const x = s * (t - 0.5); return h - x * x / (r + Math.sqrt(Math.max(0, r * r - x * x))); });
  } });
  K.law("polyline", { ...shaped, solve: ({ closed = false, smooth = false }, { through }, { space }) => {
    const l = through.map((x) => find(x, space));
    return { points: smooth ? K.curve(l) : l, closed, smooth: false };
  } });
  K.law("centerline", { ...shaped, solve(_, { piece }) {
    let p = piece, g = Fr.ID;
    while (p.husk) { g = Fr.then(g, p.kids[0].local()); p = p.kids[0]; }
    p = K.core(p);
    const l = p.path ? p.path().map((q) => V.had(q, p.stretch)) : even(2).map((t) => K.walk(p, t).at);
    return { points: l.map((q) => Fr.point(g, q)), closed: false, smooth: false };
  } });
  K.law("border", { ...shaped, solve(_, { region, face }, { of }) {
    const turned = (l, n) => { const area = l.reduce((s, p, i) => V.add(s, V.cross(p, l[(i + 1) % l.length])), [0, 0, 0]); return V.dot(area, n) < 0 ? [...l].reverse() : l; };
    const done = (l, n, round) => {
      const flat = K.contour(turned(l, n)), ring = round ? flat.round(round) : flat;
      return { points: ring.points, normal: ring.normal, closed: true, smooth: false };
    };
    if (face) {
      const it = K.faceOf(face);
      return done(it.outline.map(([x, y]) => K.facePoint(it, x, y)), K.faceNormal(it));
    }
    const { f, size, axis = 2, normal = Fr.ID.m[axis], round, outline } = of(region), [u, v] = [[2, 1], [0, 2], [0, 1]][axis], at = V.mul(V.had(normal, size), 0.5);
    const flat = outline ?? [[1, 1], [-1, 1], [-1, -1], [1, -1]].map(([x, y]) => [x * size[u] / 2, y * size[v] / 2]);
    return done(flat.map(([x, y]) => { const p = [...at]; p[u] += x; p[v] += y; return Fr.point(f, p); }), Fr.dir(f, normal), outline ? 0 : (round ?? 0) * f.s);
  } });
  const ring = (v, fn) => { const l = fn(K.contour(v.points)); return { points: l.points, normal: l.normal, closed: true, smooth: false }; };
  const shift = (l, distance, lift, up) => {
    const n = l.length - 1, way = l.slice(1).map((p, i) => V.norm(V.sub(p, l[i]))), side = way.map((d) => V.norm(V.cross(d, up)));
    return l.map((p, i) => {
      const a = side[Math.max(0, i - 1)], b = side[Math.min(n - 1, i)], k = 1 + V.dot(a, b);
      if (k < 0.125) throw new Error("This path turns too sharply for the offset");
      return V.add(V.add(p, V.mul(V.add(a, b), distance / k)), V.mul(up, lift));
    });
  };
  const upOf = (v) => {
    if (v.normal) return v.normal;
    const way = V.sub(v.points.at(-1), v.points[0]);
    return V.len(V.flat(way, Y)) > 1e-6 * V.len(way) ? Y : Z;
  };
  K.law("offset", { ...shaped, fields: ["distance", "lift"], solve({ distance, lift }, { from }, { of }) {
    const v = of(from);
    return v.closed ? ring(v, (c) => c.offset(distance, lift)) : { points: shift(v.points, distance, lift, upOf(v)), closed: false, smooth: v.smooth };
  } });
  K.law("rounded", { ...shaped, fields: ["radius"], solve: ({ radius, segs }, { from }, { of }) => ring(of(from), (c) => c.round(radius, segs ? { segs } : {})) });
  K.law("stretch", { ...shaped, as: "segment", fields: ["from", "to"], solve({ from: a, to: b }, { from }, { of }) {
    const v = of(from), at = v.at ?? ((t) => walk(v.points, v.closed, t));
    if (v.closed) return { points: K.contour(v.points).segment(a, b), closed: false, smooth: v.smooth };
    const marks = long(v.points), all = marks.at(-1), inner = v.at ? even(33).map((t) => at(API.lerp(a, b, t))).slice(1, -1) : v.points.filter((_, i) => marks[i] / all > a && marks[i] / all < b);
    return { at: v.at && ((t) => v.at(API.lerp(a, b, t))), points: [at(a), ...inner, at(b)], closed: false, smooth: v.smooth };
  } });
  K.law("reversed", { ...shaped, solve: (_, { from }, { of }) => { const v = of(from); return { ...v, at: v.at && ((t) => v.at(1 - t)), points: [...v.points].reverse(), normal: v.normal && V.mul(v.normal, -1) }; } });

  K.pathIn = (path, space) => {
    const cell = K.cellOf(path), { owner } = cell, v = cell.at(K.scaleOf(space ?? null), space ?? null);
    if (!owner) return v;
    const f = owner.seen(space ?? null);
    return { ...v, points: v.points.map((p) => Fr.point(f, p)), normal: v.normal && Fr.dir(f, v.normal), at: v.at && ((t) => Fr.point(f, v.at(t))) };
  };
  const world = (path) => K.glance(() => K.pathIn(path, null));
  class Path {
    get closed() { return world(this).closed; }
    get points() { return world(this).points; }
    get normal() { return upOf(world(this)); }
    get rim() { const { points, closed } = world(this); return closed ? [...points, points[0]] : points; }
    get length() { const { points, closed } = world(this); return long(points, closed).at(-1); }
    get span() { const { points } = world(this); return V.len(V.flat(V.sub(points.at(-1), points[0]), Y)); }
    at(t) { const v = world(this); return (v.at ?? ((k) => walk(v.points, v.closed, k)))(fraction(t)); }
    tangent(t) { return V.norm(V.sub(this.at(Math.min(1, t + 0.00001)), this.at(Math.max(0, t - 0.00001)))); }
    sample(o = {}) {
      const v = world(this);
      if (v.closed) return K.sampleContour(K.contour(v.points), o);
      K.options(o, ["count", "spacing"], "path sample");
      const n = K.patternCount(o.count ?? (o.spacing ? Math.round(this.length / dim(o.spacing, "spacing")) + 1 : 33));
      if (n < 2) throw new Error("Path sampling needs at least two points");
      return even(n).map((t) => this.at(t));
    }
    anchors(o = {}) { return K.stations(this, o); }
    offset(distance, lift = 0) { return next(this, "offset", { distance: K.signed(distance, "offset"), lift: K.signed(lift, "lift") }); }
    round(radius, o = {}) { return next(this, "rounded", { radius: dim(radius, "round radius"), segs: o.segs }); }
    segment(from, to) { return next(this, "stretch", { from: fraction(from), to: fraction(to) }); }
    reverse() { return next(this, "reversed", {}); }
    set(change) {
      K.reviseCell(K.cellOf(this), change);
      return this;
    }
  }
  const made = (kind, data, refs, owner) => {
    const cell = new K.Cell(kind, data, refs, { owner }), path = K.bindCell(new Path(), cell);
    K.glance(() => K.pathIn(path, null));
    return Object.freeze(path);
  };
  const next = (path, kind, data) => made(kind, data, { from: K.cellOf(path) }, K.cellOf(path).owner);
  K.Path = Path;
  const contour = K.isContour;
  K.isContour = (x) => contour(x) || x instanceof Path && x.closed;
  const path = API.path = (x, o = {}) => {
    K.options(o, ["closed", "smooth"], "path");
    if (x instanceof Path) return x;
    if (x instanceof K.Room) return K.roomBorder(x);
    if (x instanceof Piece) return made("centerline", {}, { piece: x }, x);
    if (contour(x)) return made("polyline", { closed: true }, { through: x.points });
    if (x instanceof K.Line && x.sides) return made("polyline", {}, { through: x.ends() }, undefined);
    if (x instanceof K.Edge) return x.face ? x.owner[K.sideWord(x.face)].border : made("polyline", {}, { through: x.points });
    if (x instanceof Spot) return x.border;
    if (!Array.isArray(x) || x.length < 2) throw new Error("path expects points, a long part, a face, a region, an edge or another path");
    return made("polyline", { closed: o.closed, smooth: o.smooth }, { through: [...x] });
  };
  const ends = (kind, keys) => (a, b, o = {}) => {
    K.options(o, keys, kind);
    return made(kind, { ...o }, { a, b });
  };
  const parabola = ends("parabola", ["sag", "rise"]);
  API.parabola = (a, b, o) => {
    if (o?.sag !== undefined && o.rise !== undefined) throw new Error("Choose sag or rise, not both");
    return parabola(a, b, o);
  };
  API.arc = ends("arc", ["rise"]);
  K.roomBorder = (r) => made("border", {}, { region: K.cellOf(r) }, K.cellOf(r).owner);
  Object.defineProperty(Spot.prototype, "border", { get() { return made("border", {}, { face: this }, K.faceOf(this).piece ?? undefined); } });

  K.law("stations", { loose: true, fields: ["start"], fixed: { count: "the number of positions" }, solve({ count, start = 0, ends: whole = true, normal = "up" }, { path: p }, { space }) {
    const v = K.pathIn(p, space), at = v.at ?? ((t) => walk(v.points, v.closed, t)), up = upOf(v);
    const ts = Array.from({ length: count }, (_, i) => (v.closed ? (start + i / count) % 1 : count === 1 ? 0.5 : whole ? i / (count - 1) : (i + 0.5) / count));
    return { items: ts.map((t) => {
      const way = V.norm(V.sub(at(v.closed ? (t + 1e-5) % 1 : Math.min(1, t + 1e-5)), at(v.closed ? (t + 1 - 1e-5) % 1 : Math.max(0, t - 1e-5)))), flat = V.flat(up, way), lift = V.len(flat) > 1e-3 ? V.norm(flat) : V.norm(V.flat(Math.abs(way[2]) < 0.9 ? Z : X, way)), out = V.cross(way, lift), n = normal === "up" ? lift : normal === "out" ? out : V.mul(out, -1);
      return { p: at(t), n, m: Fr.basis(n, way), radial: way, t };
    }) };
  } });
  K.stations = (p, o) => {
    K.options(o, ["count", "spacing", "start", "ends", "normal"], "anchors");
    const { spacing, count, ...more } = o;
    if ((count === undefined) === (spacing === undefined)) throw new Error("anchors needs either count or spacing");
    if (!["up", "out", "in", undefined].includes(more.normal)) throw new Error("anchors normal must be up, out or in");
    const { closed, length } = p, n = K.patternCount(count ?? Math.max(1, Math.round(length / dim(spacing, "spacing")) + (closed || more.ends === false ? 0 : 1)));
    return K.placedPattern("stations", { count: n, ...more }, { path: p }, K.cellOf(p).owner, { kind: "line", closed });
  };

  const beside = (cell) => [...cell.outputs].filter((c) => c.kind === "plank");
  K.law("plank", {
    fields: ["width", "thick", "gap", "follow"],
    tied: ["size"],
    solve({ index, count, width, thick, gap, follow }, { path: p }, { space }) {
      const v = K.pathIn(p, space), at = v.at ?? ((t) => walk(v.points, v.closed, t)), along = (t) => V.norm(V.sub(at(Math.min(1, t + 1e-5)), at(Math.max(0, t - 1e-5)))), t = (index + 0.5) / count, d = along(t);
      const level = V.flat(V.sub(at(1), at(0)), Y), pitch = (V.len(level) > 1e-6 ? V.len(level) : long(v.points).at(-1)) / count, length = dim(pitch - dim(K.amount(gap, pitch, "planks"), "plank gap", true), "plank length"), z = V.norm(V.cross(d, Y));
      const up = follow === "level" ? Y : V.norm(V.cross(z, d)), m = Fr.basis(up, z), flat = V.len(V.flat(m[0], Y));
      return { size: [length / (flat > 0.1 ? flat : 1), dim(thick, "thick"), dim(width, "width")], m, t: V.sub(at(t), V.mul(up, thick / 2)) };
    },
    apply: (p, op) => K.resizeBox(p, op.value.size),
    pose: (me, rough, { value: { m, t } }) => ({ ...rough, m, t }),
    spread: (op, change) => beside(K.cellOf(op.refs.path)).filter((x) => x !== op && x.data.set === op.data.set).map((x) => [x, change]),
    tell: ({ size }) => ({ size }),
    measure: (p, { value: { size, t, m } }) => K.roomChecks(p, { ...Fr.ID, t, m }, size, true),
  });
  let decks = 0;
  API.planks = (p, o) => {
    if (!(p instanceof Path) || p.closed) throw new Error("planks needs an open path such as arc, parabola or path([...])");
    const { count, width, gap = 0, follow = "tangent", thick = 0.04, name = "plank", ...style } = o, set = ++decks;
    if (!["tangent", "level"].includes(follow)) throw new Error("Expected tangent or level");
    return K.pattern(Array.from({ length: K.patternCount(count) }, (_, index) => {
      const q = API.box(name, { ...style, size: [1, 1, 1] });
      relate(q, "plank", { index, count, width, thick, gap, follow, set }, { path: p });
      return q;
    }), { kind: "line", closed: false });
  };

  const MATCHES = ["vertical", "across", "fraction", "nearest"];
  const spanned = (v) => v.at ?? ((t) => walk(v.points, v.closed, t));
  const locate = (at, d, s) => {
    const f = (t) => V.dot(at(t), d), rising = f(1) > f(0);
    let lo = 0, hi = 1;
    for (let i = 0; i < 52; i++) { const t = (lo + hi) / 2; if (f(t) < s === rising) lo = t; else hi = t; }
    return at((lo + hi) / 2);
  };
  const closest = (at, p) => {
    let best = 0, far = Infinity;
    for (let i = 0; i <= 200; i++) { const d = V.len(V.sub(at(i / 200), p)); if (d < far) [far, best] = [d, i / 200]; }
    for (let w = 1 / 200; w > 1e-10; w /= 2) for (const t of [best - w, best + w]) if (t >= 0 && t <= 1) { const d = V.len(V.sub(at(t), p)); if (d < far) [far, best] = [d, t]; }
    return at(best);
  };
  K.law("matched", { loose: true, fixed: { count: "the number of rungs" }, solve({ count, ends: whole, match }, { a, b }, { space }) {
    const [p, q] = [a, b].map((x) => spanned(K.pathIn(x, space))), flat = V.flat(V.sub(p(1), p(0)), Y), d = V.norm(V.len(flat) > 1e-9 ? flat : V.sub(p(1), p(0))), ends = (f) => [V.dot(f(0), d), V.dot(f(1), d)].sort((x, y) => x - y);
    const [lo, hi] = match === "vertical" || match === "across" ? [0, 1].map((k) => (k ? Math.min : Math.max)(ends(p)[k], ends(q)[k])) : [0, 1], rising = V.dot(p(1), d) >= V.dot(p(0), d);
    if (!(hi - lo > 1e-9)) throw new Error("These paths share no horizontal span to match");
    const pairs = Array.from({ length: count }, (_, i) => {
      const k = count === 1 ? 0.5 : whole ? i / (count - 1) : (i + 0.5) / count, s = rising ? lo + (hi - lo) * k : hi - (hi - lo) * k;
      if (match === "fraction") return [p(k), q(k)];
      if (match === "nearest") return [p(k), closest(q, p(k))];
      const pair = [locate(p, d, s), locate(q, d, s)];
      if (match === "vertical" && V.len(V.flat(V.sub(pair[0], pair[1]), Y)) > 1e-6) throw new Error("Vertical matching requires both paths in one vertical plane. Use match: \"across\" for paths side by side");
      return pair;
    });
    return { span: hi - lo, items: [...pairs.map(([p]) => p), ...pairs.map(([, q]) => q)].map((p) => ({ p, n: Y })) };
  } });
  K.law("rung", { as: "matched", tell: () => ({}), measure(p, { data: { match } }) {
    const c = K.core(p), f = p.local(), l = c.redo?.[1].path ?? c.path?.(), d = l && Fr.dir(f, V.sub(l.at(-1), l[0])), error = match === "vertical" && d ? V.len(V.flat(d, Y)) : 0;
    return [{ what: match === "vertical" ? "plumb offset" : "match", expected: 0, actual: error, error, unit: "m" }];
  } });
  const asPath = (x) => (x instanceof Path ? x : Array.isArray(x) && x.length === 2 ? path(x) : x instanceof Piece ? path(x) : null);
  const matched = (o, fn) => {
    K.options(o, ["between", "count", "spacing", "ends", "match"], "row");
    const [a, b] = (Array.isArray(o.between) ? o.between : []).map(asPath), { match, ends: whole = false } = o;
    if (!a || !b || !MATCHES.includes(match) || typeof fn !== "function") throw new Error("row match must be one of " + MATCHES.join(", ") + ", between two paths, long parts or endpoint pairs");
    if ((o.count === undefined) === (o.spacing === undefined)) throw new Error("Specify count or spacing");
    const first = (count) => new K.Cell("matched", { match, count, ends: whole }, { a, b }), room = o.count ? 0 : match === "vertical" || match === "across" ? first(1).value.span : a.length;
    const count = K.patternCount(o.count ?? Math.max(1, Math.round(room / dim(o.spacing, "spacing")) + (whole ? 1 : 0))), cell = first(count);
    cell.value;
    return K.pattern(Array.from({ length: count }, (_, index) => {
      const [p, q] = [new K.Anchor(cell, index), new K.Anchor(cell, count + index)], made = fn(p, index, q);
      if (made instanceof Piece) relate(made, "rung", { match, index, count }, { a: p, b: q });
      return made;
    }), { kind: "line", closed: false });
  };
  K.constructors.push(() => {
    const row = API.row;
    API.row = (o, ...args) => (o?.match !== undefined ? matched(o, ...args) : row(o, ...args));
  });
})();
