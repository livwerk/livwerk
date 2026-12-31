"use strict";
(() => {
  const API = globalThis.__kit.api;
  const K = globalThis.__kit;
  const { V, Fr, X, Y, Z, WORDS, Piece, Spot } = K;
  const plain = (x) => !!x && K.record(x);
  const args = (l, dflt) => (typeof l[0] === "string" ? l : [dflt, ...l]);
  const own = (name, o, make, how, single) => Object.assign(new Piece(name, "mesh", { id: K.fresh("_" + make.slice(5)) }, o), { own: true, redo: [make, how, ...(single ? [true] : [])], asis: true });
  const point = (p, who) => {
    const v = p?.point ?? p;
    if (Array.isArray(v) && v.length === 3 && v.every(Number.isFinite)) return v;
    throw new Error(who + " 要一个点 [x, y, z],不是 " + K.lit(p));
  };

  const CUT = ["at", "section", "turn", "scale", "facing", "point"];
  API.loft = (...l) => {
    const [name, cuts, o = {}] = args(l, "loft");
    K.allowed("loft", name, o, ["curve", "loop", "caps", "up"]);
    if (!Array.isArray(cuts) || cuts.length < 2 || !cuts.every(plain)) throw new Error("loft 写成 loft(\"名\", [{ at: [x, y, z], section: 一圈点 | 半径 }, …]),至少两个截面");
    const sections = cuts.map((c, i) => {
      const who = "loft “" + name + "” 第 " + (i + 1) + " 个截面", odd = Object.keys(c).find((k) => !CUT.includes(k));
      if (odd) throw new Error(who + " 不认识 " + odd + ":有 " + CUT.join("、"));
      if (c.point && i > 0 && i < cuts.length - 1) throw new Error(who + ":point(收成一点)只能在头尾");
      return { ...c, at: point(c.at, who + " 的 at"), section: c.point ? undefined : K.ring(c.section, who) };
    });
    return own(name, o, "mesh.loft", { sections, curve: o.curve, loop: o.loop, caps: o.caps, up: o.up, crease: o.crease });
  };

  const facing = (o, who) => {
    const f = o.face === undefined ? undefined : WORDS[o.face] ?? o.face;
    if (f !== undefined && !(Array.isArray(f) && f.length === 3 && f.every(Number.isFinite))) throw new Error(who + " 的 face 写正面朝哪:\"left\"、\"top\" 或 [x, y, z]");
    return f;
  };
  const laid = (name, o, sheet, thick) => {
    const who = "sheet “" + name + "”";
    sheet.face = facing(o, who);
    const got = K.tellOff("__feel", { op: "sheet", sheet, thick }, who);
    return Object.assign(own(name, o, "mesh.kept", { key: got.key, sheet }, !thick), { spec: { id: K.fresh("_sheet"), box: got.box }, off: got.off });
  };
  const strand = (l, who, fit) => {
    const path = Array.isArray(l) ? l : l?.path, f = Array.isArray(l) ? undefined : l?.fold === true ? {} : l?.fold || undefined, odd = Array.isArray(l) || !l ? undefined : Object.keys(l).find((k) => !["path", "fold", "fit"].includes(k)) ?? Object.keys(f ?? {}).find((k) => !["from", "to", "round"].includes(k));
    if (odd) throw new Error(who + " 不认识 " + odd + ":写 { path: [点, …], fit: 米, fold: { from: 0.1, to: 0.7, round: 0.006 } }");
    if (!Array.isArray(path) || path.length < 4) throw new Error(who + " 要一串至少 4 个点");
    return { p: path.map((p) => point(p, who)), fit: l.fit ?? fit, fold: f && { from: f.from ?? 0, to: f.to ?? 1, round: f.round ?? 0.003 } };
  };
  const faired = (name, lines, o, who) => {
    if (o.through || o.weights || o.loop) throw new Error(who + ":fit 不能和 through、weights、loop 一起写");
    const fit = o.fit ?? 0.002, p = laid(name, o, { lines: lines.map((l, i) => strand(l, who + " 第 " + (i + 1) + " 条线", fit)), guides: (o.guides ?? []).map((l, i) => strand(l, who + " 第 " + (i + 1) + " 条引导线", fit)), both: !!o.both }, o.thick);
    if (p.off.over > 1.001) engine.call("__warn", K.say(p) + " 顺不到要的误差以内,最远差 " + (p.off.most * 1000).toFixed(1) + " 毫米,在 [" + p.off.at.map((x) => x.toFixed(3)).join(", ") + "]:那一带的点抖得厉害,或者该有一条 fold");
    return p;
  };
  API.sheet = (...l) => {
    const [name, net, o = {}] = args(l, "sheet"), who = "sheet “" + name + "”", loop = [].concat(o.loop ?? false), rows = Array.isArray(net) ? net.length : 0;
    K.allowed("sheet", name, o, ["thick", "weights", "through", "loop", "fit", "guides", "both", "face"]);
    if (o.fit !== undefined || rows > 1 && net.some((r) => r?.path)) {
      if (rows < (o.both ? 2 : 3)) throw new Error(who + " 要至少三条线,从一边排到另一边");
      return faired(name, net, o, who);
    }
    if (o.guides || o.both) throw new Error(who + ":guides、both 要和 fit 一起写");
    if (rows < 2 || !net.every((r) => Array.isArray(r) && r.length === net[0].length && r.length > 1)) throw new Error(who + " 要一张点的网:几行、每行一样多的 [x, y, z],至少 2 × 2");
    if (o.weights && (o.weights.length !== rows || o.weights.some((r) => r.length !== net[0].length))) throw new Error(who + " 的 weights 要和点的网一样大:" + rows + " 行,每行 " + net[0].length + " 个数");
    return laid(name, o, { net: net.map((r) => r.map((p) => point(p, who))), weights: o.weights, through: o.through, loop: [!!loop[0], !!loop[1]] }, o.thick);
  };

  const perimeter = (points, ends) => {
    let sum = 0, error = 0;
    for (let i = 0; i < points.length; i++) {
      const d = V.len(V.sub(points[(i + 1) % points.length], points[i]));
      if (d !== 0) {
        const step = d - error, next = sum + step;
        error = (next - sum) - step;
        sum = next;
      }
      if (ends) ends.push(sum);
    }
    if (!Number.isFinite(sum) || sum <= 0) throw new Error("轮廓周长要是有限正数");
    return sum;
  };
  const sampleContour = (contour, o, target) => {
    if (!plain(o) || Object.keys(o).some((k) => !["count", "spacing", "start"].includes(k)) || ("count" in o) === ("spacing" in o))
      throw new Error("轮廓采样写 sample({ count: 12 }) 或 sample({ spacing: 0.08 }),可加 start");
    const { count, spacing, start = 0 } = o;
    if (!Number.isFinite(start) || start < 0 || start > 1) throw new Error("sample 的 start 要在 0 到 1 之间");
    const byCount = "count" in o;
    if (byCount ? !Number.isSafeInteger(count) || count < 1 : !Number.isFinite(spacing) || spacing <= 0)
      throw new Error("sample 的 count 要正整数,spacing 要有限正数(米)");
    const points = contour.points, ends = [], length = perimeter(points, ends);
    let n = count;
    if (!byCount) {
      const ratio = length / spacing;
      n = Math.max(1, Math.ceil(ratio - 8 * Number.EPSILON * ratio));
    }
    if (!Number.isSafeInteger(n) || n > 100000) throw new Error("sample 一次最多采 100000 个点,请减小 count 或增大 spacing");
    const samples = [], phase = start === 1 ? 0 : start;
    let edge = 0;
    for (let i = 0; i < n; i++) {
      const s = ((phase + i / n) % 1) * length;
      if (edge && s < ends[edge - 1]) edge = 0;
      while (edge < ends.length - 1 && ends[edge] <= s) edge++;
      const from = edge ? ends[edge - 1] : 0;
      const t = (s - from) / (ends[edge] - from);
      const a = points[edge], b = points[(edge + 1) % points.length], p = V.mix(a, b, t);
      samples.push(target ? target(p, contour.normal, V.norm(V.sub(b, a))) : p);
    }
    return samples;
  };
  K.sampleContour = sampleContour;
  class Contour {
    constructor(points, normal) {
      this.points = points;
      this.normal = normal;
    }
    get length() {
      return perimeter(this.points);
    }
    sample(o) {
      return sampleContour(this, o);
    }
    round(radius, o = {}) {
      if (!Number.isFinite(radius) || radius <= 0) throw new Error("round 的半径要有限正数(米)");
      if (!plain(o) || Object.keys(o).some((k) => k !== "segs")) throw new Error("圆角写 round(半径, { segs: 12 })");
      const { segs = 12 } = o;
      if (!Number.isInteger(segs) || segs < 2 || segs > 64) throw new Error("round 的 segs 要 2 到 64 的整数");
      if (this.points.length * (segs + 1) > 1024) throw new Error("round 结果最多 1024 个点,请减少顶点或 segs");
      return offset(this.rim, 0, 0, false, { radius, segs });
    }
    segment(from, to) {
      if (![from, to].every((s) => Number.isFinite(s) && s >= 0 && s <= 1))
        throw new Error("segment(from, to) 的起终点要是 0 到 1 之间的有限数");
      if (from === 1) from = 0;
      if (to === 0) to = 1;
      if (from === to || (from === 0 && to === 1))
        throw new Error("segment 起终点重合(0 和 1 是同一点),不能取空段或整圈,整圈请用 rim");
      const points = this.points, ends = [], length = perimeter(points, ends), out = [];
      const push = (p) => {
        const last = out[out.length - 1];
        if (!last || V.len(V.sub(p, last)) > 8 * Number.EPSILON * length) out.push([...p]);
      };
      const take = (a, b) => {
        for (let i = 0; i < ends.length; i++) {
          const lo = i ? ends[i - 1] / length : 0, hi = ends[i] / length;
          if (lo >= b) break;
          if (hi <= a || hi <= lo) continue;
          const p = points[i], q = points[(i + 1) % points.length];
          if (a >= lo) push(a === lo ? p : V.mix(p, q, (a - lo) / (hi - lo)));
          push(b >= hi ? q : V.mix(p, q, (b - lo) / (hi - lo)));
        }
      };
      if (from < to) take(from, to);
      else {
        take(from, 1);
        take(0, to);
      }
      if (out.length < 2) throw new Error("segment 区段过短,无法得到两个不同的点");
      return out;
    }
    get rim() {
      return [...this.points, this.points[0]];
    }
    offset(distance, lift = 0) {
      return offset(this.rim, distance, lift);
    }
  }
  K.isContour = (x) => x instanceof Contour;
  K.contour = (points) => {
    if (!Array.isArray(points) || points.length < 3) throw new Error("scene.contour 要至少三个点: [[x, y, z], …]");
    const ring = Array.from(points, (p, i) => {
      if (!Array.isArray(p) || p.length !== 3) throw new Error("scene.contour 第 " + (i + 1) + " 个点要写 [x, y, z]");
      const v = [p[0], p[1], p[2]];
      if (!v.every(Number.isFinite)) throw new Error("scene.contour 第 " + (i + 1) + " 个点要三个有限数");
      return v;
    });
    return offset(ring, 0, 0, true);
  };
  const offset = (points, distance, lift, design = false, rounding) => {
    const who = rounding ? "round" : design ? "scene.contour" : "edge.offset";
    const fail = (why) => { throw new Error(who + ": " + why); };
    if (![distance, lift].every(Number.isFinite)) fail("写 offset(外扩米数, 沿法线移动米数),内缩用负数");
    const origin = points[0];
    const local = points.map((p) => V.sub(point(p, who), origin));
    const span = local.reduce((s, p) => Math.max(s, V.len(p)), 0), eps = Math.max(1e-8, span * 1e-6);
    if (!Number.isFinite(span)) fail("坐标范围过大");
    const closed = local.length > 0 && V.len(local[local.length - 1]) <= eps;
    if (closed) local.pop();
    const n = local.length;
    if (n < 3 || (!design && !closed)) fail("要一条首尾重合的闭合边,至少三个不同的点");
    const next = (i) => (i + 1) % n;
    const area = local.reduce((s, p, i) => V.add(s, V.cross(p, local[next(i)])), [0, 0, 0]);
    const size = V.len(area);
    if (!Number.isFinite(size) || !(size > span * eps)) fail("轮廓退化或自交,没有稳定法线");
    const normal = V.mul(area, 1 / size);
    if (local.some((p) => Math.abs(V.dot(p, normal)) > eps)) fail("轮廓不在同一平面上");
    const flat = local.map((p) => V.flat(p, normal));
    const dirs = flat.map((p, i) => {
      const d = V.sub(flat[next(i)], p), length = V.len(d);
      if (!(length > eps)) fail("有重复点或过短的边");
      return V.mul(d, 1 / length);
    });
    const out = dirs.map((d) => V.cross(d, normal));
    const simple = (ring, why) => {
      const apart = (a, b, c, d, axis) => {
        const x = V.dot(a, axis), y = V.dot(b, axis), u = V.dot(c, axis), v = V.dot(d, axis);
        return Math.max(x, y) + eps < Math.min(u, v) || Math.max(u, v) + eps < Math.min(x, y);
      };
      for (let i = 0; i < n; i++) {
        const a = ring[i], b = ring[next(i)];
        for (let j = i + 2; j < n; j++) {
          if (next(j) === i) continue;
          const c = ring[j], d = ring[next(j)];
          if (!apart(a, b, c, d, out[i]) && !apart(a, b, c, d, out[j]) && !apart(a, b, c, d, dirs[i]) && !apart(a, b, c, d, dirs[j])) fail(why);
        }
      }
    };
    simple(flat, "轮廓自交或自触");
    if (rounding) {
      const { radius, segs } = rounding;
      const corners = dirs.map((b, i) => {
        const a = dirs[(i + n - 1) % n], sin = V.dot(V.cross(a, b), normal);
        if (!(sin > 1e-8)) fail("只支持严格凸多边形,不能有凹角、共线或退化转角");
        const half = Math.atan2(sin, V.dot(a, b)) / 2;
        return { a, b, cut: radius * Math.tan(half), w: Math.cos(half) };
      });
      const ring = flat.flatMap((p, i) => {
        const { a, b, cut, w } = corners[i], j = next(i);
        if (!(V.len(V.sub(flat[j], p)) - cut - corners[j].cut > eps))
          fail("第 " + (i + 1) + " 条边放不下相邻圆角,切点不能重合或交叠");
        return Array.from({ length: segs + 1 }, (_, k) => {
          const t = k / segs, s = 1 - t, den = s * s + 2 * s * t * w + t * t;
          const delta = V.mul(V.sub(V.mul(b, t * t), V.mul(a, s * s)), cut / den);
          return V.add(origin, V.add(p, delta));
        });
      });
      const result = K.contour(ring);
      if (result.points.length !== ring.length) fail("圆角接缝过短");
      return result;
    }
    if (design) return new Contour(points.slice(0, n), normal);
    const moved = !distance ? flat : flat.map((p, i) => {
      const a = out[(i + n - 1) % n], b = out[i], k = 1 + V.dot(a, b);
      if (k < 1 / 8) fail("转角过尖,斜接长度超过偏移量的 4 倍");
      return V.add(p, V.mul(V.add(a, b), distance / k));
    });
    if (moved.some((p, i) => !(V.dot(V.sub(moved[next(i)], p), dirs[i]) > eps))) fail("偏移后有边消失或翻转,请减小距离");
    if (distance) simple(moved, "偏移后轮廓自交或自触,请减小距离");
    const base = V.add(origin, V.mul(normal, lift));
    return new Contour(moved.map((p) => point(V.add(base, p), "edge.offset")), normal);
  };

  class Edge {
    constructor(piece, x) {
      const words = [].concat(x ?? []).every((w) => typeof w === "string") ? [].concat(x ?? []) : null;
      if (words && (!words.length || words.some((w) => !WORDS[w]))) throw new Error(K.say(piece) + " 的 edge 写一面 .edge(\"front\")、两面相交的 .edge(\"front\", \"top\"),或离边最近的一个点 .edge([x, y, z])");
      const { key, frame } = K.bodyOf(piece), how = piece.redo?.[1];
      this.told = { key, frame, who: piece.name, word: words?.join("\", \""), dir: words && Fr.dir(frame, V.norm(words.map((w) => WORDS[w]).reduce(V.add))), at: words ? undefined : point(x, K.say(piece) + " 的 edge"), sheet: how?.sheet && piece.stretch.every((k) => k === 1) ? how.sheet : undefined };
    }
    get points() {
      return K.tellOff("__feel", { op: "edge", ...this.told }).points;
    }
    offset(distance, lift = 0) {
      return offset(this.points, distance, lift);
    }
    get mid() {
      return K.tellOff("__feel", { op: "edge", ...this.told }).mid;
    }
  }
  K.rim = (piece, x) => new Edge(piece, x);
  K.seam = (a, b) => {
    const l = [a, b].map((e) => e?.rim ?? e);
    if (!l.every((e) => e instanceof Edge)) throw new Error("scene.seam 写两条边:scene.seam(盖.edge(\"front\"), 翼子板.edge([x, y, z])),交回 gap 差几毫米、turn 折几度、bend 弯曲差百分之几");
    return K.tellOff("__feel", { op: "seam", a: l[0].told, b: l[1].told });
  };
  API.fill = (...l) => {
    const [name, edges, o = {}] = args(l, "fill"), who = "fill “" + name + "”";
    K.allowed("fill", name, o, ["smooth", "thick", "face"]);
    if (!Array.isArray(edges) || edges.length < 2 || edges.length > 4) throw new Error(who + " 要 2 到 4 条边:[盖.edge(\"front\"), 翼子板.edge([x, y, z]), 一串点, …]");
    if (![undefined, 0, 1, 2].includes(o.smooth)) throw new Error(who + " 的 smooth 写 0(接上)、1(不折)、2(曲率也连)");
    const list = edges.map((e) => e?.rim ?? e).map((e, i) => (e instanceof Edge ? e.told : { who: "点", points: [].concat(e).map((p) => point(p, who + " 第 " + (i + 1) + " 条边")) }));
    const sheet = { edges: list, smooth: o.smooth, face: facing(o, who) }, got = K.tellOff("__feel", { op: "fill", sheet, thick: o.thick }, who);
    return Object.assign(own(name, o, "mesh.kept", { key: got.key, sheet }, !o.thick), { spec: { id: K.fresh("_fill"), box: got.box } });
  };

  const work = (p, op, how) => {
    if (p.ids) throw new Error(K.say(p) + " 已经造出来了:" + op + " 要写在出图、build() 之前");
    const g = K.hold(p);
    p.spec = { ...p.spec, steps: [...p.spec.steps, { op, n: 0, how }] };
    K.touch(p);
    return g;
  };
  const root = (p, o, what, side) => {
    if (o.from !== undefined) {
      if (!WORDS[o.from]) throw new Error(K.say(p) + " 的 " + what + ":from 写不动的那一头,left、right、top、bottom、front、back");
      return { axis: V.mul(WORDS[o.from], -1), still: 0 };
    }
    const e = K.glance(() => p.extent), k = [1, 0, 2].filter((i) => !side || Math.abs(side[i]) < 0.7).reduce((a, b) => (e[b] > e[a] * 1.001 ? b : a));
    if (k !== 1 && what === "taper") throw new Error(K.say(p) + " 是横着的,taper 要写从哪头开始收:taper(0.4, { from: \"left\" })");
    return { axis: [X, Y, Z][k], still: k === 1 ? 0 : 0.5 };
  };
  const mine = (id, s) => engine.call("mesh.warp", { id, ...s.how });
  Object.assign(K.work, {
    bend: { say: "弯", run: mine },
    twist: { say: "拧", run: mine },
    taper: { say: "收", run: mine },
    wrap: { say: "贴", run: (id, s) => engine.call("mesh.cling", { id, ...s.how }) },
    quads: { say: "布线", run: (id, s, bare) => bare > 1 || engine.call("mesh.retopo", { id, ...s.how }) },
  });
  Object.assign(Piece.prototype, {
    bend(x, o = {}) {
      const way = typeof x === "number" ? { front: x } : x, to = K.wordsOf(way, K.say(this) + " 的 bend").reduce((s, [, d, v]) => V.add(s, V.mul(d, Number(v))), [0, 0, 0]), deg = V.len(to);
      if (!(deg > 0)) throw new Error(K.say(this) + " 的 bend 写成 bend({ front: 35 }):往哪边弯、从头到尾一共弯多少度");
      const dir = V.norm(to), at = root(this, o, "bend", dir);
      if (Math.abs(V.dot(at.axis, dir)) > 0.01) throw new Error(K.say(this) + " 的 bend:弯的方向不能和 from 是同一根轴");
      work(this, "bend", { how: "bend", to: dir, deg, ...at });
      return this;
    },
    twist(deg, o = {}) {
      if (!Number.isFinite(deg)) throw new Error(K.say(this) + " 的 twist 要一个度数:从头到尾一共拧多少");
      work(this, "twist", { how: "twist", deg, ...root(this, o, "twist") });
      return this;
    },
    taper(k, o = {}) {
      const l = Array.isArray(k) ? k : [1, k];
      if (!l.every((x) => Number.isFinite(x) && x >= 0)) throw new Error(K.say(this) + " 的 taper 写另一头收到几倍(0.4),或从头到尾的一串倍数([1, 1.2, 0.3])");
      work(this, "taper", { how: "taper", scales: l, ...root(this, o, "taper") });
      return this;
    },
    quads(edge) {
      if (!(edge > 0)) throw new Error(K.say(this) + " 的 quads 要格子边长(米):quads(0.02)");
      work(this, "quads", { edge });
      return this;
    },
    wrap(x, o = {}) {
      if (!(x instanceof Piece)) throw new Error(K.say(this) + " 的 wrap 要贴到一个零件上:wrap(瓶子, { at: 瓶子.front })");
      K.allowed("wrap", this.name, o, ["at", "gap", "spin"]);
      const { key, frame } = K.bodyOf(x), s = K.spot(o.at ?? x.front, "front"), found = K.glance(() => s.find(null)), h = s instanceof Spot ? found : x.closestPoint(found.p);
      const n = h.normal ?? h.n, side = (d) => Fr.dir(frame, d), up = Math.abs(V.dot(n, side(Y))) > 0.9 ? side([0, 0, -1]) : side(Y);
      const y = V.turn(V.norm(V.flat(up, n)), n, o.spin ?? 0), size = this.size, [mid, low] = K.glance(() => [this.mid, this.sup([0, 0, -1])]), pivot = [mid[0], mid[1], -low];
      const f = { m: [V.cross(y, n), y, n], t: [0, 0, 0], s: size, flip: this.flip }, rel = Fr.then(Fr.inv(frame), { ...f, t: V.sub(h.point ?? h.p, Fr.point(f, pivot)) });
      work(this, "wrap", { key, frame: rel, pivot, gap: (o.gap ?? 0.0003) / size });
      K.links.push([this, x]);
      this.base = x;
      return this.place((me) => { const g = Fr.then(x.seen(me.parent), rel); return { ...g, s: g.s * me.size / size }; }, "贴到别处");
    },
  });
})();
