"use strict";
(() => {
  const { V, Fr, X, Y, Z, WORDS, Spot, Piece, Point } = K;
  const AXES = [X, Y, Z], PAIRS = [[2, 1], [0, 2], [0, 1]];
  K.facesOfBox = ["left", "top", "front", "right", "bottom", "back"];
  K.axisOfFace = (side) => {
    if (!K.facesOfBox.includes(side)) throw new Error("Expected a box face, got " + side);
    return K.facesOfBox.indexOf(side) % 3;
  };
  K.dim = (v, name, zero = false) => {
    if (!Number.isFinite(v) || (zero ? v < 0 : v <= 0)) throw new Error(name + " must be " + (zero ? "nonnegative" : "positive") + " meters");
    return v;
  };
  K.dims = (size, n, name) => {
    if (!Array.isArray(size) || size.length !== n) throw new Error(name + " requires " + n + " dimensions");
    return Array.from(size, (x) => K.dim(x, name));
  };
  K.signed = (v, name) => {
    if (!Number.isFinite(v)) throw new Error(name + " must be finite");
    return v;
  };
  K.options = (o, keys, who) => {
    if (!o || !K.record(o)) throw new Error(who + " expects named options");
    for (const key of Object.keys(o)) if (!keys.includes(key)) throw new Error(who + " does not recognize " + key + ". Options: " + keys.join(", "));
  };
  K.specArgs = (args, fallback) => {
    const name = typeof args[0] === "string" ? args.shift() : fallback;
    if (!name.trim()) throw new Error(fallback + " requires a nonempty name");
    return [name, ...args];
  };
  const aligned = (d) => d.findIndex((x) => Math.abs(x) > 1 - 1e-9);
  const bounds = (l) => [0, 1].map((f) => [0, 1].map((k) => l.reduce((s, p) => (f ? Math.max(s, p[k]) : Math.min(s, p[k])), f ? -Infinity : Infinity)));
  const circle = (r) => Array.from({ length: 48 }, (_, i) => [r[0] * API.cosd(i * 7.5), r[1] * API.sind(i * 7.5)]);
  const disc = (at, r) => ({ at, r: Array.isArray(r) ? r : [r, r] });
  const BENT = ["bend", "twist", "taper", "wrap"];
  const bent = K.bent = (p) => p.kind === "csg" && p.spec.steps.some((s) => BENT.includes(s.op));
  const carried = (p) => {
    let q = p, g = Fr.ID;
    while ((q.husk || q.spec?.chain) && !bent(q)) {
      const k = q.kids[0];
      g = Fr.then(g, k.local());
      q = k;
    }
    return [q, g];
  };
  const ends = (q, axis, sign) => {
    if (q.kind === "cylinder" && axis === 1) return disc([0, sign * q.spec.h / 2 * q.stretch[1], 0], [0, 2].map((k) => (sign > 0 ? q.spec.r_top : q.spec.r) * q.stretch[k]));
    if (q.kind === "lathe" && axis === 1) {
      const l = q.spec.profile, far = l.reduce((m, p) => Math.max(m, sign * p[1]), -Infinity), r = Math.max(...l.filter((p) => sign * p[1] > far - 1e-9).map((p) => p[0]));
      return r > 0 ? disc([0, sign * far * q.stretch[1], 0], [0, 2].map((k) => r * q.stretch[k])) : null;
    }
    if (q.kind === "limb" && q.opts.crisp && !q.opts.strip) {
      const l = q.path().map((p) => V.had(p, q.stretch)), [a, b] = sign * (l.at(-1)[axis] - l[0][axis]) > 0 ? [l.at(-1), l.at(-2)] : [l[0], l[1]], r = [].concat(q.spec.r);
      const way = V.norm(V.sub(a, b));
      return Math.abs(way[axis]) > 1 - 1e-9 ? disc(a, (a === l[0] ? r[0] : r.at(-1)) * q.stretch[(axis + 1) % 3]) : null;
    }
  };
  const plate = (q, axis, sign) => {
    const [sx, sy, sz] = q.stretch, l = q.spec.outline.map(([x, y]) => [x * sx, y * sy]), half = q.spec.depth * sz / 2;
    if (axis === 2) {
      const [lo, hi] = bounds(l), c = [0, 1].map((k) => (lo[k] + hi[k]) / 2);
      return { l: l.map(([x, y]) => [x - c[0], y - c[1]]), at: [c[0], c[1], sign * half] };
    }
    const far = Math.max(...l.map((p) => sign * p[axis])), on = l.map((p) => sign * p[axis] > far - 1e-7), run = l.filter((_, i) => on[i] && (on[(i + 1) % l.length] || on[(i + l.length - 1) % l.length]));
    if (run.length < 2) return null;
    const side = run.map((p) => p[1 - axis]), lo = Math.min(...side), hi = Math.max(...side), at = [0, 0, 0];
    at[axis] = sign * far;
    at[1 - axis] = (lo + hi) / 2;
    const w = (hi - lo) / 2;
    return { l: axis === 0 ? [[half, w], [-half, w], [-half, -w], [half, -w]] : [[w, half], [-w, half], [-w, -half], [w, -half]], at };
  };
  const plane = (p, n) => {
    const [q, g] = carried(p), d = Fr.dirBack(g, n), axis = aligned(d), sign = axis < 0 ? 1 : Math.sign(d[axis]);
    const put = (m, at, l, more) => {
      const [lo, hi] = bounds(l);
      return { piece: p, m: m.map((v) => Fr.dir(g, v)), t: Fr.point(g, at), axis, sign, lo, hi, outline: l, flat: true, ...more };
    };
    if (axis >= 0) {
      if (q.kind === "box") {
        const h = AXES.map((a) => q.sup(a)), [u, v] = PAIRS[axis], at = V.mul(AXES[axis], sign * h[axis]), l = [[1, 1], [-1, 1], [-1, -1], [1, -1]].map(([x, y]) => [x * h[u], y * h[v]]);
        return put(AXES, at, l, { rect: true });
      }
      const end = ends(q, axis, sign);
      if (end) return put(AXES, end.at, circle(end.r), { disc: end.r[0] === end.r[1] ? end.r[0] : undefined });
      const cut = q.kind === "extrude" && plate(q, axis, sign);
      if (cut) return put(AXES, cut.at, cut.l, { rect: axis !== 2 });
    }
    const k = aligned(n), m = k >= 0 ? AXES : (() => { const [, up] = K.tangent(n); return [V.cross(up, n), up, n]; })(), i = k >= 0 ? k : 2, [u, v] = PAIRS[i].map((j) => m[j]);
    let base = q;
    while (base.kind === "csg" && base.stood && !bent(base)) base = base.stood;
    const reach = (a) => V.dot(g.t, a) + g.s * base.sup(Fr.dirBack(g, a)), span = [u, v].map((a) => [-reach(V.mul(a, -1)), reach(a)]), c = span.map(([a, b]) => (a + b) / 2), h = span.map(([a, b]) => (b - a) / 2);
    const at = V.add(V.add(V.mul(n, reach(n)), V.mul(u, c[0])), V.mul(v, c[1])), l = [[1, 1], [-1, 1], [-1, -1], [1, -1]].map(([x, y]) => [x * h[0], y * h[1]]);
    return { piece: p, m, t: at, axis: i, sign: k >= 0 ? Math.sign(n[k]) : 1, lo: [-h[0], -h[1]], hi: h, outline: l, flat: false, rect: true };
  };
  const normalOf = (f) => V.mul(f.m[f.axis], f.sign);
  const shifted = (f, p) => {
    const d = V.sub(p, f.t), [u, v] = PAIRS[f.axis], off = [V.dot(d, f.m[u]), V.dot(d, f.m[v])], less = (q) => [q[0] - off[0], q[1] - off[1]];
    return { ...f, t: V.add(f.t, V.add(V.mul(f.m[u], off[0]), V.mul(f.m[v], off[1]))), lo: less(f.lo), hi: less(f.hi), outline: f.outline.map(less), disc: undefined, moved: off };
  };
  K.faceOf = (x) => {
    const law = K.cellOf(x)?.law;
    if (law?.face) return law.face(x);
    if (x instanceof K.Anchor) throw new Error("This is a single position, not a face. Use the face it was placed on, or face.region(depth)");
    if (x instanceof Piece) throw new Error("Choose a face of " + K.say(x) + ", e.g. .top or .front");
    if (!(x instanceof Spot) || !x.piece || x instanceof K.Line || x instanceof K.Corner) throw new Error("Expected a face like top.bottom, panel.front or a region side");
    const p = x.piece;
    if (p.due) K.settle(p);
    if (x.end !== undefined) {
      if (x.end > 0 && x.end < 1) throw new Error(K.say(p) + ".along is a point on a line, not a face");
      const a = x.find(p);
      return plane(p, a.n);
    }
    const d = x.sky ? V.norm(Fr.dirBack(p.seen(null), Y)) : x.d, base = plane(p, d);
    if (!Object.keys(x.off).length && !x.turns.length) return base;
    const a = x.find(p), n = V.norm(a.n);
    if (V.dot(n, normalOf(base)) > 1 - 1e-6 && Math.abs(V.dot(V.sub(a.p, base.t), n)) < 1e-6) return shifted(base, a.p);
    const near = plane(p, n);
    return { ...shifted(near, a.p), t: a.p, flat: false };
  };
  K.faceAxes = (f) => PAIRS[f.axis];
  K.faceNormal = normalOf;
  K.facePoint = (f, x, y, out = 0) => {
    const [u, v] = PAIRS[f.axis];
    return V.add(V.add(V.add(f.t, V.mul(f.m[u], x)), V.mul(f.m[v], y)), V.mul(normalOf(f), out));
  };
  K.onFace = (f, x, y) => {
    const n = normalOf(f), p = K.facePoint(f, x, y);
    if (f.flat || !f.piece) return { p, n };
    const off = V.flat(V.sub(p, f.piece.mid), n);
    try {
      return K.probe(f.piece, n, off, true);
    } catch { return { p, n }; }
  };
  K.faceFrame = (f, unit = 1) => {
    const s = f.piece ? K.scaleOf(f.piece) / unit : 1;
    return { s, f: { m: f.m, t: f.t, s: 1 / s, flip: false }, size: [0, 1].map((k) => (f.hi[k] - f.lo[k]) * s), mid: [0, 1].map((k) => (f.hi[k] + f.lo[k]) / 2 * s) };
  };
  K.featured = (p) => K.relations(p).some((op) => op.kind === "cutout" || op.kind === "boss" || op.kind === "shell");
  K.onPlane = (x, space) => {
    const it = K.faceOf(x), f = x.piece.seen(space), n = V.norm(Fr.dir(f, normalOf(it)));
    return { p: Fr.point(f, it.t), n, m: AXES.map((a) => Fr.dir(f, a)), t: K.tangent(n), who: null, d: Fr.dir(f, x.d) };
  };
  K.steady = (x, space) => {
    if (x instanceof Spot && x.piece && x.end === undefined && !x.sky && !K.cellOf(x) && !(x instanceof K.Line) && !(x instanceof K.Corner) && x.constructor === Spot) {
      const it = K.faceOf(x), f = x.piece.seen(space ?? null);
      if (it.flat) return { ...x.find(space), p: Fr.point(f, it.t), n: V.norm(Fr.dir(f, normalOf(it))) };
    }
    return x.find(space);
  };
  const world = (x) => K.glance(() => x.find(null));
  const own = (name, get) => Object.defineProperty(Spot.prototype, name, { configurable: true, get, set(v) { Object.defineProperty(this, name, { value: v, writable: true, enumerable: true, configurable: true }); } });
  own("normal", function () { return world(this).n; });
  own("position", function () { return world(this).p; });
  own("size", function () { return K.glance(() => K.faceFrame(K.faceOf(this)).size); });
  K.isFace = (x) => {
    if (!(x instanceof Spot) || x instanceof Point) return false;
    try {
      return K.glance(() => !!K.faceOf(x));
    } catch { return false; }
  };
  K.sideWord = (n) => Object.keys(WORDS).find((w) => K.facesOfBox.includes(w) && V.dot(WORDS[w], n) > 1 - 1e-9);
})();
