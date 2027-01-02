"use strict";
(() => {
  const { V, Fr, Y, Z, WORDS, Spot, Piece, dim, dims, room, relate } = K;
  const axisOf = K.axisOfFace;
  const dir = (v, name) => {
    const a = K.vec(v, name);
    if (!(V.len(a) > 1e-9)) throw new Error(name + " must be nonzero");
    return V.norm(a);
  };
  API.region = (...args) => {
    if (args[0] instanceof Piece) return room(new K.Cell("bounds", {}, { piece: args[0] }, { owner: args[0] }), { name: args[0].name });
    const [name, o] = K.specArgs(args, "region");
    K.options(o, ["size", "center", "up", "front"], "region");
    const size = dims(o.size, 3, name), up = dir(o.up ?? Y, "up"), front = dir(o.front ?? Z, "front");
    if (V.len(V.cross(up, front)) < 1e-6) throw new Error("region up and front must not be parallel");
    return room(new K.Cell("region", { size, center: o.center && K.vec(o.center, "center"), up, front }), { name });
  };
  class Anchor extends Spot {
    constructor(cell, index = 0, off = [0, 0, 0]) {
      super(cell.owner ?? null, cell.value.items[index].n);
      K.bindCell(this, cell);
      Object.assign(this, { index, off3: off });
    }
    find(space) {
      const cell = K.cellOf(this), owner = cell.owner, unit = K.scaleOf(space ?? null), it = cell.at(unit, space ?? null).items[this.index];
      if (!it) throw new Error("This " + cell.kind + " position no longer exists after the change");
      const f = owner ? owner.seen(space ?? null) : Fr.ID, n = V.norm(Fr.dir(f, it.n)), k = owner ? unit / K.scaleOf(owner) : 1;
      return { p: Fr.point(f, V.add(it.p, V.mul(this.off3, k))), n, m: (it.m ?? Fr.ID.m).map((v) => Fr.dir(f, v)), t: K.tangent(n), who: owner ?? null, radial: it.radial && Fr.dir(f, it.radial) };
    }
    slide(o) {
      if (Object.values(o).some((v) => typeof v === "string")) throw new Error("Slide this position in meters; percentages need a face");
      return new Anchor(K.cellOf(this), this.index, V.add(this.off3, K.offset(o, () => 0, "anchor", this.d)));
    }
    turn() { throw new Error("Cannot turn a fixed position"); }
    get topology() { return { kind: K.cellOf(this).kind, index: this.index }; }
  }
  K.Anchor = Anchor;
  K.law("point", {
    fields: ["offsets"],
    solve({ side, offsets }, { from }, { of }) {
      const v = of(from), n = side === "center" ? Y : WORDS[side], half = V.mul(v.size, 0.5), at = side === "center" ? [0, 0, 0] : V.had(n, half);
      const off = K.offset(offsets, (d) => Math.abs(V.dot(half, d)), "room", n);
      return { items: [{ p: Fr.point(v.f, V.add(at, off)), n: Fr.dir(v.f, n), m: v.f.m }] };
    },
    face(x) {
      const cell = K.cellOf(x), { side, offsets } = cell.data, owner = cell.owner, v = K.cellOf(cell.refs.from).at(1), s = owner ? K.scaleOf(owner) : 1;
      if (side === "center") throw new Error("The center of a region is not a face");
      const n = WORDS[side], axis = axisOf(side), [u, w] = [[2, 1], [0, 2], [0, 1]][axis], half = V.mul(v.size, 0.5), off = V.add(K.offset(offsets, (d) => Math.abs(V.dot(half, d)), "room", n), x.off3);
      const lo = [-half[u] - off[u], -half[w] - off[w]].map((k) => k / s), hi = [half[u] - off[u], half[w] - off[w]].map((k) => k / s);
      return { piece: owner ?? null, m: v.f.m, t: Fr.point(v.f, V.add(V.had(n, half), off)), axis, sign: n[axis], lo, hi, outline: [[hi[0], hi[1]], [lo[0], hi[1]], [lo[0], lo[1]], [hi[0], lo[1]]], flat: true, rect: true };
    },
  });
  K.roomPoint = (r, side, offsets) => {
    if (side !== "center") axisOf(side);
    return new Anchor(K.roomAfter(r, "point", { side, offsets: { ...offsets } }));
  };
  K.law("extrude", { fields: ["depth", "inset"], solve({ depth, inset = 0 }, { face }, { unit }) {
    const it = K.faceOf(face), { f, size, mid } = K.faceFrame(it, unit), [u, v] = K.faceAxes(it), span = [0, 0, 0], at = [0, 0, 0];
    span[it.axis] = Math.abs(depth);
    at[it.axis] = it.sign * depth / 2;
    [u, v].forEach((k, j) => { span[k] = dim(size[j] - 2 * inset, "region width"); at[k] = mid[j]; });
    const normal = [0, 0, 0];
    normal[it.axis] = it.sign;
    return { f: { ...f, t: Fr.point(f, at) }, size: span, axis: it.axis, normal };
  } });
  Spot.prototype.region = function (depth, o = {}) {
    K.options(o, ["inset"], "face region");
    if (!Number.isFinite(depth) || !depth) throw new Error("A face region needs a depth in meters; negative depths go into the part");
    return room(new K.Cell("extrude", { depth, inset: o.inset }, { face: this }, { owner: K.faceOf(this).piece }), {});
  };

  const boards = new WeakMap();
  const specOf = K.panelSpec = (target, role) => {
    if (typeof target === "number") target = API.board(target);
    if (typeof target === "function" && !boards.has(target)) target = target();
    if (target && !(target instanceof Piece) && K.record(target) && !boards.has(target)) target = API.board(target);
    const spec = boards.get(target);
    if (!spec) throw new Error(role + " requires a board recipe, not an existing part");
    return { ...spec, name: spec.name ?? role };
  };
  const core = ({ name, thick, up, overhang, size, ...opts }) => opts;
  const blank = K.blankBoard = (spec, size) => API.box(spec.name ?? "board", { ...core(spec), size });
  K.resizeBox = (p, size) => {
    const c = K.core(p), span = dims(size, 3, K.say(p) + " size");
    if (c.kind !== "box") throw new Error(K.say(p) + " is not a resizable board");
    if (c.spec.size.every((x, i) => x === span[i])) return;
    const was = c.spec;
    c.spec = { ...was, size: span };
    if (c.born) c.born = { ...c.born, args: [span, c.born.args[1]] };
    for (let g = p.stood; g; g = g.stood) if (g.spec === was) Object.assign(g, { spec: c.spec, born: c.born });
    K.touch(p);
  };
  K.law("board", { fields: ["thick", "size"], sizes: ["size"], take: ({ size: [w, thick, d] }) => ({ size: [w, d], thick }), apply: (p, { data: { size: [w, d], thick } }) => K.resizeBox(p, [w, thick, d]), measure: (p, { data: { size: [w, d], thick } }) => K.sizeChecks(p, [w, thick, d]) });
  const board = API.board = (...args) => {
    const [name, raw, extra] = K.specArgs(args, "board"), o = typeof raw === "number" ? { ...extra, thick: raw } : raw;
    if (extra && typeof raw !== "number") throw new Error("Pass a single board options object");
    const { size, ...other } = o ?? {};
    const thick = dim(o?.thick, "board thickness"), spec = { ...other, name: name === "board" ? undefined : name, thick };
    if (size !== undefined) {
      const [w, d] = dims(size, 2, "board size"), p = blank(spec, [w, thick, d]);
      relate(p, "board", { thick, size: [w, d] });
      return p;
    }
    const recipe = Object.freeze({
      thick,
      derive: (more) => board(name, { ...other, ...more }),
      fit: (r, options) => r.fit(recipe, options),
      cover: (side, options) => K.cover(spec, side, options),
      between: (a, b, options) => K.shelf(spec, a, b, options),
    });
    boards.set(recipe, spec);
    return K.markRecipe(recipe, { make: board, title: "board", defaults: spec });
  };
  board.define = (o) => {
    if (o?.size !== undefined) throw new Error("board.define accepts thickness and style, not size");
    const spec = specOf(board(o), "board"), fn = K.define(board, o, "board");
    Object.defineProperty(fn, "derive", { value: (patch) => board.define({ ...o, ...patch }) });
    boards.set(fn, { ...spec, name: undefined });
    return fn;
  };

  K.bodyIn = (p) => {
    const q = p.kind === "group" && !K.sealed(p) ? p.kids.find((k) => K.groupSlot(k)?.name === "body") : undefined;
    return q ? [q, q.local()] : [p, Fr.ID];
  };
  K.envelope = (p, s) => {
    const own = K.relations(p).find((op) => op.law.envelope)?.law.envelope(p), [q, f] = K.bodyIn(p);
    if (own || q === p) return { mid: own?.mid ?? p.mid, size: V.mul(own?.size ?? p.extent, s) };
    const [hi, lo] = [1, -1].map((k) => Fr.ID.m.map((d) => V.dot(f.t, d) + k * f.s * q.sup(Fr.dirBack(f, V.mul(d, k)))));
    return { mid: V.mix(lo, hi, 0.5), size: V.mul(V.sub(hi, lo), s) };
  };
  const spanOf = ({ data: { thick } }, { inner, axis }) => {
    if (thick === undefined) return inner;
    if (thick > inner[axis] + 1e-9) throw new Error("The board exceeds the available thickness: " + thick + " m in " + inner[axis] + " m");
    return inner.map((x, i) => (i === axis ? thick : x));
  };
  const solve = ({ gap = 0 }, { room: r }, { space }) => {
    const { f, size, axis = 1 } = K.roomIn(r, space), [inner, offset] = K.insetSize(size, gap, "fit");
    return { f, inner, offset, axis, center: Fr.point(f, offset) };
  };
  const apply = (p, op) => {
    const v = op.value;
    if (op.data.thick !== undefined) return K.resizeBox(p, spanOf(op, v));
    if (op.data.fills && op.ready) K.refill(p, op, K.sizeWords(v.inner));
    op.ready = true;
  };
  const pose = (me, rough, op) => {
    const { f, inner, offset } = op.value, { mid, size } = K.envelope(me, rough.s);
    size.forEach((x, i) => {
      if (!Number.isFinite(x) || x < 0 || x > inner[i] + 1e-9) throw new Error(K.say(me) + " does not fit in the cell: " + ["width", "height", "depth"][i] + " " + x + " m, available " + ["width", "height", "depth"][i] + " is only " + inner[i] + " m");
    });
    return Fr.then(f, { ...rough, t: V.sub(offset, Fr.point(rough, mid)) });
  };
  const tell = ({ inner, axis }, { data }) => ({ available: inner, ...(data.thick !== undefined && { axis }) });
  const measure = (p, op) => {
    const v = op.value;
    return op.data.thick !== undefined ? K.roomChecks(p, { ...v.f, t: v.center }, spanOf(op, v), true) : K.roomChecks(p, v.f, K.roomIn(op.refs.room, p.parent).size, false, op.data.gap);
  };
  K.law("fit", { fields: ["gap", "thick"], solve, apply, pose, tell, measure, tied: ({ data }) => (data.fills ? ["size", "width", "height", "depth"] : data.thick === undefined ? [] : ["size"]) });
  K.law("divider", { fields: ["thick"], solve, apply, pose, tell, measure, tied: ["size"], spread: (op, { thick }) => (thick === undefined ? [] : [[K.cellOf(op.refs.room).refs.from, { gap: thick }]]) });
  K.fitRoom = (r, target, gap) => {
    const meta = K.regionData(r), [inner] = K.insetSize(meta.size, gap, "fit"), words = K.sizeWords(inner);
    if (boards.has(target)) {
      const spec = specOf(target, "board"), axis = meta.meta.axis ?? 1, p = blank(spec, inner.map((x, i) => (i === axis ? Math.min(x, spec.thick) : x)));
      relate(p, "fit", { gap, thick: spec.thick }, { room: r });
      return p;
    }
    const recipe = K.recipeOf(target), make = recipe ? (now) => K.fitRecipe(target, recipe, now) : typeof target === "function" ? target : undefined, p = make ? make(words) : target;
    if (!(p instanceof Piece)) throw new Error("fit expects a part. If using a function, return the part");
    if (p.parent) throw new Error(K.say(p) + " already belongs to a group. Fit the group or fit before grouping");
    if (p.nudges.length || p.guest) throw new Error(K.say(p) + " cannot be fitted with offsets or attachments. Use a standalone part");
    p.open("fit into cell");
    relate(p, "fit", { gap, fills: make ? true : undefined }, { room: r }, { make, ready: false });
    K.glance(() => p.local());
    return p;
  };
  K.divider = (r, spec, index, count, along) => {
    const meta = K.regionData(r), owner = meta.meta.owner, p = blank(spec, meta.size);
    relate(p, "divider", { along, index, count, thick: spec.thick }, { room: r });
    if (owner && meta.meta.attach) {
      if (owner.ids || owner.held || K.sealed(owner)) throw new Error("Split the frame before assembling or rendering it");
      K.touch(owner);
      owner.adopt([p], "divider");
    }
    return p;
  };
  K.law("cover", {
    fields: ["thick", "gap", "overhang"],
    tied: ["size"],
    solve({ thick, gap, overhang }, { face }, { space }) {
      const unit = K.scaleOf(space), it = K.faceOf(face), { f, size, mid } = K.faceFrame(it, unit), [u, v] = K.faceAxes(it), span = [0, 0, 0], at = [0, 0, 0];
      span[it.axis] = thick;
      at[it.axis] = it.sign * (gap + thick / 2);
      [u, v].forEach((k, j) => { span[k] = size[j] + 2 * overhang; at[k] = mid[j]; });
      const g = it.piece ? { ...Fr.then(it.piece.seen(space), f), s: 1 } : f;
      return { f: { ...g, t: Fr.point(g, at) }, span, axis: it.axis };
    },
    apply: (p, op) => K.resizeBox(p, op.value.span),
    pose: (me, rough, op) => Fr.then(op.value.f, rough),
    tell: ({ axis }) => ({ axis }),
    measure: (p, op) => K.roomChecks(p, op.value.f, op.value.span, true),
  });
  K.cover = (spec, face, options = {}) => {
    K.options(options, ["gap", "overhang"], "cover");
    const overhang = dim(options.overhang ?? spec.overhang ?? 0, "overhang", true), gap = dim(options.gap ?? 0, "gap", true), p = blank(spec, [1, 1, 1]);
    relate(p, "cover", { thick: spec.thick, overhang, gap }, { face });
    return p;
  };
  K.shelf = (spec, a, b, options = {}) => {
    K.options(options, ["align", "gap"], "board between");
    const { align = "bottom", gap = 0 } = options, r = K.between(a, b, { gap });
    if (axisOf(align) === K.regionData(r).meta.axis) throw new Error("board align must be across the span");
    return r.face(align, spec.thick).fit(board(spec.name ?? "board", spec));
  };
})();
