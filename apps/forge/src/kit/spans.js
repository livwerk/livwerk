"use strict";
(() => {
  const { V, Fr, Y, Z, Spot, Piece, dim, dims, designRule } = K;
  const unit = (d, label) => {
    if (!Array.isArray(d) || d.length !== 3 || !d.every(Number.isFinite) || V.len(d) < 1e-8) throw new Error(label + " requires a nonzero direction");
    return V.norm(d);
  };
  const at = (x, space) => {
    if (x === API.ground) throw new Error("ground is a plane; use support(at, { to: ground })");
    if (x == null) throw new Error("Missing span endpoint");
    return K.spot(x, "mid0").find(space).p;
  };
  const groundAt = (target, space) => {
    if (target === API.ground || typeof target === "number") return target === API.ground ? 0 : dimSigned(target, "support elevation");
    if (!(target instanceof Spot)) throw new Error("Support requires ground, an elevation or a horizontal face");
    const face = target.find(space);
    if (Math.abs(face.n[1]) < 0.999999) throw new Error("Support needs a horizontal plane");
    return face.p[1];
  };
  const dimSigned = (v, name) => {
    if (!Number.isFinite(v)) throw new Error(name + " must be finite");
    return v;
  };
  const endpoints = (a, b, o, space) => {
    const from = at(a, space), to = at(b, space);
    const y = unit(V.sub(to, from), "Span"), trim = o.trim ?? 0;
    if (Array.isArray(trim) && trim.length !== 2) throw new Error("trim expects a length or a pair");
    const [left, right] = Array.isArray(trim) ? trim : [trim, trim];
    const start = V.add(from, V.mul(y, dimSigned(left, "trim")));
    const end = V.sub(to, V.mul(y, dimSigned(right, "trim")));
    const length = dim(V.dot(y, V.sub(end, start)), "span after trim");
    let front = o.front ?? (Math.abs(y[1]) > 0.98 ? Z : Y);
    if (o.below) {
      if (!(o.below instanceof Piece) || Math.abs(y[1]) > 1e-6) throw new Error("below requires a horizontal beam and a top piece");
      const underside = o.below.bottom.find(space);
      if (Math.abs(underside.n[1]) < 0.999999) throw new Error("below requires a horizontal bottom");
      start[1] = end[1] = underside.p[1] - o.section[1] / 2 - dim(o.gap ?? 0, "beam gap", true);
      front = Y;
    }
    const roll = dimSigned(o.spin ?? 0, "spin");
    const z = V.flat(unit(front, "front"), y);
    if (V.len(z) < 1e-7) throw new Error("Span front must not be parallel to its axis");
    const m = Fr.basis(y, V.turn(z, y, roll));
    return { start, end, length, m };
  };
  const support = (anchor, o, space) => {
    const { splay = 0, sink = 0, to = API.ground } = o;
    if (!Number.isFinite(splay) || Math.abs(splay) >= 90) throw new Error("splay must be between -90 and 90 degrees");
    const end = V.add(at(anchor, space), [0, dim(sink, "sink", true), 0]);
    const floor = groundAt(to, space);
    const basis = anchor instanceof Spot ? anchor.find(space).m : Fr.ID.m;
    const outward = o.outward ?? (anchor.radial && Fr.app(basis, anchor.radial));
    if (splay && !outward) throw new Error("splay needs a ring/corner anchor or an explicit outward direction");
    const d = unit(V.flat(outward ?? Z, Y), "outward");
    const y = V.sub(V.mul(Y, API.cosd(splay)), V.mul(d, API.sind(splay)));
    const m = Fr.basis(y, Math.abs(basis[2][1]) < 0.99 ? basis[2] : Z);
    const sole = o.section ? (Math.abs(m[0][1]) * o.section[0] + Math.abs(m[2][1]) * o.section[1]) / 2 : o.radius * Math.abs(API.sind(splay));
    const length = dim((end[1] - floor - sole) / y[1], "support length");
    return { start: V.sub(end, V.mul(y, length)), end, length, m, floor };
  };
  const build = (name, shape, opts, limits, solve, refs, relation) => {
    const { section, ...style } = opts, round = shape === "rod";
    const geometry = solve(null), { start, end, length, m } = geometry;
    const p = round ? API.rod(name, { ...style, height: length }) : API.box(name, { ...style, size: [section[0], length, section[1]] });
    const t = round ? start : V.mix(start, end, 0.5);
    p.place((me, rough) => ({ ...rough, t, m }), "span");
    if (!round) K.longBoxes.add(p);
    const rule = { ...limits, length, section, radius: opts.radius, top: opts.top, derived: ["length", "orientation", "center"] };
    const check = (part) => {
      const goal = solve(part.parent), f = part.local(), h = part.extent[1];
      const a = Fr.point(f, [0, round ? 0 : -h / 2, 0]), b = Fr.point(f, [0, round ? h : h / 2, 0]);
      return Math.max(V.len(V.sub(a, goal.start)), V.len(V.sub(b, goal.end)), goal.floor == null ? 0 : Math.abs(f.t[1] - f.s * part.sup(Fr.dirBack(f, [0, -1, 0])) - goal.floor));
    };
    return designRule(p, relation, rule, refs, check);
  };
  (K.keyed ??= []).push(K.longBoxes = new WeakSet());
  const make = (name, shape, opts) => {
    if (shape !== "rod") opts = { ...opts, section: dims(opts?.section, 2, "section") };
    else dim(opts?.radius, "rod radius");
    const construct = (a, b, options = {}) => {
      K.options(options, ["below", "gap", "trim", "spin", "front", "align", "offset"], "between");
      const { below, trim, spin, gap, align, offset, front } = options;
      if (align || offset) {
        const r = K.between(a, b), { meta, size, f } = K.regionData(r), i = meta.axis;
        const c = offset ? K.offset(offset, () => 0, "span offset") : [0, 0, 0];
        if (align) {
          const j = K.axisOfFace(align);
          if (i === j) throw new Error("Span alignment must be across its length");
          const reach = opts.section ? opts.section[j === (i === 1 ? 2 : 1) ? 1 : 0] / 2 : Math.max(opts.radius, opts.top ?? 0);
          c[j] += K.WORDS[align][j] * (size[j] / 2 - reach - dim(gap ?? 0, "gap", true));
        }
        if (c[i]) throw new Error("Span offset cannot change the length");
        const face = (s) => new K.Anchor(f, a.d, c.map((x, j) => j === i ? s * size[i] * a.d[i] / 2 : x), a.piece);
        const ends = [face(-1), face(1)];
        return build(name, shape, opts, options, (space) => endpoints(...ends, { ...options, front: front ?? Fr.dir(f, i === 1 ? Z : Y), section: opts.section }, space), [a, b], "between");
      }
      if (gap && !below || below && !opts.section) throw new Error("Use gap with below or align on a beam");
      return build(name, shape, opts, { trim, spin, gap, front }, (space) => endpoints(a, b, { ...options, section: opts.section }, space), [a, b, below], "between");
    };
    const stand = (anchor, options = {}) => {
      if (anchor == null || anchor === API.ground) throw new Error("Specify a support mounting point");
      K.options(options, ["splay", "sink", "outward", "to"], "support");
      const { to = API.ground, ...limits } = options;
      const plane = to === API.ground ? "ground" : typeof to === "number" ? to : "face";
      return build(name, shape, opts, { ...limits, plane }, (space) => support(anchor, { ...options, section: opts.section, radius: opts.radius }, space), [anchor, to], "support");
    };
    return Object.freeze({ between: construct, support: stand, from: (a) => ({ to: (b, o) => a === API.ground ? stand(b, o) : construct(a, b, o) }) });
  };
  for (const shape of ["beam", "post"]) {
    const fn = API[shape] = (...args) => {
      const [name, opts] = K.specArgs(args, shape);
      return make(name, shape, opts);
    };
    fn.define = (o) => K.define(fn, o);
  }
  K.constructors.push(() => {
    const { box, rod } = API;
    API.box = (...args) => {
      const [name, opts] = K.specArgs([...args], "box");
      if (opts?.from === undefined && opts?.to === undefined) return box(...args);
      const { from, to, ...other } = opts;
      if (other.size !== undefined || !Array.isArray(from) || !Array.isArray(to)) throw new Error("box requires size or two opposite corners from and to");
      const a = K.vec(from, "from"), b = K.vec(to, "to");
      const size = dims(V.sub(a, b).map(Math.abs), 3, "box span");
      const p = box(name, { ...other, size }).center(V.mix(a, b, 0.5));
      return designRule(p, "corners", { from: a, to: b, derived: ["size", "center"] });
    };
    API.rod = (...args) => {
      const [name, o] = K.specArgs([...args], "rod");
      return o?.radius !== undefined && o.height === undefined ? make(name, "rod", o) : rod(...args);
    };
    API.rod.define = (o) => K.define(API.rod, o);
  });
})();
