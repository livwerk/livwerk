"use strict";
(() => {
  const { Fr, V, Piece, Spot, Anchor, dim, relate } = K;
  const info = new WeakMap(), member = new WeakMap();
  (K.keyed ??= []).push(member);
  const countOf = K.patternCount = (n) => {
    if (!Number.isInteger(n) || n < 1 || n > 100000) throw new Error("Pattern count must be an integer from 1 to 100000");
    return n;
  };
  K.law("edge", { plain: true });
  K.memberOf = (p) => member.get(p);
  K.joinPattern = (p, at) => member.set(p, at);
  const link = (p, a, b, data) => {
    if (p instanceof Piece) relate(p, "edge", data, { ends: [a, b].filter((x) => x instanceof Piece || x instanceof Spot) });
    return p;
  };
  const many = (fn, who) => {
    if (typeof fn !== "function") throw new Error(who + " expects a callback");
    return fn;
  };
  const anchored = (l, who) => {
    if (!l.length || !l.every((x) => x instanceof Anchor)) throw new Error(who + " needs a pattern of positions, before map creates parts");
    const owner = K.cellOf(l[0]).owner;
    if (l.some((x) => K.cellOf(x).owner !== owner)) throw new Error(who + " needs positions on one part");
    return owner;
  };
  class Pattern extends Array {
    static get [Symbol.species]() { return Array; }
    get kind() { return info.get(this).kind; }
    get closed() { return info.get(this).closed; }
    get first() { return this[0]; }
    get last() { return this[this.length - 1]; }
    map(fn, self) {
      const all = this, out = Array.prototype.map.call(this, (a, i) => {
        const item = fn.call(self, a, i, all), at = a instanceof Anchor ? K.cellOf(a) : undefined;
        for (const p of item instanceof Piece ? [item] : []) if (at) member.set(p, { cell: at, index: a.index, count: all.length });
        return item;
      });
      const next = pattern(out, { ...info.get(this) });
      return out.length && out.every((x) => x === undefined) ? K.made("map", next) : next;
    }
    pick(list) {
      const { at, sides, ...rest } = info.get(this);
      return pattern(list.map((i) => this[i]), { ...rest, at: at && list.map((i) => at[i]) });
    }
    filter(fn, self) { return this.pick(Array.from(this.keys()).filter((i) => fn.call(self, this[i], i, this))); }
    slice(a, b) { const l = Array.from(this.keys()).slice(a, b), next = this.pick(l); if (l.length < this.length) info.get(next).closed = false; return next; }
    reverse() { return this.pick(Array.from(this.keys()).reverse()); }
    rotate(n = 1) { const l = Array.from(this.keys()), k = ((n % l.length) + l.length) % l.length; return this.pick([...l.slice(k), ...l.slice(0, k)]); }
    alternate(...fns) {
      if (Number.isInteger(fns[0]) && fns.length === 1) return Array.from({ length: countOf(fns[0]) }, (_, k) => this.filter((_, i) => i % fns[0] === k));
      fns.forEach((fn) => many(fn, "alternate"));
      if (fns.length < 2) throw new Error("alternate expects a count, or two or more callbacks to take turns");
      return this.map((x, i, all) => fns[i % fns.length](x, i, all));
    }
    edges(o, fn) {
      const go = many(fn ?? o, "edges"), { sides = [], closed, at } = info.get(this), skip = fn && o?.except != null ? [].concat(o.except) : [];
      if (skip.some((x) => !sides.includes(x) && !Number.isInteger(x))) throw new Error("Unknown edge in except");
      const ties = at ? this.links() : Array.from({ length: closed && this.length > 2 ? this.length : this.length - 1 }, (_, i) => [i, (i + 1) % this.length]);
      const out = ties.flatMap(([a, b], i) => (skip.includes(sides[i] ?? i) || skip.includes(i) ? [] : [link(go(this[a], this[b], i, sides[i]), this[a], this[b], { closed, index: i, count: this.length, side: sides[i] })]));
      return pattern(out, { kind: "edges", closed: closed && !skip.length });
    }
    links() {
      const { at } = info.get(this), key = (r, c) => r + "," + c, where = new Map(at.map(([r, c], i) => [key(r, c), i]));
      return at.flatMap(([r, c], i) => [key(r, c + 1), key(r + 1, c)].filter((k) => where.has(k)).map((k) => [i, where.get(k)]));
    }
    neighbors(i) {
      const { at, closed } = info.get(this), n = this.length;
      if (at) return this.links().filter((l) => l.includes(i)).map(([a, b]) => this[a === i ? b : a]);
      return [...new Set([i - 1, i + 1].map((k) => (closed ? (k + n) % n : k)))].filter((k) => k >= 0 && k < n && k !== i).map((k) => this[k]);
    }
    opposite(i) {
      const n = this.length;
      if (!this.closed || n % 2) throw new Error("opposite needs a closed pattern with an even count");
      return this[(i + n / 2) % n];
    }
    get rows() { return lines(this, 0); }
    get columns() { return lines(this, 1); }
    get boundary() {
      const { at, closed } = info.get(this);
      if (!at) return closed ? this.pick([...this.keys()]) : this.pick(this.length > 1 ? [0, this.length - 1] : [...this.keys()]);
      const [r, c] = [0, 1].map((k) => [Math.min(...at.map((x) => x[k])), Math.max(...at.map((x) => x[k]))]);
      return this.filter((_, i) => r.includes(at[i][0]) || c.includes(at[i][1]));
    }
    pairs(fn) { return API.pairs(this, fn); }
    loop(o, fn) { return API.loop(this, o, fn); }
    transform(o) {
      K.options(o, ["shift", "spin", "scale"], "transform");
      const owner = anchored(this, "transform");
      return placed("moved", { shift: o.shift, spin: o.spin ?? 0, scale: o.scale ?? 1 }, { from: [...this] }, owner, info.get(this));
    }
    mirror(across = "left") {
      if (!["left", "right", "front", "back", "top", "bottom"].includes(across)) throw new Error("mirror expects left, front or top: the direction to reflect");
      const n = this.length, { kind } = info.get(this), twins = Array.from({ length: n }, (_, i) => [i, n + i]);
      if (this.every((x) => x instanceof Piece)) return pattern([...this, ...Array.from(this, (p) => K.reflected(p, across))], { kind: "mirror", closed: false, twins });
      const owner = anchored(this, "mirror"), far = placed("mirrored", { across }, { from: [...this] }, owner, { kind, closed: false });
      return pattern([...this, ...far], { kind: "mirror", closed: false, twins });
    }
    project(target, along = "down") {
      const owner = target instanceof Piece ? target : target instanceof Spot ? target.piece : null, d = K.WORDS[along] ?? along;
      anchored(this, "project");
      if (!owner || !Array.isArray(d)) throw new Error("project(part, \"down\") casts these positions onto a part along a direction");
      return placed("projected", { along: V.norm(d) }, { from: [...this], target: owner }, owner, info.get(this));
    }
    get twins() { return (info.get(this).twins ?? []).map(([a, b]) => [this[a], this[b]]); }
    cross(other, fn) {
      if (!Array.isArray(other) || !other.length) throw new Error("cross expects another pattern");
      const at = [...this.keys()].flatMap((r) => Array.from(other, (_, c) => [r, c]));
      if (fn) return pattern(at.map(([r, c]) => many(fn, "cross")(this[r], other[c], r, c)), { kind: "grid", closed: false, at });
      const owner = anchored(this, "cross");
      anchored(other, "cross");
      return placed("crossed", {}, { a: [...this], b: [...other] }, owner, { kind: "grid", closed: false, at });
    }
    set(change) {
      const cell = this.length && K.cellOf(this[0]);
      if (!cell || this.some((x) => !(x instanceof Anchor))) throw new Error("set edits a pattern of positions, e.g. mounts.set({ radius: \"70%\" })");
      K.reviseCell(cell, change);
      return this;
    }
  }
  const lines = (p, k) => {
    const { at } = info.get(p);
    if (!at) throw new Error("This pattern has no rows and columns");
    return [...new Set(at.map((x) => x[k]))].sort((a, b) => a - b).map((n) => { const next = p.filter((_, i) => at[i][k] === n); Object.assign(info.get(next), { at: undefined, kind: "line" }); return next; });
  };
  const pattern = K.pattern = (list, how) => {
    const p = new Pattern();
    for (const x of list) p.push(x);
    info.set(p, how);
    for (const [i, s] of (how.sides ?? []).entries()) Object.defineProperty(p, s, { get: () => [p[i], p[(i + 1) % p.length]] });
    return p;
  };
  K.Pattern = Pattern;
  const placed = K.placedPattern = (kind, data, refs, owner, how) => {
    const cell = new K.Cell(kind, data, refs, { owner });
    return pattern(cell.value.items.map((_, i) => new Anchor(cell, i)), { ...how, kind: how?.kind ?? kind });
  };
  const listed = (l, who) => {
    if (!Array.isArray(l)) throw new Error(who + " expects an array and a callback");
    return pattern(l, { kind: "line", closed: false });
  };
  API.pairs = (list, fn) => listed(list, "pairs").edges(fn);
  API.cycle = (list, fn) => { const l = listed(list, "cycle"); info.get(l).closed = true; return l.edges(fn); };
  API.loop = (list, o, fn) => {
    if (typeof o === "function") return API.cycle(list, o);
    const t = o?.along;
    if (!(Number.isFinite(t) && t >= 0 && t <= 1)) throw new Error("loop along must be between 0 and 1");
    return API.cycle(list, (a, b, i) => fn(a.along(t), b.along(t), i));
  };

  const mount = (face, unit) => {
    const it = K.faceOf(face), { s, size, mid } = K.faceFrame(it, unit), [u, v] = K.faceAxes(it), lift = it.piece ?? null;
    return { it, size, mid, owner: lift, make: (x, y, from = [0, 0]) => ({ ...K.onFace(it, x / s, y / s), radial: V.norm(V.add(V.mul(it.m[u], x - from[0]), V.mul(it.m[v], y - from[1])), it.m[v]) }) };
  };
  K.law("ring", { fields: ["radius", "from", "span"], fixed: { count: "the number of positions" }, solve({ count, radius, from, span }, { face }, { unit }) {
    const { it, size, make } = mount(face, unit), r = dim(K.amount(radius, Math.min(...size) / 2, "ring"), "ring radius", true), closed = Math.abs(span) === 360;
    if (!Number.isFinite(from) || !Number.isFinite(span) || !span || Math.abs(span) > 360) throw new Error("Invalid ring angle or span");
    return { normal: K.faceNormal(it), items: Array.from({ length: count }, (_, i) => { const a = from + span * i / (closed ? count : Math.max(1, count - 1)); return make(r * API.sind(a), r * API.cosd(a)); }) };
  } });
  API.ring = (face, o) => {
    K.options(o, ["count", "radius", "from", "span"], "ring");
    const { count, radius = "100%", from = 0, span = 360 } = o;
    return placed("ring", { count: countOf(count), radius, from, span }, { face }, K.faceOf(face).piece, { kind: "ring", closed: Math.abs(span) === 360 });
  };
  K.law("corners-of", { fields: ["inset"], as: "corners", solve({ inset }, { face }, { unit }) {
    const { it, size, mid, make } = mount(face, unit), [x, y] = Array.isArray(inset) ? inset : [inset, inset], k = it.disc ? Math.SQRT1_2 : 1;
    const a = size[0] / 2 * k - dim(x, "inset", true), b = size[1] / 2 * k - dim(y, "inset", true);
    if (!(a > 0 && b > 0)) throw new Error("Corner inset exceeds half the surface size");
    return { items: [[a, b], [-a, b], [-a, -b], [a, -b]].map(([x, y]) => make(mid[0] + x, mid[1] + y, mid)) };
  } });
  const corners = (face, o = {}) => {
    K.options(o, ["inset"], "corners");
    const it = K.faceOf(face), [u, v] = K.faceAxes(it), box = K.facesOfBox;
    return placed("corners-of", { inset: o.inset ?? 0 }, { face }, it.piece, { kind: "corners", closed: true, sides: [box[v], box[u + 3], box[v + 3], box[u]] });
  };
  const gridLines = (width, height, { rows, columns, gap = 0 }) => {
    dim(gap, "grid gap", true);
    const w = dim((width - gap * (columns - 1)) / columns, "cell width"), h = dim((height - gap * (rows - 1)) / rows, "cell height");
    const x = (i) => (columns - 1 - 2 * i) * (w + gap) / 2, y = (i) => (rows - 1 - 2 * i) * (h + gap) / 2, cells = [], vertical = [], horizontal = [];
    for (let j = 0; j < rows; j++) for (let i = 0; i < columns; i++) cells.push([x(i), y(j), w, h]);
    if (gap > 0) {
      for (let i = 1; i < columns; i++) vertical.push([x(i - 0.5), 0, gap, height]);
      for (let j = 1; j < rows; j++) for (let i = 0; i < columns; i++) horizontal.push([x(i), y(j - 0.5), w, gap]);
    }
    return { cells, vertical, horizontal };
  };
  K.law("grid", { fields: ["gap", "depth"], fixed: { rows: "the number of cells", columns: "the number of cells" }, solve(o, { face, from }, { of, unit }) {
    if (from) {
      const v = of(from), l = gridLines(v.size[0], v.size[1], o), part = ([x, y, w, h]) => ({ f: { ...v.f, t: Fr.point(v.f, [x, y, 0]) }, size: [w, h, v.size[2]], axis: 2, normal: v.normal });
      return Object.fromEntries(Object.entries(l).map(([k, c]) => [k, c.map(part)]));
    }
    const { it, size, mid, make } = mount(face, unit), { f } = K.faceFrame(it, unit), [u, v] = K.faceAxes(it), l = gridLines(size[0], size[1], o);
    const part = ([x, y, w, h]) => {
      const at = [0, 0, 0], span = [0, 0, 0], normal = [0, 0, 0];
      normal[it.axis] = it.sign;
      at[it.axis] = it.sign * o.depth / 2; at[u] = mid[0] + x; at[v] = mid[1] + y;
      span[it.axis] = o.depth; span[u] = w; span[v] = h;
      return { f: { ...f, t: Fr.point(f, at) }, size: span, axis: it.axis, normal };
    };
    return { ...Object.fromEntries(Object.entries(l).map(([k, c]) => [k, c.map(part)])), items: l.cells.map(([x, y]) => make(mid[0] + x, mid[1] + y, mid)) };
  } });
  const grid = (cell, { rows, columns }, meta, anchors) => {
    const at = Array.from({ length: rows * columns }, (_, i) => [Math.floor(i / columns), i % columns]), { owner } = cell;
    const rooms = (list, how) => pattern(cell.value[list].map((_, index) => K.room(new K.Cell("cell", { index, list }, { from: cell }, { owner }), meta)), how);
    const cells = rooms("cells", { kind: "grid", closed: false, at }), line = { kind: "line", closed: false };
    return { cells, rows: cells.rows, columns: cells.columns, boundary: cells.boundary, vertical: rooms("vertical", line), horizontal: rooms("horizontal", line), ...(anchors && { anchors: pattern(cells.map((_, i) => new Anchor(cell, i)), { kind: "grid", closed: false, at }) }) };
  };
  const gridded = (o, who) => {
    K.options(o, ["rows", "columns", "gap", "depth"], who);
    countOf(countOf(o.rows) * countOf(o.columns));
    return { rows: o.rows, columns: o.columns, gap: o.gap ?? 0 };
  };
  K.gridRooms = (r, o) => grid(K.roomAfter(r, "grid", gridded(o, "grid")), o, { name: r.name });
  API.gridOn = (face, o) => grid(new K.Cell("grid", { ...gridded(o, "gridOn"), depth: dim(o.depth ?? 0.01, "grid depth") }, { face }, { owner: K.faceOf(face).piece }), o, {}, true);

  const itemOf = (x, unit, space) => {
    const it = K.cellOf(x).at(unit, space).items[x.index], { owner } = K.cellOf(x);
    return { ...it, p: V.add(it.p, V.mul(x.off3, owner ? unit / K.scaleOf(owner) : 1)) };
  };
  const middle = (l) => V.mul(l.reduce((s, it) => V.add(s, it.p), [0, 0, 0]), 1 / l.length);
  K.law("moved", { loose: true, fields: ["shift", "spin", "scale"], solve({ shift, spin, scale }, { from }, { unit, cell, space }) {
    const l = from.map((x) => itemOf(x, unit, space)), c = middle(l), k = cell.owner ? unit / K.scaleOf(cell.owner) : 1, off = V.mul(K.offset(shift, () => 0, "transform", l[0].n), k);
    const turn = (v, n) => V.turn(v, n, spin);
    return { items: l.map((it) => ({ ...it, p: V.add(V.add(c, V.mul(turn(V.sub(it.p, c), l[0].n), scale)), off), n: turn(it.n, l[0].n), radial: it.radial && turn(it.radial, l[0].n) })) };
  } });
  K.law("mirrored", { loose: true, solve({ across }, { from }, { unit, cell, space }) {
    const d = K.WORDS[across], mid = cell.owner ? cell.owner.mid : [0, 0, 0], flip = (v) => V.sub(v, V.mul(d, 2 * V.dot(v, d)));
    return { items: from.map((x) => { const it = itemOf(x, unit, space); return { ...it, p: V.add(mid, flip(V.sub(it.p, mid))), n: flip(it.n), radial: it.radial && flip(it.radial) }; }) };
  } });
  K.law("projected", { fields: ["along"], solve({ along }, { from, target }, { unit, space }) {
    const from2 = from.map((x) => { const { p } = x.find(space); return [...p, ...V.norm(Fr.dirBack(target.seen(null), along))]; }), hits = K.castOn(target, from2);
    if (hits.some((h) => !h)) throw new Error("project: " + hits.filter((h) => !h).length + " of " + hits.length + " positions miss " + K.say(target));
    return { items: hits.map((h) => ({ p: h.p, n: V.norm(h.n) })), unit };
  } });
  K.law("crossed", { loose: true, solve: (_, { a, b }, { unit, space }) => {
    const [l, r] = [a, b].map((q) => q.map((x) => itemOf(x, unit, space))), c = middle(r);
    return { items: l.flatMap((it) => r.map((q) => ({ ...it, p: V.add(it.p, V.sub(q.p, c)) }))) };
  } });
  K.law("line", { loose: true, fields: ["inset"], fixed: { count: "the number of positions" }, solve({ along, count, ends, inset = 0 }, { face, a, b }, { unit, space }) {
    const t = (i) => (count === 1 ? 0.5 : ends ? i / (count - 1) : (i + 1) / (count + 1));
    if (!face) {
      const [p, q] = [a, b].map((x) => K.spot(x, "mid0").find(space));
      return { items: Array.from({ length: count }, (_, i) => ({ p: V.mix(p.p, q.p, t(i)), n: V.norm(V.mix(p.n, q.n, t(i))) })) };
    }
    const { it, size, mid, make } = mount(face, unit), d = K.WORDS[along], axes = K.faceAxes(it), k = axes.findIndex((i) => Math.abs(V.dot(it.m[i], d)) > 0.7);
    if (k < 0) throw new Error("line along must lie in the face");
    const way = Math.sign(V.dot(it.m[axes[k]], d)), long = dim(size[k] - 2 * inset, "line length");
    return { items: Array.from({ length: count }, (_, i) => { const at = [...mid]; at[k] += way * long * (t(i) - 0.5); return make(at[0], at[1], mid); }) };
  } });
  API.line = (a, b, o) => {
    const face = o === undefined, set = face ? b : o, { owner } = face ? { owner: K.faceOf(a).piece } : { owner: undefined };
    K.options(set, ["count", "spacing", "ends", "along", "inset"], "line");
    const { spacing, ends = true, along = "right", inset } = set;
    if ((set.count === undefined) === (spacing === undefined)) throw new Error("line needs either count or spacing");
    const span = face ? (() => { const it = K.faceOf(a), i = K.faceAxes(it).findIndex((k) => Math.abs(V.dot(it.m[k], K.WORDS[along])) > 0.7); return K.faceFrame(it).size[Math.max(0, i)] - 2 * (inset ?? 0); })() : K.glance(() => V.len(V.sub(K.spot(a, "mid0").find(null).p, K.spot(b, "mid0").find(null).p)));
    const count = countOf(set.count ?? Math.max(1, Math.round(span / dim(spacing, "spacing")) + (ends ? 1 : -1)));
    return placed("line", { along: face ? along : undefined, count, ends, inset }, face ? { face: a } : { a, b }, owner, { kind: "line", closed: false });
  };
  K.constructors.push(() => {
    const was = { corners: API.corners, around: API.around, row: API.row, scatter: API.scatter, along: API.along };
    const kept = (l, how) => { const p = pattern(l, how), d = Object.getOwnPropertyDescriptor(l, "none"); return d ? Object.defineProperty(p, "none", d) : p; };
    API.corners = (a, ...args) => (K.isPlace(a) ? corners(a, ...args) : kept(was.corners(a, ...args), { kind: "corners", closed: true, sides: ["front", "right", "back", "left"] }));
    API.around = (a, ...args) => (K.isPlace(a) ? API.ring(a, args[0]).map(args[1]) : kept(was.around(a, ...args), { kind: "ring", closed: Math.abs(a?.span ?? 360) === 360 }));
    API.row = (...args) => kept(was.row(...args), { kind: "line", closed: !!args[0]?.along && K.isContour(args[0].along) });
    API.along = (...args) => kept(was.along(...args), { kind: "line", closed: args[1]?.path === "ring" });
    API.scatter = (...args) => kept(was.scatter(...args), { kind: "free", closed: false });
  });
  K.isPlace = (x) => x instanceof Spot;
})();
