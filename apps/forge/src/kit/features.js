"use strict";
(() => {
  const { V, Fr, Piece, Spot, dim, dims, designRule } = K;
  const holes = new WeakMap();
  (K.keyed ??= []).push(holes);
  const border = (pose, size, normal, radius) => {
    const [u, v] = Fr.ID.m.filter((axis) => !V.dot(axis, normal));
    const center = V.mul(V.had(normal, size), 0.5);
    const corner = (x, y) => Fr.point(pose, V.add(center, V.had(size, V.add(V.mul(u, x / 2), V.mul(v, y / 2)))));
    const points = [corner(1, 1), corner(-1, 1), corner(-1, -1), corner(1, -1)];
    const outward = Fr.dir(pose, normal);
    if (V.dot(V.cross(V.sub(points[1], points[0]), V.sub(points[2], points[1])), outward) < 0) points.reverse();
    const contour = K.contour(points);
    return radius ? contour.round(radius) : contour;
  };
  K.roomBorder = (r) => {
    const { f, size, meta } = K.regionData(r);
    return border(f, size, meta.normal ?? Fr.ID.m[meta.axis ?? 2], meta.round);
  };
  Object.defineProperty(Spot.prototype, "border", { get() {
    const { f, size, n, axis, p } = K.faceData(this);
    if (p.kind !== "box") throw new Error("border requires a rectangular face");
    size[axis] = 0;
    return border(f, size, n);
  } });
  API.strip = (...args) => {
    const [name, { section, ...style }] = K.specArgs(args, "strip");
    const [width, height] = dims(section, 2, "strip section");
    const profile = [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([x, y]) => [x * width / 2, y * height / 2]);
    return { along: (path) => designRule(API.sweep(name, { ...style, path, profile }), "strip", { section }) };
  };
  const cut = (spot, name, options, batch) => {
    K.options(options, ["size", "depth", "round", "at"], "cutout");
    const { size: span, round = 0, at = [0, 0] } = options;
    const [w, h] = dims(span, 2, "cutout size");
    if (!Array.isArray(at) || at.length !== 2 || !at.every(Number.isFinite)) throw new Error("cutout at must be a pair of offsets");
    const piece = spot.piece;
    if (spot.constructor !== Spot || !piece || spot.turns.length || spot.end !== undefined || spot.sky || Object.keys(spot.off).length) throw new Error("Use cutout on an original box face");
    const original = K.core(piece);
    if (original.kind !== "box") throw new Error("cutout requires a box or a board");
    const openings = holes.get(piece) ?? new Map();
    if (!name || openings.has(name)) throw new Error("Each cutout must have a unique name");
    const f = piece.world(), n = spot.d, axis = n.findIndex(Boolean), [u, v] = axis === 1 ? [0, 2] : axis === 0 ? [2, 1] : [0, 1];
    if (round > Math.min(w, h) / 2) throw new Error("Cutout round exceeds half its smaller dimension");
    const full = V.mul(original.extent, f.s), depth = dim(options.depth ?? full[axis], "cutout depth");
    if (depth > full[axis] + 1e-9 || w + Math.abs(at[0]) * 2 > full[u] + 1e-9 || h + Math.abs(at[1]) * 2 > full[v] + 1e-9) throw new Error("Cutout exceeds face bounds");
    const size = [0, 0, 0], center = V.mul(n, (full[axis] - depth) / 2);
    center[u] = at[0]; center[v] = at[1];
    size[axis] = depth; size[u] = w; size[v] = h;
    const local = V.mul(center, 1 / f.s), pose = { ...f, t: Fr.point(f, local), s: 1 };
    const extra = Math.max(0.00001, dim(round, "round", true) * 2), through = depth >= full[axis] - 1e-9;
    const toolSize = [...size];
    toolSize[axis] += extra * (through ? 2 : 1);
    const t = V.add(pose.t, V.mul(Fr.dir(f, n), through ? 0 : extra / 2));
    const tool = API.box(name, { size: toolSize, round }).place((me) => {
      const fixed = { ...pose, t };
      return me.parent ? Fr.then(Fr.inv(me.parent.world()), fixed) : fixed;
    }, "cut opening");
    if (batch) batch.push(tool);
    else piece.subtract(tool);
    const data = { size, at, name, axis, round, depth };
    const r = K.room(pose, size, { name, owner: piece, refs: [piece], axis, normal: n, round, steps: [{ cutout: name }] });
    openings.set(name, r);
    holes.set(piece, openings);
    designRule(piece, "cutout", data);
    return r;
  };
  Spot.prototype.cutout = function (name, o) { return cut(this, name, o); };
  Piece.prototype.opening = function (name) {
    const r = holes.get(this)?.get(name);
    if (!r) throw new Error("No opening named " + name);
    return r;
  };
  Spot.prototype.vents = function (o) {
    const { count, size, gap, name = "vent", ...opts } = o;
    const step = dims(size, 2, "vent size")[0] + dim(gap, "vent gap");
    if (count > 2048) throw new Error("At most 2048 vents per row");
    const tools = [];
    const rooms = Array.from({ length: K.patternCount(count) }, (_, i) => cut(this, name + (i + 1), { ...opts, size, at: [(i - (count - 1) / 2) * step, 0] }, tools));
    this.piece.subtract(tools);
    return rooms;
  };
  Spot.prototype.feet = function (o) {
    const { inset, radius, height, name = "foot", ...style } = o;
    return API.corners(this, { inset }).map((point) => API.cyl(name, { ...style, radius, height }).under(point));
  };
  Spot.prototype.lip = function (o) {
    const { thick, height, name = "lip", ...style } = o;
    const { axis, n, f, size, p } = K.faceData(this);
    if (axis !== 1 || p.kind !== "box") throw new Error("lip requires a top or bottom box face");
    const rim = API.shell(name, { ...style, size: [size[0], height, size[2]], wall: thick, open: ["top", "bottom"] });
    const pose = { ...f, t: Fr.point(f, [0, n[1] < 0 ? -height : 0, 0]) };
    return designRule(rim.place((me, rough) => Fr.then(pose, rough), "place lip"), "lip", { thick, height }, [p]);
  };
})();
