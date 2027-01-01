"use strict";
(() => {
  const { V, Fr, Piece, X, Z, dims, dim, panelSpec, makeBoard, designRule } = K;
  const placeBetween = ({ between, below, height, depth, gap = 0 }) => {
    if (!Array.isArray(between) || between.length !== 2 || !between.every((p) => p instanceof Piece) || !(below instanceof Piece)) throw new Error("frame between requires two posts and below: top");
    dim(gap, "frame gap", true);
    const f = { ...below.world(), s: 1 };
    const ends = between.map((leg) => {
      const rel = Fr.then(Fr.inv(f), leg.world());
      const half = (v) => rel.s * leg.sup(Fr.dirBack(rel, v));
      return { lo: rel.t[0] - half([-1, 0, 0]), hi: rel.t[0] + half(X), front: rel.t[2] + half(Z) };
    }).sort((a, b) => a.lo - b.lo);
    const [a, b] = ends, w = dim(b.lo - a.hi - gap * 2, "frame span");
    const size = dims([w, height, depth], 3, "frame size");
    const at = [(a.hi + b.lo) / 2, -below.sup([0, -1, 0]) * below.world().s - gap, Math.min(a.front, b.front) - depth / 2];
    return { size, pose: { ...f, t: Fr.point(f, [at[0], at[1] - height, at[2]]) } };
  };
  const attach = K.attachRooms = (host, get) => {
    const resolve = (name) => {
      const regions = get();
      const info = Object.hasOwn(regions, name) ? regions[name] : undefined;
      if (!info) throw new Error("Unknown region: " + name);
      const f = host.world(), local = info.f;
      const world = Fr.then(f, local);
      return K.room({ ...world, s: 1 }, V.mul(info.size, world.s), { owner: host, name, refs: [host], attach: true, steps: [{ name }] });
    };
    Object.defineProperties(host, {
      region: { configurable: true, value: resolve },
      wall: { configurable: true, value: (side) => {
        if (!host.walls || !K.facesOfBox.includes(side) || !host.walls[side]) throw new Error("No wall on " + side);
        return host.walls[side];
      } },
      inside: { configurable: true, get() {
        const fn = Piece.prototype.inside.bind(host);
        const keys = ["width", "height", "depth", "size", "center", "name", "border", "split", "face", "fit", "inset", "avoid", "grid", "at", "named", "fill"];
        for (const key of keys) Object.defineProperty(fn, key, { get() {
          const r = resolve("inside"), v = r[key];
          return typeof v === "function" ? v.bind(r) : v;
        } });
        return fn;
      } },
    });
    return host;
  };
  const frame = API.frame = (...args) => {
    const [name, o] = K.specArgs(args, "frame");
    K.options(o, ["size", "height", "depth", "between", "below", "gap", ...K.facesOfBox, "mat", "tags", "key", "float", "through"], "frame");
    if (o.size !== undefined && [o.between, o.height, o.depth, o.gap, o.below].some((x) => x !== undefined)) throw new Error("Use either frame size or between, below, height and depth");
    const { size, pose } = o.size === undefined ? placeBetween(o) : { size: dims(o.size, 3, "frame size") };
    const walls = {}, specs = {};
    for (const side of K.facesOfBox) if (o[side] != null && o[side] !== false) specs[side] = panelSpec(o[side], side);
    if (!Object.keys(specs).length) throw new Error("A frame requires at least one board");
    const w = (s) => specs[s]?.thick ?? 0;
    const [width, height, depth] = size;
    const rise = dim(specs.bottom?.up ?? 0, "bottom up", true), over = dim(specs.top?.overhang ?? 0, "top overhang", true);
    const cavity = dims([width - w("left") - w("right"), height - rise - w("bottom") - w("top"), depth - w("front") - w("back")], 3, name + " inside");
    const mid = [(w("right") - w("left")) / 2, rise + w("bottom") + cavity[1] / 2, (w("back") - w("front")) / 2];
    const place = (side, span, center) => {
      const spec = specs[side];
      if (!spec) return;
      const axis = K.axisOfFace(side);
      const part = makeBoard(spec, span, axis).center(center);
      walls[side] = designRule(part, "wall", { side, span, center }, [], (p) => K.roomError(p, Fr.then(p.parent.world(), { ...Fr.ID, t: center }), span, true));
    };
    place("top", [width + over * 2, w("top"), depth + over * 2], [0, height - w("top") / 2, 0]);
    const sideH = height - w("top");
    for (const [side, s] of [["left", 1], ["right", -1]]) place(side, [w(side), sideH, depth], [s * (width - w(side)) / 2, sideH / 2, 0]);
    place("bottom", [cavity[0], w("bottom"), depth], [mid[0], rise + w("bottom") / 2, 0]);
    for (const [side, s] of [["front", 1], ["back", -1]]) place(side, [cavity[0], cavity[1], w(side)], [mid[0], mid[1], s * (depth - w(side)) / 2]);
    const { key, tags, mat, float, through } = o;
    const host = API.group(name, Object.values(walls), { key, tags, mat, float, through });
    if (pose) host.place((me, rough) => Fr.then(pose, rough), "span posts");
    const inside = { size: cavity, f: { ...Fr.ID, t: mid } };
    attach(host, () => ({ inside }));
    Object.defineProperty(host, "walls", { configurable: true, value: Object.freeze(walls) });
    return designRule(host, "frame", { size, inside: cavity, walls: Object.keys(walls), rise, overhang: over }, [...(o.between ?? []), o.below]);
  };
  const tray = API.tray = (...args) => {
    const [name, o] = K.specArgs(args, "tray");
    const { wall, bottom = wall, front = wall, size, ...rest } = o;
    const build = ({ width, height, depth }) => frame(name, { ...rest, size: [width, height, depth], left: wall, right: wall, back: wall, bottom, front });
    if (!size) return build;
    const [width, height, depth] = dims(size, 3, "tray size");
    return build({ width, height, depth });
  };
  API.shell = (...args) => {
    const [name, { wall, open = "top", ...o }] = K.specArgs(args, "shell");
    const skip = [].concat(open);
    skip.forEach(K.axisOfFace);
    const walls = Object.fromEntries(K.facesOfBox.filter((k) => !skip.includes(k)).map((k) => [k, wall]));
    return frame(name, { ...walls, ...o });
  };
  for (const make of [frame, tray, API.shell]) make.define = (o) => K.define(make, o);
})();
