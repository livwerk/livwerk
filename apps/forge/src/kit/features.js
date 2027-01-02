"use strict";
(() => {
  const { V, Fr, Piece, Spot, dim, dims, relate } = K;
  const openings = new WeakMap(), STYLE = ["mat", "key", "tags", "float", "through", "noise", "grain", "crease"];
  (K.keyed ??= []).push(openings);
  const limits = (l) => [0, 1].map((k) => { const v = l.map((p) => p[k]); return [Math.min(...v), Math.max(...v)]; });
  const outlineOf = (o) => {
    if (o.outline) return o.outline;
    if (o.slot) { const [w, h] = o.slot, r = Math.min(w, h) / 2; return [[1, 1], [-1, 1], [-1, -1], [1, -1]].map(([x, y]) => ({ at: [x * w / 2, y * h / 2], round: r * 0.9999 })); }
  };
  const ringOf = (o) => { const l = outlineOf(o); return l && K.ring(l, "feature outline"); };
  const KINDS = ["size", "radius", "outline", "slot"];
  const shapeOf = (o, who) => {
    const got = KINDS.filter((k) => o[k] !== undefined);
    if (got.length !== 1) throw new Error(who + " needs exactly one of " + KINDS.join(", "));
    if (o.size) dims(o.size, 2, who + " size");
    if (o.slot) dims(o.slot, 2, who + " slot");
    if (o.radius !== undefined) dim(o.radius, who + " radius");
    if (o.round !== undefined) dim(o.round, who + " round", true);
    if (o.size && o.round > Math.min(...o.size) / 2) throw new Error((who === "cutout" ? "Cutout" : who) + " round exceeds half its smaller dimension");
    if (o.round && !o.size) throw new Error(who + " round applies to size. Give rounded corners in the outline itself");
    if (o.outline) K.ring(o.outline, who + " outline");
    return got[0];
  };
  const spread = (o) => {
    if (o.size) return limits([[o.size[0] / 2, o.size[1] / 2], [-o.size[0] / 2, -o.size[1] / 2]]);
    if (o.radius !== undefined) return [[-o.radius, o.radius], [-o.radius, o.radius]];
    return limits(ringOf(o));
  };
  const settled = (o, { face, center }, { piece, unit }) => {
    const it = K.faceOf(face), { s, f, size: wide, mid } = K.faceFrame(it, unit), n = K.faceNormal(it), [u, v] = K.faceAxes(it), at = [...(o.at ?? [0, 0])];
    if (center) {
      const c = center.find(piece), d = V.mul(V.sub(c.p, it.t), s);
      at[0] += V.dot(d, it.m[u]);
      at[1] += V.dot(d, it.m[v]);
    }
    const [[x0, x1], [y0, y1]] = spread(o), room = [[mid[0] - wide[0] / 2, mid[0] + wide[0] / 2], [mid[1] - wide[1] / 2, mid[1] + wide[1] / 2]];
    const clear = at[0] + x0 >= room[0][0] - 1e-9 && at[0] + x1 <= room[0][1] + 1e-9 && at[1] + y0 >= room[1][0] - 1e-9 && at[1] + y1 <= room[1][1] + 1e-9;
    const point = [0, 0, 0];
    point[u] = at[0]; point[v] = at[1];
    const probe = it.flat ? [] : K.castOn(piece, [[0, 0], [x0, y0], [x1, y0], [x1, y1], [x0, y1]].map(([x, y]) => { const q = [0, 0, 0]; q[u] = at[0] + x; q[v] = at[1] + y; return [...V.add(Fr.point(f, q), V.mul(n, 0.001)), ...V.mul(n, -1)]; })).map((h) => (h ? (V.dot(V.sub(it.t, h.p), n)) * s : 0)), dip = Math.max(0, ...probe);
    return { it, s, f, n, u, v, clear, dip, origin: Fr.point(f, point), through: (V.dot(it.t, n) + piece.sup(V.mul(n, -1))) * s, above: Math.max(0, piece.sup(n) - V.dot(it.t, n)) * s };
  };
  const aim = ({ it, f, n, u, origin }, out) => {
    const up = it.m[K.faceAxes(it)[1]], x = V.cross(up, n), hand = Math.sign(V.dot(x, it.m[u])) || 1;
    return { hand, frame: (lift) => ({ m: out ? Fr.basis(n, up) : [x, up, n], t: V.add(origin, V.mul(n, lift * f.s)), s: f.s, flip: false }) };
  };
  const tools = {
    size: (name, o, deep, style) => API.box(name, { round: 0, ...style, size: [o.size[0], o.size[1], deep], ...(o.round && { round: o.round }) }),
    radius: (name, o, deep, style) => API.cyl(name, { round: 0, ...style, radius: o.radius, height: deep }),
    ring: (name, o, deep, style, hand) => API.plate(name, { round: 0, ...style, outline: ringOf(o).map(([x, y]) => [x * hand, y]), depth: deep }),
  };
  const matching = (data, like) => ({ ...data, ...Object.fromEntries(["size", "radius", "round", "slot", "outline"].filter((k) => like[k] !== undefined).map((k) => [k, k === "size" || k === "slot" ? (data.turned ? [...like[k]].reverse() : like[k]).map((x) => x + 2 * data.play) : k === "radius" ? like[k] + data.play : like[k]])), depth: like.height + data.room });
  const remake = (op, deep, hand) => {
    const { o: data } = op.value, kind = data.size ? "size" : data.radius !== undefined ? "radius" : "ring", key = JSON.stringify([data.size, data.radius, data.round, outlineOf(data), deep, hand]);
    if (op.made === key) return;
    op.made = key;
    const q = tools[kind](op.tool?.name ?? data.name, data, deep, op.style, hand);
    if (!op.tool) return op.tool = q;
    for (const k of ["kind", "spec", "opts", "born", "path", "raw"]) op.tool[k] = q[k];
    K.all.splice(K.all.lastIndexOf(q), 1);
    K.touch(op.tool);
  };
  const hold = (op, host) => {
    op.tool.place((me) => Fr.then(host.seen(me.parent ?? null), op.lay), "shape a feature");
    return op.tool;
  };
  const shaped = {
    solve(data, refs, ctx) {
      const o = refs.like ? matching(data, refs.like.data) : data, spot = settled(o, refs, ctx), depth = o.mode === "add" ? o.height : Math.min(o.depth ?? spot.through, spot.through), { it, f, u, v, n } = spot;
      if (!spot.clear && !o.free) throw new Error((o.mode === "add" ? "This feature" : "Cutout") + " exceeds face bounds");
      if (o.mode !== "add" && o.depth !== undefined && o.depth > spot.through + 1e-9) throw new Error("Cutout exceeds face bounds");
      const [[x0, x1], [y0, y1]] = spread(o), size = [0, 0, 0], at = [0, 0, 0], normal = [0, 0, 0], sign = o.mode === "add" ? 1 : -1;
      normal[it.axis] = it.sign;
      size[it.axis] = depth; size[u] = x1 - x0; size[v] = y1 - y0;
      at[it.axis] = sign * it.sign * depth / 2; at[u] = (x0 + x1) / 2; at[v] = (y0 + y1) / 2;
      const ring = o.radius !== undefined ? Array.from({ length: 48 }, (_, i) => [o.radius * API.cosd(i * 7.5), o.radius * API.sind(i * 7.5)]) : ringOf(o);
      const own = { f: { ...f, t: Fr.point({ ...f, t: spot.origin }, at) }, size, axis: it.axis, normal, round: o.round || undefined, outline: ring && ring.map(([x, y]) => [x - at[u], y - at[v]]) };
      return { o, spot, depth, cut: depth >= spot.through - 1e-9, spaces: { [o.name]: { ...own, f: { ...own.f, s: own.f.s * spot.s }, size: V.mul(size, 1 / spot.s) } }, n };
    },
    apply(p, op) {
      const { o: data, spot, depth, cut } = op.value, { hand, frame } = aim(spot, data.radius !== undefined), add = data.mode === "add", over = Math.max(1e-5, (data.round ?? 0) * 2);
      const rise = add ? 0 : over + (data.depth === undefined ? spot.above : 0), sink = spot.dip + (data.sink ?? 1e-5), deep = add ? depth + sink : depth + rise + (cut ? over : 0);
      remake(op, deep, hand);
      op.lay = frame(add ? (depth - sink) / 2 : rise - deep / 2);
      op.tool.fixed = null;
    },
    tell: ({ depth, cut }, { data }) => (data.mode === "add" ? {} : { depth, through: cut }),
    measure(p, op) {
      const { spot: { n, it, s, origin }, spaces, depth } = op.value, { size, f } = spaces[op.data.name], add = op.data.mode === "add", [u, v] = K.faceAxes(it), base = V.dot(origin, n), high = p.sup(n) + 0.001;
      const rays = [[0, 0], ...Array.from({ length: 8 }, (_, i) => [0.4 * API.cosd(i * 45), 0.4 * API.sind(i * 45)])].map(([x, y]) => { const q = [0, 0, 0]; q[u] = x * size[u]; q[v] = y * size[v]; const c = Fr.point({ ...f, s: 1 }, q); return [...V.add(c, V.mul(n, high - V.dot(c, n))), ...V.mul(n, -1)]; });
      const reach = K.castOn(p, rays).map((h) => (h ? (add ? 1 : -1) * (V.dot(h.p, n) - base) * s : add ? 0 : depth)), actual = Math.max(...reach);
      return [{ what: add ? "height" : "clear depth", expected: depth, actual, error: Math.max(0, depth - actual), least: true, tolerance: 1e-5, unit: "m" }];
    },
  };
  K.law("cutout", { ...shaped, fields: ["size", "radius", "round", "at", "depth", "slot", "outline", "play"] });
  K.law("boss", { ...shaped, fields: ["size", "radius", "round", "at", "height", "slot", "outline"] });
  const style = (o) => Object.fromEntries(Object.entries(o).filter(([k]) => STYLE.includes(k)));
  const clean = (o) => JSON.parse(JSON.stringify(o));
  const shape = K.shapeFace = (spot, name, options, mode, batch, like) => {
    const who = mode === "add" ? "boss" : "cutout", keys = [...KINDS, "round", "at", "free", ...(mode === "add" ? ["height", "sink"] : ["depth"]), ...STYLE];
    K.options(options, keys, who);
    const { at, ...more } = options, it = K.faceOf(spot), piece = it.piece, kind = like ? "size" : shapeOf(options, who);
    if (!piece) throw new Error(who + " needs a face of a part. Regions have no material");
    if (K.sealed(piece)) K.touch(piece);
    if (piece.ids) throw new Error(K.say(piece) + " is already built. Shape it before rendering or build()");
    const table = openings.get(piece) ?? new Map();
    if (typeof name !== "string" || !name.trim() || table.has(name)) throw new Error("Each " + who + " must have a unique name");
    if (at !== undefined && !(at instanceof Spot) && !(Array.isArray(at) && at.length === 2 && at.every(Number.isFinite))) throw new Error(who + " at must be a pair of offsets or a position");
    if (mode === "add") dim(options.height, "boss height");
    else if (options.depth !== undefined) dim(options.depth, "cutout depth");
    const data = clean({ ...Object.fromEntries(Object.entries(more).filter(([k]) => !STYLE.includes(k))), ...(mode === "add" && { mode }), name, at: at instanceof Spot ? [0, 0] : at ?? [0, 0] });
    if (like) Object.assign(data, { play: like.play, room: like.room, turned: like.turned || undefined });
    const op = relate(piece, who, data, { face: spot, ...(at instanceof Spot && { center: at }), ...(like && { like: like.op }) }, { style: style(options), owner: piece }), tool = hold(op, piece);
    if (batch) batch.push(tool);
    else if (mode === "add") piece.union(tool);
    else piece.subtract(tool);
    const room = K.room(new K.Cell("space", { name }, { host: op }, { owner: piece }), { name });
    table.set(name, room);
    openings.set(piece, table);
    return room;
  };
  Spot.prototype.cutout = function (name, o) { return shape(this, name, o, "cut"); };
  Spot.prototype.recess = function (name, o) {
    if (!(o?.depth > 0)) throw new Error("recess needs a depth. Use cutout to go all the way through");
    return shape(this, name, o, "cut");
  };
  Spot.prototype.boss = function (name, o) { return shape(this, name, o, "add"); };
  Piece.prototype.opening = function (name) {
    const r = openings.get(this)?.get(name);
    if (!r) throw new Error(K.say(this) + " has no opening named " + name + (openings.has(this) ? ". Available: " + [...openings.get(this).keys()].join(", ") : ""));
    return r;
  };
  K.openingsOf = (p) => openings.get(p) ?? new Map();
  K.keepOpening = (p, name, room) => { const t = openings.get(p) ?? new Map(); t.set(name, room); openings.set(p, t); };
  const many = (spot, list, mode) => {
    const batch = [], rooms = list.map(([name, o]) => shape(spot, name, o, mode, batch));
    if (batch.length) spot.piece[mode === "add" ? "union" : "subtract"](batch);
    return K.pattern(rooms, { kind: "line", closed: false });
  };
  Spot.prototype.vents = function (o) {
    const { count, size, gap, name = "vent", ...opts } = o, step = dims(size, 2, "vent size")[0] + dim(gap, "vent gap");
    if (count > 2048) throw new Error("At most 2048 vents per row");
    return many(this, Array.from({ length: K.patternCount(count) }, (_, i) => [name + (i + 1), { ...opts, size, at: [(i - (count - 1) / 2) * step, 0] }]), "cut");
  };
  Spot.prototype.drill = function (at, o = {}) {
    const { name = "hole", counterbore, countersink, radius, depth, ...more } = o, list = at instanceof Spot || Array.isArray(at) && typeof at[0] === "number" ? [at] : [...at];
    dim(radius, "drill radius");
    if (counterbore) K.options(counterbore, ["radius", "depth"], "counterbore");
    const holes = many(this, list.map((x, i) => [list.length > 1 ? name + (i + 1) : name, { ...more, radius, depth, at: x }]), "cut");
    if (counterbore) many(this, list.map((x, i) => [(list.length > 1 ? name + (i + 1) : name) + " seat", { ...more, radius: dim(counterbore.radius, "counterbore radius"), depth: dim(counterbore.depth, "counterbore depth"), at: x }]), "cut");
    if (countersink) for (const x of list) {
      const r = dim(countersink, "countersink radius"), cone = API.cone("countersink", { radius, top: r, height: dim(r - radius, "countersink depth"), round: 0 });
      cone.place((me) => {
        const it = K.faceOf(this), n = K.faceNormal(it), q = x instanceof Spot ? x.find(it.piece).p : K.facePoint(it, x[0], x[1]);
        return Fr.then(it.piece.seen(me.parent ?? null), { m: Fr.basis(n, it.m[K.faceAxes(it)[1]]), t: V.add(q, V.mul(n, (radius - r) / 2 + 1e-5)), s: 1, flip: false });
      }, "sink a screw head");
      this.piece.subtract(cone);
    }
    return holes;
  };
  const reachOf = (spot, along) => {
    const it = K.faceOf(spot), d = K.WORDS[along], k = d ? K.faceAxes(it).findIndex((i) => Math.abs(V.dot(it.m[i], d)) > 0.7) : -1;
    if (k < 0) throw new Error("along must name a direction that lies in this face");
    return [k, K.glance(() => K.faceFrame(it)).size[k]];
  };
  const bar = (spot, name, o, mode) => {
    const { along = "right", width, length, inset = 0, at = 0, ...more } = o, [k, all] = reachOf(spot, along), long = length ?? all - 2 * inset, size = k ? [width, long] : [long, width];
    dim(width, mode === "add" ? "rib width" : "groove width");
    return shape(spot, name, { ...more, size, at: k ? [at, 0] : [0, at] }, mode);
  };
  Spot.prototype.groove = function (name, o) {
    if (!(o?.along instanceof K.Path) && !K.isContour(o?.along)) return bar(this, name, { ...o, depth: dim(o?.depth, "groove depth") }, "cut");
    const { along, width, depth } = o, piece = this.piece, h = dim(depth, "groove depth"), w = dim(width, "groove width");
    return piece.subtract(API.sweep(name, { path: along, profile: [[-w / 2, -h], [w / 2, -h], [w / 2, h], [-w / 2, h]], up: this.normal }));
  };
  Spot.prototype.rib = function (name, o) { return bar(this, name, { ...o, height: dim(o?.height, "rib height") }, "add"); };
  Spot.prototype.feet = function (o) {
    const { inset, radius, height, name = "foot", ...more } = o;
    return API.corners(this, { inset }).map((point) => API.cyl(name, { ...more, radius, height }).under(point));
  };
  K.law("lip", {
    fields: ["thick", "height", "inset"],
    solve({ thick, height, inset = 0 }, { face }, { space }) {
      const it = K.faceOf(face), unit = K.scaleOf(space), { f, s } = K.faceFrame(it, unit), n = K.faceNormal(it), [u, v] = K.faceAxes(it), x = V.cross(it.m[v], n), hand = Math.sign(V.dot(x, it.m[u])) || 1;
      const flat = it.outline.map(([a, b]) => [a * s * hand, b * s]), ring = (d) => (d ? K.contour(flat.map(([a, b]) => [a, b, 0])).offset(-d).points.map(([a, b]) => [a, b]) : flat);
      const g = it.piece ? { ...Fr.then(it.piece.seen(space), { ...f, m: [x, it.m[v], n] }), s: 1 } : { ...f, m: [x, it.m[v], n] };
      return { outline: ring(inset), hole: ring(inset + thick), f: { ...g, t: V.add(g.t, V.mul(g.m[2], height / 2)) } };
    },
    apply(p, op) {
      const { outline, hole } = op.value;
      K.reshape(p, { outline, holes: [hole], depth: op.data.height });
    },
    pose: (me, rough, op) => Fr.then(op.value.f, rough),
    tied: ["outline", "holes", "depth"],
    tell: () => ({}),
    measure: (p, { value: { f } }) => { const g = p.local(), e = V.len(V.sub(g.t, f.t)); return [{ what: "seat", expected: 0, actual: e, error: e, unit: "m" }]; },
  });
  Spot.prototype.lip = function (o) {
    const { thick, height, inset = 0, name = "lip", ...more } = o;
    if (!K.faceOf(this).flat) throw new Error("lip needs a flat face");
    const p = API.plate(name, { round: 0, ...more, outline: [[-1, -1], [1, -1], [1, 1], [-1, 1]], holes: [[[-0.5, -0.5], [0.5, -0.5], [0.5, 0.5], [-0.5, 0.5]]], depth: dim(height, "lip height") });
    relate(p, "lip", { thick: dim(thick, "lip thickness"), height, inset }, { face: this });
    return p;
  };
  K.Room.prototype.rim = function (name = "rim", o = {}) {
    const { section, radius, ...more } = typeof name === "string" ? o : name;
    return K.runAlong(typeof name === "string" ? name : "rim", { section, radius, ...more }, this.border);
  };
})();
