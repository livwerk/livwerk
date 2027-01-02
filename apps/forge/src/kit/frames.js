"use strict";
(() => {
  const { Fr, Piece, X, Z, dims, dim, panelSpec, relate } = K;
  const SIDES = K.facesOfBox;
  const posts = ({ height, depth, gap = 0 }, { between, below }, space) => {
    dim(gap, "frame gap", true);
    const k = K.scaleOf(below) / K.scaleOf(space), f = { ...below.seen(space), s: 1 }, back = Fr.inv(f);
    const ends = between.map((leg) => {
      const rel = Fr.then(back, leg.seen(space)), half = (v) => rel.s * leg.sup(Fr.dirBack(rel, v));
      return { lo: rel.t[0] - half([-1, 0, 0]), hi: rel.t[0] + half(X), front: rel.t[2] + half(Z) };
    }).sort((a, b) => a.lo - b.lo);
    const [a, b] = ends, size = dims([dim(b.lo - a.hi - gap * 2, "frame span"), height, depth], 3, "frame size");
    return { size, f: { ...f, t: Fr.point(f, [(a.hi + b.lo) / 2, -below.sup([0, -1, 0]) * k - gap - height, Math.min(a.front, b.front) - depth / 2]) } };
  };
  const planned = (size, specs) => {
    const w = (s) => specs[s]?.thick ?? 0, [width, height, depth] = size, walls = {};
    const rise = dim(specs.bottom?.up ?? 0, "bottom up", true), over = dim(specs.top?.overhang ?? 0, "top overhang", true);
    const cavity = dims([width - w("left") - w("right"), height - rise - w("bottom") - w("top"), depth - w("front") - w("back")], 3, "frame inside");
    const mid = [(w("right") - w("left")) / 2, rise + w("bottom") + cavity[1] / 2, (w("back") - w("front")) / 2], sideH = height - w("top");
    const put = (side, span, center) => { if (specs[side]) walls[side] = { span, center }; };
    put("top", [width + over * 2, w("top"), depth + over * 2], [0, height - w("top") / 2, 0]);
    for (const [side, s] of [["left", 1], ["right", -1]]) put(side, [w(side), sideH, depth], [s * (width - w(side)) / 2, sideH / 2, 0]);
    put("bottom", [cavity[0], w("bottom"), depth], [mid[0], rise + w("bottom") / 2, 0]);
    for (const [side, s] of [["front", 1], ["back", -1]]) put(side, [cavity[0], cavity[1], w(side)], [mid[0], mid[1], s * (depth - w(side)) / 2]);
    return { size, walls, rise, over, spaces: { inside: { size: cavity, f: { ...Fr.ID, t: mid } } } };
  };
  K.law("frame", {
    fields: ["size", "height", "depth", "gap", "walls"],
    fixed: { sides: "the set of walls" },
    solve(o, refs, { space }) {
      const spot = refs.between ? posts(o, refs, space) : { size: o.size };
      return { ...planned(spot.size, o.walls), f: spot.f };
    },
    pose: (me, rough, { value: { f } }) => (f ? Fr.then(f, rough) : K.origin.rest(me, rough)),
    tell: ({ size, walls, rise, over, spaces }) => ({ size, inside: spaces.inside.size, walls: Object.keys(walls), rise, overhang: over }),
    measure: (p, { value: { spaces } }) => [["left", "right"], ["top", "bottom"], ["front", "back"]].flatMap(([a, b], i) => {
      if (!p.walls[a] || !p.walls[b]) return [];
      const at = (side, s) => { const w = p.walls[side], f = w.local(); return f.t[i] + s * f.s * w.sup(Fr.dirBack(f, Fr.ID.m[i].map((x) => x * s))); };
      const expected = spaces.inside.size[i], actual = at(a, -1) - at(b, 1);
      return [{ what: "inside " + ["width", "height", "depth"][i], expected, actual, error: Math.abs(actual - expected), unit: "m" }];
    }),
    merge: (data, change) => ({ ...data, ...change, ...(change.walls && { walls: Object.fromEntries(Object.entries({ ...data.walls, ...change.walls }).map(([k, w]) => [k, { ...data.walls[k], ...(typeof w === "number" ? { thick: w } : w) }])) }) }),
  });
  K.law("wall", {
    tied: ["size"],
    solve: ({ side }, { frame }, { of }) => of(frame).walls[side],
    apply: (p, op) => K.resizeBox(p, op.value.span),
    pose: (me, rough, op) => ({ ...rough, t: op.value.center }),
    tell: ({ span }, { refs, data }) => ({ thick: refs.frame.data.walls[data.side].thick, size: span }),
    measure: (p, { value: { span, center } }) => K.roomChecks(p, { ...Fr.ID, t: center }, span, true),
  });
  K.openSpaces = (host, cell) => {
    const resolve = (name) => K.room(new K.Cell("space", { name }, { host: cell }, { owner: host }), { name, attach: true });
    Object.defineProperties(host, {
      region: { value: resolve, configurable: true },
      inside: { get: () => resolve("inside"), configurable: true },
      wall: { configurable: true, value: (side) => {
        if (!host.walls || !SIDES.includes(side) || !host.walls[side]) throw new Error("No wall on " + side);
        return host.walls[side];
      } },
    });
    return host;
  };
  const frame = API.frame = (...args) => {
    const [name, o] = K.specArgs(args, "frame");
    K.options(o, ["size", "height", "depth", "between", "below", "gap", ...SIDES, "mat", "tags", "key", "float", "through"], "frame");
    const { between, below, height, depth, gap, size } = o;
    if (size !== undefined && [between, height, depth, gap, below].some((x) => x !== undefined)) throw new Error("Use either frame size or between, below, height and depth");
    if (size === undefined && (!Array.isArray(between) || between.length !== 2 || !between.every((p) => p instanceof Piece) || !(below instanceof Piece))) throw new Error("frame between requires two posts and below: top");
    const specs = {}, walls = {}, parts = {};
    for (const side of SIDES) if (o[side] != null && o[side] !== false) specs[side] = panelSpec(o[side], side);
    const sides = Object.keys(specs);
    if (!sides.length) throw new Error("A frame requires at least one board");
    for (const side of sides) {
      const { thick, up, overhang } = specs[side];
      walls[side] = JSON.parse(JSON.stringify({ thick, up, overhang }));
    }
    const data = size ? { size: dims(size, 3, "frame size"), walls } : { height, depth, gap: gap ?? 0, walls };
    const order = ["top", "left", "right", "bottom", "front", "back"].filter((side) => specs[side]);
    for (const side of order) parts[side] = K.blankBoard(specs[side], [0, 1, 2].map((i) => (i === K.axisOfFace(side) ? specs[side].thick : 1)));
    const { key, tags, mat, float, through } = o, host = API.group(name, order.map((side) => parts[side]), { key, tags, mat, float, through });
    Object.defineProperty(host, "walls", { configurable: true, value: Object.freeze(parts) });
    const op = relate(host, "frame", data, size ? {} : { between: [...between], below }, { still: !!size, owner: host });
    for (const side of order) relate(parts[side], "wall", { side }, { frame: op });
    return K.openSpaces(host, op);
  };
  const tray = API.tray = (...args) => {
    const [name, o] = K.specArgs(args, "tray");
    K.options(o, ["wall", "bottom", "front", "size", "mat", "tags", "key", "float", "through"], "tray");
    const { wall, bottom = wall, front = wall, size, ...rest } = o;
    const build = ({ width, height, depth }) => frame(name, { ...rest, size: [width, height, depth], left: wall, right: wall, back: wall, bottom, front });
    if (!size) return build;
    const [width, height, depth] = dims(size, 3, "tray size");
    return build({ width, height, depth });
  };
  const shell = API.shell = (...args) => {
    const [name, { wall, open = "top", ...o }] = K.specArgs(args, "shell"), skip = [].concat(open);
    skip.forEach(K.axisOfFace);
    return frame(name, { ...Object.fromEntries(SIDES.filter((k) => !skip.includes(k)).map((k) => [k, wall])), ...o });
  };
  for (const [title, make] of Object.entries({ frame, tray, shell })) make.define = (o) => K.define(make, o, title);
  K.sizeable = (p) => K.relations(p).find((op) => ["frame", "layout"].includes(op.kind) && op.data.size);
})();
