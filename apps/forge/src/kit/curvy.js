"use strict";
(() => {
  const { V, Fr, X, Y, Z, WORDS, Piece, Spot } = K;
  const plain = (x) => !!x && K.record(x);
  const args = (l, dflt) => (typeof l[0] === "string" ? l : [dflt, ...l]);
  const own = (name, o, make, how, single) => Object.assign(new Piece(name, "mesh", { id: K.fresh("_" + make.slice(5)) }, o), { own: true, redo: [make, how, ...(single ? [true] : [])], asis: true });
  const point = (p, who) => {
    const v = p?.point ?? p;
    if (Array.isArray(v) && v.length === 3 && v.every(Number.isFinite)) return v;
    throw new Error(who + " expects a point [x, y, z], got " + K.lit(p));
  };

  const CUT = ["at", "section", "turn", "scale", "facing", "point"];
  API.loft = (...l) => {
    const [name, cuts, o = {}] = args(l, "loft");
    K.allowed("loft", name, o, ["curve", "loop", "caps", "up"]);
    if (!Array.isArray(cuts) || cuts.length < 2 || !cuts.every(plain)) throw new Error("Use loft(\"name\", [{ at: [x, y, z], section: ringOrRadius }, …]) with at least two sections");
    const sections = cuts.map((c, i) => {
      const who = "loft “" + name + "” section " + (i + 1), odd = Object.keys(c).find((k) => !CUT.includes(k));
      if (odd) throw new Error(who + " does not recognize " + odd + ". Options: " + CUT.join(", "));
      if (c.point && i > 0 && i < cuts.length - 1) throw new Error(who + ": point can collapse only the first or last section");
      return { ...c, at: point(c.at, who + " at"), section: c.point ? undefined : K.ring(c.section, who) };
    });
    return own(name, o, "mesh.loft", { sections, curve: o.curve, loop: o.loop, caps: o.caps, up: o.up, crease: o.crease });
  };

  const facing = (o, who) => {
    const f = o.face === undefined ? undefined : WORDS[o.face] ?? o.face;
    if (f !== undefined && !(Array.isArray(f) && f.length === 3 && f.every(Number.isFinite))) throw new Error(who + " face must specify the front direction: \"left\", \"top\" or [x, y, z]");
    return f;
  };
  const laid = (name, o, sheet, thick) => {
    const who = "sheet “" + name + "”";
    sheet.face = facing(o, who);
    const got = K.tellOff("__feel", { op: "sheet", sheet, thick, coarse: K.detail > 1 ? K.detail : undefined }, who);
    return Object.assign(own(name, o, "mesh.kept", { key: got.key, sheet }, !thick), { spec: { id: K.fresh("_sheet"), box: got.box }, off: got.off });
  };
  const strand = (l, who, fit) => {
    const path = Array.isArray(l) ? l : l?.path, f = Array.isArray(l) ? undefined : l?.fold === true ? {} : l?.fold || undefined, odd = Array.isArray(l) || !l ? undefined : Object.keys(l).find((k) => !["path", "fold", "fit"].includes(k)) ?? Object.keys(f ?? {}).find((k) => !["from", "to", "round"].includes(k));
    if (odd) throw new Error(who + " does not recognize " + odd + ". Use { path: [point, …], fit: meters, fold: { from: 0.1, to: 0.7, round: 0.006 } }");
    if (!Array.isArray(path) || path.length < 4) throw new Error(who + " requires at least 4 points");
    return { p: path.map((p) => point(p, who)), fit: l.fit ?? fit, fold: f && { from: f.from ?? 0, to: f.to ?? 1, round: f.round ?? 0.003 } };
  };
  const faired = (name, lines, o, who) => {
    if (o.through || o.weights || o.loop) throw new Error(who + ": fit cannot be combined with through, weights or loop");
    const fit = o.fit ?? 0.002, p = laid(name, o, { lines: lines.map((l, i) => strand(l, who + " #" + (i + 1) + " curve", fit)), guides: (o.guides ?? []).map((l, i) => strand(l, who + " #" + (i + 1) + " guide curve", fit)), both: !!o.both }, o.thick);
    if (p.off.over > 1.001) engine.call("__warn", K.say(p) + " exceeds the fit tolerance. Maximum deviation: " + (p.off.most * 1000).toFixed(1) + " mm at [" + p.off.at.map((x) => x.toFixed(3)).join(", ") + "]. Check for noisy points or add a fold there");
    return p;
  };
  API.sheet = (...l) => {
    const [name, net, o = {}] = args(l, "sheet"), who = "sheet “" + name + "”", loop = [].concat(o.loop ?? false), rows = Array.isArray(net) ? net.length : 0;
    K.allowed("sheet", name, o, ["thick", "weights", "through", "loop", "fit", "guides", "both", "face"]);
    if (o.fit !== undefined || rows > 1 && net.some((r) => r?.path)) {
      if (rows < (o.both ? 2 : 3)) throw new Error(who + " requires at least " + (o.both ? 2 : 3) + " curves in order from one side to the other");
      return faired(name, net, o, who);
    }
    if (o.guides || o.both) throw new Error(who + ": guides and both require fit");
    if (rows < 2 || !net.every((r) => Array.isArray(r) && r.length === net[0].length && r.length > 1)) throw new Error(who + " needs a rectangular grid of [x, y, z] points, at least 2 × 2");
    if (o.weights && (o.weights.length !== rows || o.weights.some((r) => r.length !== net[0].length))) throw new Error(who + " weights must match the point grid: " + rows + " rows of " + net[0].length + " numbers");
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
    if (!Number.isFinite(sum) || sum <= 0) throw new Error("Contour perimeter must be finite and positive");
    return sum;
  };
  const sampleContour = (contour, o, target) => {
    if (!plain(o) || Object.keys(o).some((k) => !["count", "spacing", "start"].includes(k)) || ("count" in o) === ("spacing" in o))
      throw new Error("Use sample({ count: 12 }) or sample({ spacing: 0.08 }), optionally with start");
    const { count, spacing, start = 0 } = o;
    if (!Number.isFinite(start) || start < 0 || start > 1) throw new Error("sample start must be between 0 and 1");
    const byCount = "count" in o;
    if (byCount ? !Number.isSafeInteger(count) || count < 1 : !Number.isFinite(spacing) || spacing <= 0)
      throw new Error("sample count must be a positive integer; spacing must be finite and positive (meters)");
    const points = contour.points, ends = [], length = perimeter(points, ends);
    let n = count;
    if (!byCount) {
      const ratio = length / spacing;
      n = Math.max(1, Math.ceil(ratio - 8 * Number.EPSILON * ratio));
    }
    if (!Number.isSafeInteger(n) || n > 100000) throw new Error("sample supports at most 100000 points. Reduce count or increase spacing");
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
      if (!Number.isFinite(radius) || radius <= 0) throw new Error("round radius must be finite and positive (meters)");
      if (!plain(o) || Object.keys(o).some((k) => k !== "segs")) throw new Error("Use round(radius, { segs: 12 })");
      const { segs = 12 } = o;
      if (!Number.isInteger(segs) || segs < 2 || segs > 64) throw new Error("round segs must be an integer from 2 to 64");
      if (this.points.length * (segs + 1) > 1024) throw new Error("round output is limited to 1024 points. Reduce vertices or segs");
      return offset(this.rim, 0, 0, false, { radius, segs });
    }
    segment(from, to) {
      if (![from, to].every((s) => Number.isFinite(s) && s >= 0 && s <= 1))
        throw new Error("segment(from, to) requires finite endpoints between 0 and 1");
      if (from === 1) from = 0;
      if (to === 0) to = 1;
      if (from === to || (from === 0 && to === 1))
        throw new Error("segment endpoints coincide (0 and 1 are the same point). Empty segments and full loops are invalid; use rim for the full loop");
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
      if (out.length < 2) throw new Error("segment is too short for two distinct points");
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
    if (!Array.isArray(points) || points.length < 3) throw new Error("scene.contour requires at least three points: [[x, y, z], …]");
    const ring = Array.from(points, (p, i) => {
      if (!Array.isArray(p) || p.length !== 3) throw new Error("scene.contour point " + (i + 1) + " must be [x, y, z]");
      const v = [p[0], p[1], p[2]];
      if (!v.every(Number.isFinite)) throw new Error("scene.contour point " + (i + 1) + " must contain three finite numbers");
      return v;
    });
    return offset(ring, 0, 0, true);
  };
  const offset = (points, distance, lift, design = false, rounding) => {
    const who = rounding ? "round" : design ? "scene.contour" : "edge.offset";
    const fail = (why) => { throw new Error(who + ": " + why); };
    if (![distance, lift].every(Number.isFinite)) fail("Use offset(outwardMeters, normalMeters); use a negative distance for inset");
    const origin = points[0];
    const local = points.map((p) => V.sub(point(p, who), origin));
    const span = local.reduce((s, p) => Math.max(s, V.len(p)), 0), eps = Math.max(1e-8, span * 1e-6);
    if (!Number.isFinite(span)) fail("Coordinate range too large");
    const closed = local.length > 0 && V.len(local[local.length - 1]) <= eps;
    if (closed) local.pop();
    const n = local.length;
    if (n < 3 || (!design && !closed)) fail("Expected a closed edge with matching endpoints and at least three distinct points");
    const next = (i) => (i + 1) % n;
    const area = local.reduce((s, p, i) => V.add(s, V.cross(p, local[next(i)])), [0, 0, 0]);
    const size = V.len(area);
    if (!Number.isFinite(size) || !(size > span * eps)) fail("Degenerate or self-intersecting contour has no stable normal");
    const normal = V.mul(area, 1 / size);
    if (local.some((p) => Math.abs(V.dot(p, normal)) > eps)) fail("Contour points are not coplanar");
    const flat = local.map((p) => V.flat(p, normal));
    const dirs = flat.map((p, i) => {
      const d = V.sub(flat[next(i)], p), length = V.len(d);
      if (!(length > eps)) fail("Duplicate points or edges too short");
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
    simple(flat, "Contour crosses or touches itself");
    if (rounding) {
      const { radius, segs } = rounding;
      const corners = dirs.map((b, i) => {
        const a = dirs[(i + n - 1) % n], sin = V.dot(V.cross(a, b), normal);
        if (!(sin > 1e-8)) fail("Only strictly convex polygons are supported; no concave, collinear or degenerate corners");
        const half = Math.atan2(sin, V.dot(a, b)) / 2;
        return { a, b, cut: radius * Math.tan(half), w: Math.cos(half) };
      });
      const ring = flat.flatMap((p, i) => {
        const { a, b, cut, w } = corners[i], j = next(i);
        if (!(V.len(V.sub(flat[j], p)) - cut - corners[j].cut > eps))
          fail("Edge " + (i + 1) + " cannot fit adjacent fillets. Tangency points must not coincide or overlap");
        return Array.from({ length: segs + 1 }, (_, k) => {
          const t = k / segs, s = 1 - t, den = s * s + 2 * s * t * w + t * t;
          const delta = V.mul(V.sub(V.mul(b, t * t), V.mul(a, s * s)), cut / den);
          return V.add(origin, V.add(p, delta));
        });
      });
      const result = K.contour(ring);
      if (result.points.length !== ring.length) fail("Fillet seam too short");
      return result;
    }
    if (design) return new Contour(points.slice(0, n), normal);
    const moved = !distance ? flat : flat.map((p, i) => {
      const a = out[(i + n - 1) % n], b = out[i], k = 1 + V.dot(a, b);
      if (k < 1 / 8) fail("Corner too sharp: miter length exceeds four times the offset");
      return V.add(p, V.mul(V.add(a, b), distance / k));
    });
    if (moved.some((p, i) => !(V.dot(V.sub(moved[next(i)], p), dirs[i]) > eps))) fail("Offset removes or reverses an edge. Reduce the distance");
    if (distance) simple(moved, "Offset contour crosses or touches itself. Reduce the distance");
    const base = V.add(origin, V.mul(normal, lift));
    return new Contour(moved.map((p) => point(V.add(base, p), "edge.offset")), normal);
  };

  class Edge {
    constructor(piece, x) {
      const words = [].concat(x ?? []).every((w) => typeof w === "string") ? [].concat(x ?? []) : null;
      if (words && (!words.length || words.some((w) => !WORDS[w]))) throw new Error(K.say(piece) + ": select one face with .edge(\"front\"), two intersecting faces with .edge(\"front\", \"top\") or the nearest edge with .edge([x, y, z])");
      const { key, frame } = K.bodyOf(piece), how = piece.redo?.[1];
      Object.defineProperties(this, { owner: { value: piece }, face: { value: words?.length === 1 ? WORDS[words[0]] : undefined } });
      this.told = { key, frame, who: piece.name, word: words?.join("\", \""), dir: words && Fr.dir(frame, V.norm(words.map((w) => WORDS[w]).reduce(V.add))), at: words ? undefined : point(x, K.say(piece) + " edge"), sheet: how?.sheet && piece.stretch.every((k) => k === 1) ? how.sheet : undefined };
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
  K.Edge = Edge;
  K.rim = (piece, x) => new Edge(piece, x);
  K.seam = (a, b) => {
    const l = [a, b].map((e) => e?.rim ?? e);
    if (!l.every((e) => e instanceof Edge)) throw new Error("scene.seam expects two edges: scene.seam(hood.edge(\"front\"), fender.edge([x, y, z])). Returns gap in mm, turn in degrees and bend as a percentage difference in curvature");
    return K.tellOff("__feel", { op: "seam", a: l[0].told, b: l[1].told });
  };
  API.fill = (...l) => {
    const [name, edges, o = {}] = args(l, "fill"), who = "fill “" + name + "”";
    K.allowed("fill", name, o, ["smooth", "thick", "face"]);
    if (!Array.isArray(edges) || edges.length < 2 || edges.length > 4) throw new Error(who + " expects 2 to 4 edges: [hood.edge(\"front\"), fender.edge([x, y, z]), points, …]");
    if (![undefined, 0, 1, 2].includes(o.smooth)) throw new Error(who + " smooth must be 0 (position), 1 (tangent) or 2 (curvature continuity)");
    const list = edges.map((e) => e?.rim ?? e).map((e, i) => (e instanceof Edge ? e.told : { who: "points", points: [].concat(e).map((p) => point(p, who + " #" + (i + 1) + " edge")) }));
    const sheet = { edges: list, smooth: o.smooth, face: facing(o, who) }, got = K.tellOff("__feel", { op: "fill", sheet, thick: o.thick }, who);
    return Object.assign(own(name, o, "mesh.kept", { key: got.key, sheet }, !o.thick), { spec: { id: K.fresh("_fill"), box: got.box } });
  };

  const work = (p, op, how) => {
    if (p.ids) throw new Error(K.say(p) + " is already built. Call " + op + " before rendering or build()");
    const g = K.hold(p);
    p.spec = { ...p.spec, steps: [...p.spec.steps, { op, n: 0, how }] };
    K.touch(p);
    return g;
  };
  const root = (p, o, what, side) => {
    if (o.from !== undefined) {
      if (!WORDS[o.from]) throw new Error(K.say(p) + " " + what + ": from specifies the fixed end: left, right, top, bottom, front or back");
      return { axis: V.mul(WORDS[o.from], -1), still: 0 };
    }
    const e = K.glance(() => p.extent), k = [1, 0, 2].filter((i) => !side || Math.abs(side[i]) < 0.7).reduce((a, b) => (e[b] > e[a] * 1.001 ? b : a));
    if (k !== 1 && what === "taper") throw new Error(K.say(p) + " is horizontal. Specify the starting end: taper(0.4, { from: \"left\" })");
    return { axis: [X, Y, Z][k], still: k === 1 ? 0 : 0.5 };
  };
  const mine = (id, s) => engine.call("mesh.warp", { id, ...s.how });
  Object.assign(K.work, {
    bend: { say: "bend", run: mine },
    twist: { say: "twist", run: mine },
    taper: { say: "taper", run: mine },
    wrap: { say: "wrap", run: (id, s) => engine.call("mesh.cling", { id, ...s.how }) },
    quads: { say: "retopology", run: (id, s, bare) => bare > 1 || engine.call("mesh.retopo", { id, ...s.how }) },
  });
  Object.assign(Piece.prototype, {
    bend(x, o = {}) {
      const way = typeof x === "number" ? { front: x } : x, to = K.wordsOf(way, K.say(this) + " bend").reduce((s, [, d, v]) => V.add(s, V.mul(d, Number(v))), [0, 0, 0]), deg = V.len(to);
      if (!(deg > 0)) throw new Error(K.say(this) + ": use bend({ front: 35 }) to specify direction and total bend in degrees");
      const dir = V.norm(to), at = root(this, o, "bend", dir);
      if (Math.abs(V.dot(at.axis, dir)) > 0.01) throw new Error(K.say(this) + ": bend direction cannot share the from axis");
      work(this, "bend", { how: "bend", to: dir, deg, ...at });
      return this;
    },
    twist(deg, o = {}) {
      if (!Number.isFinite(deg)) throw new Error(K.say(this) + ": twist requires the total rotation in degrees");
      work(this, "twist", { how: "twist", deg, ...root(this, o, "twist") });
      return this;
    },
    taper(k, o = {}) {
      const l = Array.isArray(k) ? k : [1, k];
      if (!l.every((x) => Number.isFinite(x) && x >= 0)) throw new Error(K.say(this) + ": taper expects an end scale (0.4) or a sequence of scales ([1, 1.2, 0.3])");
      work(this, "taper", { how: "taper", scales: l, ...root(this, o, "taper") });
      return this;
    },
    quads(edge) {
      if (!(edge > 0)) throw new Error(K.say(this) + ": quads needs a cell edge length in meters: quads(0.02)");
      work(this, "quads", { edge });
      return this;
    },
    wrap(x, o = {}) {
      if (!(x instanceof Piece)) throw new Error(K.say(this) + ": wrap requires a target part: wrap(bottle, { at: bottle.front })");
      K.allowed("wrap", this.name, o, ["at", "gap", "spin"]);
      const { key, frame } = K.bodyOf(x), s = K.spot(o.at ?? x.front, "front"), found = K.glance(() => s.find(null)), h = s instanceof Spot ? found : x.closestPoint(found.p);
      const n = h.normal ?? h.n, side = (d) => Fr.dir(frame, d), up = Math.abs(V.dot(n, side(Y))) > 0.9 ? side([0, 0, -1]) : side(Y);
      const y = V.turn(V.norm(V.flat(up, n)), n, o.spin ?? 0), size = this.size, [mid, low] = K.glance(() => [this.mid, this.sup([0, 0, -1])]), pivot = [mid[0], mid[1], -low];
      const f = { m: [V.cross(y, n), y, n], t: [0, 0, 0], s: size, flip: this.flip }, rel = Fr.then(Fr.inv(frame), { ...f, t: V.sub(h.point ?? h.p, Fr.point(f, pivot)) });
      work(this, "wrap", { key, frame: rel, pivot, gap: (o.gap ?? 0.0003) / size });
      K.links.push([this, x]);
      this.base = x;
      return this.place((me) => { const g = Fr.then(x.seen(me.parent), rel); return { ...g, s: g.s * me.size / size }; }, "wrap onto another part");
    },
  });
})();
