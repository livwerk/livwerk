"use strict";
(() => {
  const { V, Fr, X, Y, Z, Piece, dim, dims, signed, relate } = K;
  const unit = (d, label) => {
    if (!Array.isArray(d) || d.length !== 3 || !d.every(Number.isFinite) || V.len(d) < 1e-8) throw new Error(label + " requires a nonzero direction");
    return V.norm(d);
  };
  const at = (x, space) => {
    if (x === API.ground) throw new Error("ground is a plane; use support(at, { to: ground })");
    if (x == null) throw new Error("Missing span endpoint");
    return K.steady(K.spot(x, "mid0"), space).p;
  };
  const trimmed = (trim = 0) => {
    if (Array.isArray(trim) && trim.length !== 2) throw new Error("trim expects a length or a pair");
    return (Array.isArray(trim) ? trim : [trim, trim]).map((v) => signed(v, "trim"));
  };
  const faced = (o, room, space) => {
    const { f, size, axis: i, way } = K.roomIn(room, space), c = o.offset ? K.offset(o.offset, () => 0, "span offset") : [0, 0, 0];
    if (o.align) {
      const j = K.axisOfFace(o.align);
      if (i === j) throw new Error("Span alignment must be across its length");
      const reach = o.section ? o.section[j === (i === 1 ? 2 : 1) ? 1 : 0] / 2 : Math.max(o.radius, o.top ?? 0);
      c[j] += K.WORDS[o.align][j] * (size[j] / 2 - reach - dim(o.gap ?? 0, "gap", true));
    }
    if (c[i]) throw new Error("Span offset cannot change the length");
    const end = (s) => Fr.point(f, c.map((x, j) => (j === i ? s * size[i] * way / 2 : x)));
    return [end(-1), end(1), Fr.dir(f, i === 1 ? Z : Y)];
  };
  const endpoints = (o, { a, b, below, room }, space) => {
    const [from, to, up] = room ? faced(o, room, space) : [at(a, space), at(b, space)];
    const y = unit(V.sub(to, from), "Span"), [left, right] = trimmed(o.trim);
    const start = V.add(from, V.mul(y, left)), end = V.sub(to, V.mul(y, right)), length = dim(V.dot(y, V.sub(end, start)), "span after trim");
    let front = o.front ?? up ?? (Math.abs(y[1]) > 0.98 ? Z : Y);
    if (below) {
      if (!(below instanceof Piece) || Math.abs(y[1]) > 1e-6) throw new Error("below requires a horizontal beam and a top piece");
      const underside = below.bottom.find(space);
      if (Math.abs(underside.n[1]) < 0.999999) throw new Error("below requires a horizontal bottom");
      start[1] = end[1] = underside.p[1] - o.section[1] / 2 - dim(o.gap ?? 0, "beam gap", true);
      front = Y;
    }
    const z = V.flat(unit(front, "front"), y);
    if (V.len(z) < 1e-7) throw new Error("Span front must not be parallel to its axis");
    return { start, end, length, m: Fr.basis(y, V.turn(z, y, signed(o.spin ?? 0, "spin"))) };
  };
  const plane = (to, space) => {
    if (to === undefined || to === API.ground) return { p: [0, 0, 0], n: Y, level: true };
    if (typeof to === "number") return { p: [0, signed(to, "support elevation"), 0], n: Y, level: true };
    if (to instanceof K.Room) throw new Error("Choose a side of the region: support(at, { to: region.at(\"bottom\") })");
    const body = to instanceof Piece, face = body ? null : K.faceOf(to), piece = body ? to : face.piece, f = piece ? piece.seen(space) : Fr.ID;
    if (body || !face.flat) return { body: piece, f, n: body ? null : V.norm(Fr.dir(f, K.faceNormal(face))) };
    return { p: Fr.point(f, face.t), n: V.norm(Fr.dir(f, K.faceNormal(face))) };
  };
  const support = (o, { at: anchor, to }, space) => {
    const { splay = 0, sink = 0, along } = o;
    if (!Number.isFinite(splay) || Math.abs(splay) >= 90) throw new Error("splay must be between -90 and 90 degrees");
    const spot = K.spot(anchor, "mid0"), a = spot.find(space), goal = plane(o.to ?? to, space);
    const down = along === undefined ? (!goal.n || Math.abs(goal.n[1]) > 0.5 ? [0, -1, 0] : V.mul(goal.n, -1)) : along === "normal" ? V.norm(a.n) : unit(K.WORDS[along] ?? along, "support along"), up = V.mul(down, -1);
    const end = V.add(a.p, V.mul(up, dim(sink, "sink", true))), outward = o.outward ?? a.radial;
    if (splay && !outward) throw new Error("splay needs a ring/corner anchor or an explicit outward direction");
    const side = V.flat(outward ?? a.m[2], up), d = splay ? unit(side, "outward") : X;
    const y = V.sub(V.mul(up, API.cosd(splay)), V.mul(d, API.sind(splay))), front = a.m[2];
    const m = Fr.basis(y, Math.abs(V.dot(front, y)) < 0.99 ? front : Math.abs(y[2]) < 0.9 ? Z : X);
    let hit = goal;
    if (goal.body) {
      const from = Fr.pointBack(goal.f, end), ray = V.norm(Fr.dirBack(goal.f, V.mul(y, -1))), [h] = K.castOn(goal.body, [[...from, ...ray]]);
      if (!h) throw new Error("This support never reaches " + K.say(goal.body) + ". Move the anchor or set along");
      hit = { p: Fr.point(goal.f, h.p), n: V.norm(Fr.dir(goal.f, h.n)) };
    }
    const meet = V.dot(y, hit.n);
    if (Math.abs(meet) < 0.05) throw new Error("This support runs parallel to its target");
    const n = meet > 0 ? hit.n : V.mul(hit.n, -1), sole = o.section ? (Math.abs(V.dot(m[0], n)) * o.section[0] + Math.abs(V.dot(m[2], n)) * o.section[1]) / 2 : o.radius * Math.sqrt(Math.max(0, 1 - meet * meet));
    const length = dim((V.dot(V.sub(end, hit.p), n) - sole) / Math.abs(meet), "support length");
    return { start: V.sub(end, V.mul(y, length)), end, length, m, floor: { p: hit.p, n } };
  };
  (K.keyed ??= []).push(K.longBoxes = new WeakSet());
  K.resizeRod = (p, { radius, top, height }) => {
    const c = K.core(p), r = top === undefined ? radius : [radius, top], raw = [[0, 0, 0], [0, height, 0]];
    if (JSON.stringify([c.spec.r, c.raw]) === JSON.stringify([r, raw])) return;
    const was = c.spec;
    c.spec = { ...was, r };
    K.pathOf(c, raw);
    if (c.born) c.born = { ...c.born, args: [{ ...c.born.args[0], radius, top, height }] };
    for (let g = p.stood; g; g = g.stood) if (g.spec === was) Object.assign(g, { spec: c.spec, born: c.born });
    K.touch(p);
  };
  const apply = (p, { data, value: { length } }) => (data.section ? K.resizeBox(p, [data.section[0], length, data.section[1]]) : K.resizeRod(p, { ...data, height: length }));
  const pose = (me, rough, { data, value: { start, end, m } }) => ({ ...rough, t: data.section ? V.mix(start, end, 0.5) : start, m });
  const tell = ({ length }) => ({ length, derived: ["length", "orientation", "center"] });
  const measure = (p, { data, value: goal }) => {
    const f = p.local(), h = K.solidOf(p).extent[1], low = data.section ? -h / 2 : 0, a = Fr.point(f, [0, low, 0]), b = Fr.point(f, [0, low + h, 0]);
    const out = [["start", V.len(V.sub(a, goal.start))], ["end", V.len(V.sub(b, goal.end))]].map(([what, error]) => ({ what, expected: 0, actual: error, error, unit: "m" }));
    if (!goal.floor) return out;
    const { p: q, n } = goal.floor, gap = V.dot(V.sub(f.t, q), n) - f.s * p.sup(Fr.dirBack(f, V.mul(n, -1)));
    return [...out, { what: "contact", expected: 0, actual: gap, error: Math.abs(gap), unit: "m" }];
  };
  const shared = { apply, pose, tell, measure, sizes: ["radius", "top"], tied: ["size", "height"] };
  K.law("span", { ...shared, as: "between", fields: ["section", "radius", "top", "trim", "spin", "gap", "front", "align", "offset"], solve: (o, refs, { space }) => endpoints(o, refs, space) });
  K.law("support", { ...shared, fields: ["section", "radius", "top", "splay", "sink", "outward", "along", "to"], solve: (o, refs, { space }) => support(o, refs, space) });
  const clean = (o) => Object.fromEntries(Object.entries(o).filter(([, v]) => v !== undefined));
  const build = (name, shape, opts, kind, data, refs) => {
    const { section, radius, top, ...style } = opts, p = section ? API.box(name, { ...style, size: [section[0], 1, section[1]] }) : API.rod(name, { ...style, radius, top, height: 1 });
    if (section) K.longBoxes.add(p);
    relate(p, kind, clean({ shape, section, radius, top, ...data }), clean(refs));
    return p;
  };
  const make = (name, shape, opts) => {
    if (shape !== "rod") opts = { ...opts, section: dims(opts?.section, 2, "section") };
    else dim(opts?.radius, "rod radius");
    const construct = (a, b, options = {}) => {
      K.options(options, ["below", "gap", "trim", "spin", "front", "align", "offset"], "between");
      const { below, ...more } = options;
      if (a == null || b == null) throw new Error("Missing span endpoint");
      if (a === API.ground || b === API.ground) throw new Error("ground is a plane; use support(at, { to: ground })");
      if (more.align || more.offset) return build(name, shape, opts, "span", more, { a, b, room: K.between(a, b) });
      if (more.gap && !below || below && !opts.section) throw new Error("Use gap with below or align on a beam");
      return build(name, shape, opts, "span", more, { a, b, below });
    };
    const stand = (anchor, options = {}) => {
      if (anchor == null || anchor === API.ground) throw new Error("Specify a support mounting point");
      K.options(options, ["splay", "sink", "outward", "to", "along"], "support");
      const { to = API.ground, ...more } = options;
      return build(name, shape, opts, "support", { ...more, ...(typeof to === "number" ? { to } : { plane: to === API.ground ? "ground" : "face" }) }, { at: anchor, ...(typeof to !== "number" && { to }) });
    };
    const recipe = Object.freeze({
      between: construct,
      support: stand,
      from: (a) => ({ to: (b, o) => (a === API.ground ? stand(b, o) : construct(a, b, o)) }),
      along: (path, o) => K.runAlong(name, opts, path, o),
      derive: (more) => make(name, shape, { ...opts, ...more }),
    });
    return K.markRecipe(recipe, { make: API[shape], title: shape, defaults: opts });
  };
  for (const shape of ["beam", "post"]) {
    const fn = API[shape] = (...args) => {
      const [name, opts] = K.specArgs(args, shape);
      return make(name, shape, opts);
    };
    fn.define = (o) => K.define(fn, o, shape);
  }
  K.law("corners", {
    fields: ["from", "to"],
    tied: ["size"],
    solve: ({ from, to }) => ({ size: V.sub(from, to).map(Math.abs), center: V.mix(from, to, 0.5) }),
    apply: (p, op) => K.resizeBox(p, dims(op.value.size, 3, "box span")),
    pose: (me, rough, op) => ({ ...rough, t: op.value.center }),
    tell: () => ({ derived: ["size", "center"] }),
    measure: (p, { value }) => K.roomChecks(p, { ...Fr.ID, t: value.center }, value.size, true),
  });
  K.constructors.push(() => {
    const { box, rod } = API;
    API.box = (...args) => {
      const [name, opts] = K.specArgs([...args], "box");
      if (opts?.from === undefined && opts?.to === undefined) return box(...args);
      const { from, to, ...other } = opts;
      if (other.size !== undefined || !Array.isArray(from) || !Array.isArray(to)) throw new Error("box requires size or two opposite corners from and to");
      const p = box(name, { ...other, size: [1, 1, 1] });
      relate(p, "corners", { from: K.vec(from, "from"), to: K.vec(to, "to") });
      return p;
    };
    API.rod = (...args) => {
      const [name, o] = K.specArgs([...args], "rod");
      return o?.radius !== undefined && o.height === undefined ? make(name, "rod", o) : rod(...args);
    };
  });
})();
