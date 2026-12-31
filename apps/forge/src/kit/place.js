"use strict";
(() => {
  const API = globalThis.__kit.api;
  const K = globalThis.__kit;
  const { V, Fr, X, Y, Z, WORDS, Piece, Spot } = K;
  const neg = (v) => V.mul(v, -1);
  const HOW = ["sink", "gap", "lean", "spin", "follow", "float", "through", "by"];
  const rest = (o) => Object.fromEntries(Object.entries(o).filter(([k]) => !HOW.includes(k)));
  const heightOf = (p, d) => p.sup(d) + p.sup(neg(d));
  const link = (a, b, o) => {
    if (o.gap > 0) a.afloat = true;
    a.meant(o);
    if (b) {
      K.links.push([a, b]);
      a.base = b;
    }
  };

  const pose = (piece, o, y, z, pivot, p, off, was) => {
    let m = Fr.basis(y, z);
    if (o.spin) m = Fr.basis(m[1], V.turn(m[2], m[1], o.spin));
    for (const [, d, v] of K.wordsOf(o.lean, K.say(piece) + " 的 lean")) {
      const to = Fr.app(Fr.basis(y, z), d);
      const k = V.cross(y, to);
      if (V.len(k) < 1e-6) throw new Error("lean 只能往左、右、前、后歪");
      m = m.map((c) => V.turn(c, V.norm(k), Number(v)));
    }
    if (was) m = [0, 1, 2].map((j) => m.reduce((s, c, k) => V.add(s, V.mul(c, was[k][j])), [0, 0, 0]));
    const f = { m, t: [0, 0, 0], s: piece.size, flip: piece.flip };
    return { ...f, t: V.sub(V.add(p, off), Fr.point(f, pivot)) };
  };

  const snug = (piece, a, f, pivot, d) => {
    const tall = heightOf(piece, d) * piece.size;
    if (!a.who || a.line) return a.line ? Math.min(a.r ?? 0, tall * 0.2) : 0;
    const [u, , w] = d === Y ? [X, Y, Z] : Fr.basis(d, Math.abs(d[1]) > 0.9 ? Z : Y), wide = [u, w].map((k) => heightOf(piece, k) / 2), out = (q, s) => V.add(V.mul(u, wide[0] * q[0] * s), V.mul(w, wide[1] * q[1] * s));
    let flat = 0;
    const base = (q) => {
      const from = V.add(V.add(pivot, out(q, 1)), V.mul(d, -0.5 * heightOf(piece, d) - 0.01));
      return [...from, ...d];
    };
    const ring = Array.from({ length: 8 }, (_, i) => [API.cosd(i * 45), API.sind(i * 45)]);
    const sizes = [0.9, 0.7, 0.45];
    const parts = K.parts(piece, Fr.ID).map((p) => ({ ...p, mat: undefined }));
    const hits = K.feel({ parts, blend: K.blendOf(piece), rays: sizes.flatMap((s) => ring.map((q) => base(V2(q, s)))) });
    for (const [i, s] of sizes.entries()) {
      const up = hits.slice(i * 8, i * 8 + 8).filter(Boolean).map((h) => V.dot(V.sub(h.slice(0, 3), pivot), d));
      if (up.length >= 6 && up.every((u) => u < heightOf(piece, d) * 0.03)) {
        flat = s;
        break;
      }
    }
    if (!flat) return tall * 0.06;
    const who = a.who, g = who.seen(a.space), n = a.n;
    const back = (p) => Fr.pointBack(g, p);
    const rays = ring.map((q) => {
      const p = Fr.point(f, V.add(pivot, out(q, flat)));
      return [...back(V.add(p, V.mul(n, tall))), ...V.norm(Fr.dirBack(g, neg(n)))];
    });
    const tp = K.parts(who, Fr.ID).map((p) => ({ ...p, mat: undefined }));
    const drops = K.feel(who.kind === "mesh" ? { ids: [K.source(who)], rays } : { parts: tp, blend: K.blendOf(who), rays }).map((h) => (h ? V.dot(V.sub(a.p, Fr.point(g, h.slice(0, 3))), n) : 0));
    const most = Math.max(0, ...drops);
    return most < tall * 0.002 ? 0 : Math.min(most, tall * 0.2);
  };
  const V2 = (q, s) => [q[0] * s, q[1] * s];

  const seat = (spot, o) => (piece) => {
    const space = piece.parent;
    const a = spot.find(space);
    a.space = space;
    if (spot.sky && !o.follow && !spot.turns.length && !Object.keys(spot.off).length) a.n = Y;
    const n = a.n, flatTop = (V.dot(n, Y) > 0.82 || a.line) && !o.follow;
    const y = flatTop && !(spot instanceof ContourPoint) ? Y : n;
    let z = flatTop || spot instanceof ContourPoint ? a.m[2] : V.flat(neg(Y), n);
    if (V.len(z) < 1e-3) z = a.m[2];
    const was = piece.laid && V.dot(piece.laid[1], y) > 0.9 ? piece.laid : undefined, up = was ? was[1] : Y;
    const pivot = K.grip(piece, o, () => piece.foot(up));
    const f = pose(piece, o, y, z, pivot, a.p, [0, 0, 0], was);
    const sink = typeof o.sink === "number" ? o.sink : o.sink ? K.amount(o.sink, heightOf(piece, up) * piece.size, K.say(piece) + " 的 sink") : o.gap || typeof o.by === "string" ? 0 : snug(piece, a, f, pivot, up);
    return { ...f, t: V.add(f.t, V.mul(n, (o.gap ?? 0) - sink)) };
  };
  const held = (p, w) => {
    if (w === "origin") return [0, 0, 0];
    if (w === "center") return p.mid;
    if (w === "bottom" || w === "top") return p.foot(w === "top" ? neg(Y) : Y);
    if (p.spots?.[w]) return p.spot(w).find(p).p;
    if (WORDS[w] || w === "tip" || w === "root") return p[w].find(p).p;
    throw new Error(K.say(p) + " 的 by 不认识 " + w + ":有 origin(自己的原点)、center、bottom、top、left、right、front、back、tip、root" + (p.spots ? "、" + Object.keys(p.spots).join("、") : ""));
  };
  K.grip = (piece, o, dflt) => (o.by === undefined ? dflt() : Array.isArray(o.by) ? o.by : typeof o.by === "string" ? held(piece, o.by) : K.spot(o.by, "mid0").find(piece).p);
  const sunk = (me, o, d) => (o.sink === undefined || o.sink === false ? 0 : K.amount(o.sink === true ? "6%" : o.sink, heightOf(me, d) * me.size, K.say(me) + " 的 sink"));
  const put = (me, x, o, by) => {
    if (!Array.isArray(x)) return me.pin(x, { by, ...o });
    const p = K.vec(x, K.say(me) + " 的位置");
    me.meant(o);
    return me.place((q) => pose(q, o, Y, Z, K.grip(q, o, () => (by === "center" ? q.mid : q.foot(Y))), p, [0, 0, 0]), "摆到别处");
  };
  const at = (x, dflt, o) => {
    const s = K.spot(x, dflt), more = rest(o);
    return Object.keys(more).length ? s.slide(more) : s;
  };

  Object.assign(Piece.prototype, {
    on(x, o = {}) {
      const s = at(x, "above", o);
      link(this, s.piece, o);
      return this.place(seat(s, o), "摆到别处");
    },
    under(x, o = {}) {
      const s = at(x, "bottom", o);
      link(this, s.piece, o);
      return this.place((me) => {
        const a = s.find(me.parent);
        return pose(me, o, Y, a.m[2], me.foot(neg(Y)), a.p, [0, (typeof o.sink === "number" ? o.sink : 0) - (o.gap ?? 0), 0]);
      }, "摆到别处");
    },
    hang(x, o = {}) {
      const s = at(x, "bottom", o);
      link(this, s.piece, { ...o, gap: 0 });
      this.hung = true;
      return this.place((me) => {
        const a = s.find(me.parent);
        const mid = me.mid;
        const top = K.grip(me, o, () => [mid[0], me.sup(Y), mid[2]]);
        const low = a.line ? a.r ?? 0 : 0;
        return pose(me, o, Y, a.m[2], top, a.p, [0, -(o.gap ?? 0) - low * 0.6 + (typeof o.sink === "number" ? o.sink : 0), 0]);
      }, "摆到别处");
    },
    against(x, o = {}) {
      const s = at(x, "front", o), hug = o.follow ?? (o.u !== undefined || o.v !== undefined);
      link(this, s.piece, o);
      return this.place((me) => {
        const a = s.find(me.parent), out = hug ? a.n : V.flat(a.n, Y);
        if (V.len(out) < 0.2) throw new Error(K.say(me) + " 要靠着的那一面是朝上或朝下的:平放用 on,吊着用 hang 或 under,要背面平贴上去写 follow: true");
        const mid = me.mid, z = V.norm(out), up = hug ? (a.t ?? K.tangent(a.n))[1] : Y;
        const pivot = K.grip(me, o, () => [mid[0], mid[1], -me.sup(neg(Z))]);
        return pose(me, { ...o, spin: undefined }, V.turn(up, z, o.spin ?? 0), z, pivot, a.p, V.mul(z, (o.gap ?? 0) - sunk(me, o, Z)));
      }, "摆到别处");
    },
    beside(x, word, o = {}) {
      const d = WORDS[word];
      if (!(x instanceof Piece)) throw new Error("beside 要靠着一个零件");
      if (!d || d[1]) throw new Error("beside 的第二个参数是 left、right、front 或 back");
      if (!o.gap) link(this, x, o);
      this.base = undefined;
      return this.place((me) => {
        const f = x.seen(me.parent), more = K.offset(rest(o), (a) => x.sup(a), K.say(me), d);
        const mine = { m: Fr.basis(Y, f.m[2]), t: [0, 0, 0], s: me.size, flip: me.flip };
        if (o.spin) mine.m = mine.m.map((c) => V.turn(c, Y, o.spin));
        const w = V.norm(Fr.dir(f, d)), foot = Fr.point(mine, me.foot(Y));
        const edge = V.dot(f.t, w) + f.s * x.sup(Fr.dirBack(f, w)), own = me.size * me.sup(Fr.dirBack(mine, neg(w)));
        const c = Fr.point(f, x.mid), low = V.dot(f.t, Y) - f.s * x.sup(Fr.dirBack(f, neg(Y)));
        let t = V.add(V.flat(V.sub(c, foot), Y), V.mul(Y, low - foot[1]));
        t = V.add(V.flat(t, w), V.mul(w, edge + own + (o.gap ?? 0)));
        return { ...mine, t: V.add(t, V.mul(Fr.dir(f, more), f.s)) };
      }, "摆到别处");
    },
    inside(x, o = {}) {
      if (!(x instanceof Piece)) throw new Error("inside 要放进一个零件里");
      link(this, x, o);
      return this.place((me) => {
        const f = x.seen(me.parent);
        const p = Fr.point(f, V.add(x.mid, K.offset(rest(o), (a) => x.sup(a), K.say(me))));
        return pose(me, o, Y, f.m[2], me.mid, p, [0, 0, 0]);
      }, "摆到别处");
    },
    at(p, o = {}) {
      return put(this, p, o, "bottom");
    },
    center(p, o = {}) {
      return put(this, p, o, "center");
    },
    shift(o) {
      this.open("挪");
      const v = K.offset(o, () => 0, K.say(this) + " 的 shift");
      K.touch(this.parent);
      this.nudges.push((f) => ({ ...f, t: V.add(f.t, v) }));
      return this;
    },
    lay(to, spin = 0) {
      const d = Array.isArray(to) ? V.norm(to) : WORDS[to];
      if (!d) throw new Error("lay 要一个方向:零件的上端倒向 left、right、front、back、down,或者 [x, y, z]");
      if (this.how || this.parent) throw new Error(K.say(this) + " 已经摆好了:lay 要写在 on、hang 这些前面");
      const m = Fr.basis(d, Math.abs(d[1]) > 0.9 ? Z : [0, -1, 0]);
      this.how = (_, f) => ({ ...f, m: spin ? Fr.basis(d, V.turn(m[2], d, spin)) : m });
      const g = K.make(this.name, "group", { blend: 0 }, {}).adopt([this], "lay");
      g.shell = true;
      g.laid = m;
      return g;
    },
    pin(x, o = {}) {
      const s = at(x, "mid0", o);
      link(this, s.piece, o);
      return this.place((me) => {
        const a = s.find(me.parent);
        const own = K.grip(me, o, () => me.mid);
        return pose(me, o, Y, a.m[2], own, a.p, V.mul(a.n, (o.gap ?? 0) - sunk(me, o, Y)));
      }, "摆到别处");
    },
    melt(blend) {
      K.touch(this);
      this.soft = blend;
      return this;
    },
  });

  Object.assign(K, { tie: link, posed: pose });
  K.hooks = (p, spots) => {
    if (spots) p.spots = { ...p.spots, ...Object.fromEntries(Object.entries(spots).map(([k, x]) => [k, Array.isArray(x) ? new Inner(p, K.spot(x).p) : K.spot(x, "above")])) };
    return p;
  };
  class Inner extends Spot {
    constructor(piece, at) {
      super(piece, Y, { at });
    }
    slide(o) {
      return new Inner(this.piece, V.add(this.at, K.offset(o, () => 0, "这个挂点", Y)));
    }
    find(space) {
      const f = this.piece.seen(space);
      return { p: Fr.point(f, this.at), n: V.norm(Fr.dir(f, Y)), m: [Fr.dir(f, X), Fr.dir(f, Y), Fr.dir(f, Z)], who: null };
    }
  }
  API.ground = Object.freeze({ toString: () => "ground" });
  const groupSlots = new WeakMap();
  K.groupSlot = (child) => groupSlots.get(child);
  API.group = (name, list, o = {}) => {
    if (typeof name !== "string") throw new Error("group 的第一个参数是名字:group(\"hat\", [brim, crown])");
    const { spots, slots, ...opts } = o, p = K.make(name, "group", {}, opts).adopt(list, "group");
    if (!p.kids.length) throw new Error("group(\"" + name + "\") 里一个零件也没有");
    if (slots !== undefined) {
      if (!slots || typeof slots !== "object" || !(K.record(slots) || Object.getPrototypeOf(slots) === null))
        throw new Error("group 的 slots 要写成 { handle: pull }");
      const names = new Map();
      for (const [key, child] of Object.entries(slots)) {
        if (!key.trim()) throw new Error("group 的槽位名不能为空");
        if (!(child instanceof Piece) || child.parent !== p || !p.kids.includes(child))
          throw new Error("group 的 slots." + key + " 要用本组的直属零件");
        if (names.has(child)) throw new Error("group 的同一零件不能同时标注 " + names.get(child) + " 和 " + key);
        names.set(child, key);
      }
      for (const [child, key] of names) groupSlots.set(child, { name: key, kids: p.kids });
    }
    return K.hooks(p, spots);
  };
  API.both = (fn) => {
    const one = (side) => {
      const r = fn(side, side === "left" ? 1 : -1);
      return Array.isArray(r) ? API.group("pair", r) : r;
    };
    return K.made("both", { left: one("left"), right: one("right"), each: true });
  };
  const pct = (x) => (typeof x === "number" ? x : parseFloat(x));
  const scaled = (r, k) => (typeof r === "number" ? r * k : pct(r) * k + "%");
  API.corners = (inset, fn) => K.made("corners", [["left", "front"], ["right", "front"], ["right", "back"], ["left", "back"]].map(([a, b], i) => fn(Array.isArray(inset) ? { [a]: inset[0], [b]: inset[1] } : { [a]: inset, [b]: inset }, i, a, b)));
  const spread = (title, own, o, fn, old) => {
    if (typeof o === "number") K.renamed(title, null, old, "(at, i) => …");
    if (typeof fn !== "function" || !o || typeof o !== "object") throw new Error(title + " 写成 " + title + "(" + K.lit(old) + ", (at, i) => 零件)");
    const odd = Object.keys(o).find((k) => !own.includes(k));
    if (odd) throw new Error(title + " 不认识 " + odd + ":有 " + own.join("、"));
    if (!(Number.isInteger(o.count) && o.count >= 0)) throw new Error(title + " 的 count 要一个整数(放几个)");
    return o;
  };
  API.around = (o, fn, f3, o4) => {
    const { count: n, radius: r = 0, from = 0, span = 360 } = spread("around", ["count", "radius", "from", "span"], o, fn, { count: typeof o === "number" ? o : 6, radius: typeof o === "number" ? fn : 0.3, ...o4 });
    return K.made("around", Array.from({ length: n }, (_, i) => {
      const a = from + span * i / (span < 360 ? Math.max(1, n - 1) : n);
      return fn({ left: scaled(r, API.sind(a)), front: scaled(r, API.cosd(a)), spin: a }, i, a);
    }));
  };
  class ContourPoint extends Spot {
    constructor(p, n, z) {
      super(null, n);
      this.p = p;
      this.m = Fr.basis(n, z);
    }
    find() {
      return { p: this.p, n: this.m[1], m: this.m, who: null };
    }
    slide(o) {
      const off = K.offset(o, () => 0, "轮廓排布点");
      return new ContourPoint(V.add(this.p, Fr.app(this.m, off)), this.m[1], this.m[2]);
    }
    turn() {
      throw new Error("轮廓排布点没有表面,请用 on 的 spin 调整朝向");
    }
  }
  class RowPoint extends Spot {
    constructor(a, b, t) {
      super(a.piece === b.piece ? a.piece : null, Y);
      Object.assign(this, { a, b, t });
    }
    find(space) {
      const a = this.a.find(space), b = this.b.find(space);
      return { p: V.mix(a.p, b.p, this.t), n: Y, m: Fr.ID.m, who: null };
    }
    slide() {
      throw new Error("row 的线段内点只用于定位:请先移动两端挂点");
    }
    turn() {
      throw new Error("row 的线段内点没有表面,不能 turn");
    }
  }
  const rowPath = (x, label) => {
    const who = "row 的 between " + label;
    if (x instanceof Piece) {
      let p = x;
      while (p.shell) p = p.kids[0];
      p = K.core(p);
      if (K.warped(x) || (!p.path && p.kind !== "cylinder")) throw new Error(who + " 要能用 along 的长条零件");
      return (t) => x.along(t);
    }
    if (!Array.isArray(x) || x.length !== 2 || x[0] === undefined || x[1] === undefined) throw new Error(who + " 要 [起点, 终点] 或能用 along 的长条零件");
    const [a, b] = x.map((q) => K.spot(Array.isArray(q) ? K.vec(q, who) : q, "mid0"));
    return (t) => t === 0 ? a : t === 1 ? b : new RowPoint(a, b, t);
  };
  API.row = (o, fn, f3, o4) => {
    if (o && typeof o === "object" && "between" in o) {
      if (typeof fn !== "function") throw new Error("row 的 between 要配 (from, i, to) => 零件");
      const { count: n, between, ends = false } = spread("row", ["count", "between", "ends", "start"], o, fn);
      if (!Array.isArray(between) || between.length !== 2) throw new Error("row 的 between 要 [起点路径, 终点路径]");
      if (typeof ends !== "boolean") throw new Error("row 的 ends 要 true 或 false");
      const a = K.isContour(between[0]), b = K.isContour(between[1]);
      if (a !== b) throw new Error("row 的 between 不能混用闭合轮廓和开放路径:请传两个 Contour 或两条开放路径");
      if (a) {
        if (ends) throw new Error("row 的闭合轮廓没有端点,不能用 ends: true");
        const { start = 0 } = o;
        if (!Number.isFinite(start) || start < 0 || start > 1) throw new Error("row 的 start 要在 0 到 1 之间");
        if (!n) return K.made("row", []);
        const from = between[0].sample({ count: n, start }), to = between[1].sample({ count: n, start });
        return K.made("row", from.map((point, i) => fn(point, i, to[i])));
      }
      if ("start" in o) throw new Error("row 的 start 只用于两个闭合轮廓之间的采样");
      const start = rowPath(between[0], "起点路径"), end = rowPath(between[1], "终点路径");
      return K.made("row", Array.from({ length: n }, (_, i) => {
        const t = n === 1 ? 0.5 : ends ? i / (n - 1) : (i + 1) / (n + 1);
        return fn(start(t), i, end(t));
      }));
    }
    if (K.isContour(o?.along)) {
      if (typeof fn !== "function") throw new Error("row 的轮廓排布要配 (at, i) => 零件");
      const { along, face = "tangent", ...sampling } = o;
      if (!["tangent", "out", "in"].includes(face)) throw new Error("row 的 face 要 tangent、out 或 in");
      const points = K.sampleContour(along, sampling, (p, n, t) =>
        new ContourPoint(p, n, face === "tangent" ? t : face === "out" ? V.cross(t, n) : V.cross(n, t)));
      return K.made("row", points.map((point, i) => fn(point, i)));
    }
    const { count: n, gap, along = "left" } = spread("row", ["count", "gap", "along"], o, fn, { count: typeof o === "number" ? o : 4, gap: typeof o === "number" ? fn : 0.5, ...o4 });
    if (!Number.isFinite(gap)) throw new Error("row 的 gap 是相邻两个的中心距(米)");
    return K.made("row", Array.from({ length: n }, (_, i) => fn({ [along]: (i - (n - 1) / 2) * gap }, i)));
  };
  API.scatter = (o, fn, o3) => {
    const { count: n, seed = 1, radius = "85%", apart = 0.8 / Math.sqrt(o?.count), square } = spread("scatter", ["count", "seed", "radius", "apart", "square"], o, fn, { count: typeof o === "number" ? o : 20, seed: 1, ...o3 });
    const out = [], r = pct(radius) / 100;
    for (let i = 0, k = 0; out.length < n && i < n * 60; i++) {
      const a = API.rand(seed * 7919 + k++) * 2 - 1, b = API.rand(seed * 7919 + k++) * 2 - 1;
      if (!square && a * a + b * b > 1 || out.some((q) => (q[0] - a) ** 2 + (q[1] - b) ** 2 < apart * apart)) continue;
      out.push([a, b]);
    }
    return K.made("scatter", out.map(([a, b], i) => fn({ left: a * r * 100 + "%", front: b * r * 100 + "%", spin: API.rand(seed * 104729 + i) * 360 }, i)));
  };
})();
