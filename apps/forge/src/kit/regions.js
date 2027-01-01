"use strict";
(() => {
  const { V, Fr, Y, Z, WORDS, Spot, dim, dims, room, designRule } = K;
  const faces = K.facesOfBox = ["left", "top", "front", "right", "bottom", "back"];
  const axisOf = K.axisOfFace = (side) => {
    if (!faces.includes(side)) throw new Error("Expected a box face, got " + side);
    return faces.indexOf(side) % 3;
  };
  const dir = (v, name) => {
    const a = K.vec(v, name);
    if (!(V.len(a) > 1e-9)) throw new Error(name + " must be nonzero");
    return V.norm(a);
  };
  API.region = (...args) => {
    const [name, o] = K.specArgs(args, "region");
    K.options(o, ["size", "center", "up", "front"], "region");
    const size = dims(o.size, 3, name), t = K.vec(o.center ?? [0, size[1] / 2, 0], "center");
    const y = dir(o.up ?? Y, "up"), z = dir(o.front ?? Z, "front");
    if (V.len(V.cross(y, z)) < 1e-6) throw new Error("region up and front must not be parallel");
    return room({ ...Fr.ID, t, m: Fr.basis(y, z) }, size, { name, steps: [{ name }] });
  };
  class Anchor extends Spot {
    constructor(f, n, p, owner, radial) {
      super(owner, n);
      this.pose = owner ? Fr.then(Fr.inv(owner.world()), f) : f;
      this.point = p;
      this.radial = radial;
    }
    find(space) {
      const f = this.piece ? Fr.then(this.piece.seen(space), this.pose) : this.pose;
      const n = Fr.dir(f, this.d), m = Fr.ID.m.map((v) => Fr.dir(f, v));
      return { p: Fr.point(f, this.point), n, m, t: K.tangent(n), who: this.piece };
    }
    slide(o) {
      const a = Object.assign(Object.create(Anchor.prototype), this);
      a.point = V.add(this.point, K.offset(o, () => 0, "anchor", this.d));
      return a;
    }
    turn() { throw new Error("Cannot turn a fixed anchor"); }
  }
  K.Anchor = Anchor;
  K.roomPoint = (r, side, offsets) => {
    const { f, size, meta } = K.regionData(r);
    if (side !== "center") axisOf(side);
    const n = side === "center" ? Y : WORDS[side];
    const p = side === "center" ? [0, 0, 0] : V.mul(V.had(n, size), 0.5);
    const off = K.offset(offsets, (d) => Math.abs(V.dot(size, d)) / 2, "room", n);
    return new Anchor(f, n, V.add(p, off), meta.owner);
  };
  K.faceData = (target) => {
    if (target?.constructor !== Spot || !target.piece || target.end !== undefined || target.sky || target.turns.length || Object.keys(target.off).length) throw new Error("Use an original face like top.bottom");
    const p = target.piece, n = target.d, axis = n.findIndex(Boolean);
    if (axis < 0 || !(p.kind === "box" || p.kind === "cylinder" && axis === 1)) throw new Error("Expected a box face or flat cylinder end");
    const f = p.world(), size = V.mul(p.extent, f.s);
    if (p.kind === "cylinder") {
      const r = (n[1] > 0 ? p.spec.r_top : p.spec.r) * f.s;
      size[0] = r * 2 * p.stretch[0];
      size[2] = r * 2 * p.stretch[2];
    }
    const t = Fr.point(f, V.add(V.flat(p.mid, n), V.mul(n, p.sup(n))));
    const axes = axis === 1 ? [0, 2] : axis === 0 ? [2, 1] : [0, 1];
    return { p, f: { ...f, s: 1, t }, n, axis, axes, size };
  };
  K.fitMeasure = (f, size, meta, exact = false) => {
    const ref = meta.owner ?? meta.refs?.[0];
    const rel = ref && Fr.then(Fr.inv(ref.world()), f);
    return (p) => {
      const now = ref ? Fr.then(ref.world(), rel) : Fr.then(p.parent?.world() ?? Fr.ID, f);
      return K.roomError(p, now, size, exact);
    };
  };
  const boards = new WeakMap();
  const specOf = K.panelSpec = (target, role) => {
    if (typeof target === "number") target = API.board(target);
    if (typeof target === "function" && !boards.has(target)) target = target();
    if (target && K.record(target) && !boards.has(target)) target = API.board(target);
    const spec = boards.get(target);
    if (!spec) throw new Error(role + " requires a board recipe, not an existing part");
    return { ...spec, name: spec.name ?? role };
  };
  const build = K.makeBoard = (spec, size, axis) => {
    const { name = "board", thick, up, overhang, ...opts } = spec;
    const span = [...size];
    if (thick > size[axis] + 1e-9) throw new Error(name + " exceeds the available thickness");
    span[axis] = thick;
    return designRule(API.box(name, { ...opts, size: span }), "board", { axis, thick, size: span });
  };
  const board = API.board = (...args) => {
    const [name, raw, extra] = K.specArgs(args, "board"), o = typeof raw === "number" ? { ...extra, thick: raw } : raw;
    if (extra && typeof raw !== "number") throw new Error("Pass a single board options object");
    const { size, ...other } = o ?? {};
    const thick = dim(o?.thick, "board thickness");
    const spec = { ...other, name: name === "board" ? undefined : name, thick };
    if (size !== undefined) {
      const [w, d] = dims(size, 2, "board size");
      return build(spec, [w, thick, d], 1);
    }
    const recipe = Object.freeze({
      thick,
      derive: (more) => board(name, { ...other, ...more }),
      fit: (r, options) => r.fit(recipe, options),
      cover: (side, options) => K.cover(spec, side, options),
      between: (a, b, options) => K.shelf(spec, a, b, options),
    });
    boards.set(recipe, spec);
    return recipe;
  };
  board.define = (o) => {
    if (o?.size !== undefined) throw new Error("board.define accepts thickness and style, not size");
    const spec = specOf(board(o), "board");
    const fn = K.define(board, o);
    fn.derive = (patch) => board.define({ ...o, ...patch });
    boards.set(fn, { ...spec, name: undefined });
    return fn;
  };
  K.fitTarget = (target, inner, axis, dimensions) => {
    if (boards.has(target)) return build(boards.get(target), inner, axis ?? 1);
    return typeof target === "function" ? target(dimensions) : target;
  };
  K.divider = (r, spec, index, count, along) => {
    const { f, size, meta } = K.regionData(r);
    const p = build(spec, size, meta.axis);
    const owner = meta.owner;
    if (owner && meta.attach) {
      if (owner.ids || owner.held || K.sealed(owner)) throw new Error("Split the frame before assembling or rendering it");
      const relative = Fr.then(Fr.inv(owner.world()), f);
      p.place((me, rough) => Fr.then(relative, rough), "mount divider");
      K.touch(owner);
      owner.adopt([p], "divider");
    } else r.fit(p);
    return designRule(p, "divider", { along, index, count, thick: spec.thick, steps: meta.steps }, meta.refs, K.fitMeasure(f, size, meta, true));
  };
  K.cover = (spec, face, options = {}) => {
    K.options(options, ["gap", "overhang"], "cover");
    const { p, f, n, axis, size } = K.faceData(face);
    const overhang = dim(options.overhang ?? spec.overhang ?? 0, "overhang", true), gap = dim(options.gap ?? 0, "gap", true);
    const span = size.map((x, i) => i === axis ? spec.thick : x + 2 * overhang);
    const pose = { ...f, t: Fr.point(f, V.mul(n, gap + spec.thick / 2)) };
    const q = build(spec, span, axis).place((me, rough) => Fr.then(pose, rough), "cover face");
    return designRule(q, "cover", { overhang, gap, axis }, [p], K.fitMeasure(pose, span, { owner: p }, true));
  };
  K.shelf = (spec, a, b, options = {}) => {
    const { align = "bottom", gap = 0 } = options;
    const r = K.between(a, b, { gap });
    if (axisOf(align) === K.regionData(r).meta.axis) throw new Error("board align must be across the span");
    return r.face(align, spec.thick).fit(board(spec.name ?? "board", spec));
  };
})();
