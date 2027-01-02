"use strict";
(() => {
  const { V, Fr, Piece, Spot, Point } = K;
  const neg = (v) => V.mul(v, -1);
  const call = (n, a) => engine.call(n, a);
  const felt = new Map();
  K.feel = (ask) => {
    if (ask.ids) return call("sculpt.probe", ask).hits;
    const key = JSON.stringify(ask);
    if (!felt.has(key)) felt.set(key, call("sculpt.probe", ask).hits);
    return felt.get(key);
  };
  const vec = (x, who, what = "a number or [width, height, depth] in meters") => {
    const v = typeof x === "number" ? [x, x, x] : x;
    if (!Array.isArray(v) || v.length !== 3 || !v.every(Number.isFinite)) throw new Error(who + " expects " + what + ", got " + JSON.stringify(x));
    return v;
  };
  const list = (x) => (Array.isArray(x) ? x : [x]);
  const most = (l, f) => l.reduce((m, x) => Math.max(m, f(x)), -Infinity);

  const blend = (...l) => l[0][0].map((_, k) => l.reduce((s, [v, w]) => s + v[k] * w, 0));
  const size = (v) => Math.sqrt(v.reduce((s, x) => s + x * x, 0));
  const slopes = (p, h) => {
    const n = p.length - 1, d = h.map((x, i) => blend([p[i + 1], 1 / x], [p[i], -1 / x]));
    const straight = (i) => i > 0 && i < n && size(blend([d[i - 1], 1 / size(d[i - 1])], [d[i], -1 / size(d[i])])) < 0.01;
    const rows = p.map((_, i) => {
      if (straight(i)) return [0, 1, 0, blend([d[i - 1], h[i] / (h[i - 1] + h[i])], [d[i], h[i - 1] / (h[i - 1] + h[i])])];
      if (i === 0) return [0, 2, 1, blend([d[0], 3])];
      if (i === n) return [1, 2, 0, blend([d[n - 1], 3])];
      return [1 / h[i - 1], 2 / h[i - 1] + 2 / h[i], 1 / h[i], blend([d[i - 1], 3 / h[i - 1]], [d[i], 3 / h[i]])];
    });
    for (let i = 1; i <= n; i++) {
      const w = rows[i][0] / rows[i - 1][1];
      rows[i][1] -= w * rows[i - 1][2];
      rows[i][3] = blend([rows[i][3], 1], [rows[i - 1][3], -w]);
    }
    const m = [];
    for (let i = n; i >= 0; i--) m[i] = i < n ? blend([rows[i][3], 1 / rows[i][1]], [m[i + 1], -rows[i][2] / rows[i][1]]) : blend([rows[i][3], 1 / rows[i][1]]);
    return m;
  };
  const FINE = 24;
  K.curve = (raw, inner) => {
    const p = raw.filter((q, i) => !i || size(blend([q, 1], [raw[i - 1], -1])) > 1e-9);
    if (p.length < 3) return p;
    if (!inner && p.length > 4 && size(blend([p[0], 1], [p[p.length - 1], -1])) < 1e-6) return K.curve([...p.slice(-4, -1), ...p, ...p.slice(1, 4)], true).slice(3 * FINE, (p.length + 2) * FINE + 1);
    const h = p.slice(1).map((q, i) => Math.sqrt(size(blend([q, 1], [p[i], -1])))), m = slopes(p, h), out = [];
    for (let s = 0; s < h.length; s++) {
      for (let i = 0; i < FINE; i++) {
        const t = i / FINE, t2 = t * t, t3 = t2 * t;
        out.push(blend([p[s], 2 * t3 - 3 * t2 + 1], [m[s], (t3 - 2 * t2 + t) * h[s]], [p[s + 1], 3 * t2 - 2 * t3], [m[s + 1], (t3 - t2) * h[s]]));
      }
    }
    out.push(p[p.length - 1]);
    return out;
  };
  const turned = (p) => {
    const flat = (a, b) => (a[0] === 0 || b[0] === 0) && a[1] === b[1], from = flat(p[0], p[1]) ? 1 : 0, to = p.length - (flat(p[p.length - 1], p[p.length - 2]) ? 1 : 0);
    return [...p.slice(0, from), ...K.curve(p.slice(from, to)).map((q) => [Math.max(0, q[0]), q[1]]), ...p.slice(to)];
  };

  K.ringed = (p) => p[0][0] === p[p.length - 1][0] && p[0][1] === p[p.length - 1][1] && p[0][0] > 0;
  const boundsReach = (b, d) => d[0] * (d[0] > 0 ? b[1][0] : b[0][0]) + d[1] * (d[1] > 0 ? b[1][1] : b[0][1]) + d[2] * (d[2] > 0 ? b[1][2] : b[0][2]);
  const REACH = {
    ball: (s, d) => V.len(V.had(s.r, d)),
    box: (s, d) => Math.abs(d[0]) * s.size[0] / 2 + Math.abs(d[1]) * s.size[1] / 2 + Math.abs(d[2]) * s.size[2] / 2,
    cylinder(s, d) {
      const q = Math.sqrt(d[0] * d[0] + d[2] * d[2]);
      return Math.max(q * s.r - d[1] * s.h / 2, q * s.r_top + d[1] * s.h / 2);
    },
    torus: (s, d) => Math.sqrt(d[0] * d[0] + d[2] * d[2]) * s.r + s.tube * V.len(d),
    lathe: (s, d) => most(s.profile, (p) => Math.sqrt(d[0] * d[0] + d[2] * d[2]) * p[0] + d[1] * p[1]),
    extrude: (s, d) => most(s.outline, (p) => d[0] * p[0] + d[1] * p[1]) + Math.abs(d[2]) * s.depth / 2,
    limb(s, d, piece) {
      const p = piece.path(), r = list(s.r), l = V.len(d);
      if (piece.opts.strip && s.flat < 1) {
        let up = s.side ?? K.lie(piece);
        return most(p.map((q, i) => {
          const t = V.norm(V.sub(p[Math.min(i + 1, p.length - 1)], p[Math.max(i - 1, 0)])), u = V.flat(up, t), at = i / Math.max(1, p.length - 1) * (r.length - 1), k = Math.min(Math.floor(at), Math.max(0, r.length - 2)), big = API.lerp(r[k], r[Math.min(k + 1, r.length - 1)], at - k);
          if (V.len(u) > 1e-6) up = V.norm(u);
          const a = Math.abs(V.dot(d, up)), b = Math.abs(V.dot(d, V.cross(up, t)));
          return V.dot(q, d) + big * (s.side ? a + b * s.flat : b + a * s.flat);
        }), (x) => x);
      }
      const wide = (i) => {
        if (!piece.opts.crisp) return l;
        const t = V.norm(V.sub(p[Math.min(i + 1, p.length - 1)], p[Math.max(i - 1, 0)]));
        return V.len(V.flat(d, t));
      };
      return most(p.map((q, i) => V.dot(q, d) + wide(i) * r[Math.min(r.length - 1, Math.round(i / Math.max(1, p.length - 1) * (r.length - 1)))]), (x) => x);
    },
    mesh(s, d, piece) {
      s.box ??= call("sculpt.probe", { ids: [K.source(piece)] }).bounds;
      return boundsReach(s.box, d);
    },
  };
  K.reach = (piece, d) => {
    const f = REACH[piece.kind];
    if (!f) throw new Error("Unknown part type: " + piece.kind);
    return f(piece.spec, d, piece);
  };

  K.parts = (piece, f, op) => {
    const s = piece.spec;
    if (piece.kids.length) {
      const now = K.now(piece);
      if (now !== piece) return K.parts(now, f, op);
      const l = K.meltable(piece, op);
      if (l) return l.flatMap(([k, how]) => K.parts(k, Fr.then(f, k.local()), how));
    }
    const where = Fr.placed(f, piece.stretch);
    const more = {};
    if (op) more.op = op;
    if (piece.soft !== undefined) more.blend = piece.soft;
    for (const k of ["noise", "grow", "sym"]) if (piece.opts[k] !== undefined) more[k] = piece.opts[k];
    if (piece.opts.mat !== undefined && !op) more.mat = K.paint(piece.opts.mat);
    if (piece.kind === "mesh" || piece.kids.length) return [{ kind: "mesh", id: piece.kind === "mesh" ? K.source(piece) : K.bare(piece), ...where, ...more }];
    const { box: _, ...own } = s;
    const one = { kind: piece.kind, ...own, ...more, ...where };
    if (piece.kind === "limb") {
      one.path = piece.path();
      delete one.side;
      if (s.side) delete one.flat;
      else if ((one.flat ?? 1) < 1) one.up = K.lie(piece);
      one.curve = false;
      if (piece.opts.crisp && !piece.opts.strip) one.butt = true;
    }
    if (piece.kind === "extrude") delete one.holes;
    if (piece.kind === "lathe" && piece.opts.segs <= 16) one.segs = piece.opts.segs;
    if (["box", "cylinder", "extrude"].includes(piece.kind)) one.round = piece.opts.edge ? 0 : K.bevel(piece, piece.kind === "extrude" ? piece.spec.depth * 0.3 : undefined, true);
    return [one];
  };

  K.castOn = (whole, rays) => {
    const piece = K.now(whole);
    const ask = piece.kind === "mesh" && piece.stretch.every((k) => k === 1) ? { ids: [K.source(piece)], rays } : K.crisp(piece) ? { ids: [K.bare(piece)], rays } : { parts: K.parts(piece, Fr.ID).map((p) => ({ ...p, mat: undefined })), blend: K.blendOf(piece), rays };
    return K.feel(ask).map((h) => h && { p: h.slice(0, 3), n: h.slice(3, 6) });
  };
  K.probe = (piece, d, off, asked) => K.tab(piece, asked ? "P" : "p", [d, off], (p) => seekOn(p, d, off, asked));
  const seekOn = (whole, d, off, asked) => {
    const piece = K.now(whole), mid = piece.mid;
    const start = (o) => V.add(V.add(mid, o), V.mul(d, piece.sup(d) - V.dot(mid, d) + 0.05 * (piece.sup(d) + piece.sup(neg(d))) + 0.001));
    const cast = (os) => K.castOn(piece, os.map((o) => [...start(o), ...neg(d)]));
    const [one] = cast([off]);
    if (one && !(asked && V.dot(one.n, d) < 0.9995 && V.dot(one.n, d) > 0.2)) return one;
    const [, u, w] = Fr.basis(d, Math.abs(d[1]) > 0.9 ? [0, 0, 1] : [0, 1, 0]).map((_, i, m) => m[[1, 0, 2][i]]);
    const hu = [piece.sup(u) - V.dot(mid, u), piece.sup(neg(u)) + V.dot(mid, u)], hw = [piece.sup(w) - V.dot(mid, w), piece.sup(neg(w)) + V.dot(mid, w)];
    if (one) {
      const reach = Math.min(...hu, ...hw) * 0.2, high = V.dot(one.p, d);
      const level = cast([0.5, 1].flatMap((k) => Array.from({ length: 12 }, (_, i) => V.add(off, V.add(V.mul(u, reach * k * API.cosd(i * 30)), V.mul(w, reach * k * API.sind(i * 30))))))).filter((h) => h && V.dot(h.n, d) > 0.9995).map((h) => V.dot(h.p, d)), top = Math.max(...level);
      return level.filter((x) => top - x < 1e-5).length < 4 || top < high || top - high > reach ? one : { p: V.add(one.p, V.mul(d, top - high)), n: d };
    }
    if (asked) {
      const wide = [Math.min(...hu), Math.min(...hw)];
      for (const k of [0.04, 0.08, 0.13, 0.2]) {
        const near = cast(Array.from({ length: 12 }, (_, i) => V.add(off, V.add(V.mul(u, wide[0] * k * API.cosd(i * 30)), V.mul(w, wide[1] * k * API.sind(i * 30)))))).filter(Boolean).sort((a, b) => V.dot(b.p, d) - V.dot(a.p, d))[0];
        if (near) return near;
      }
      const over = V.len(off);
      throw new Error("Ray missed " + K.say(piece) + ": offset from center is " + over.toFixed(3) + " m, beyond the edge. Maximum distance on either side of center: " + hu.map((x) => x.toFixed(3)).join(" / ") + ", " + hw.map((x) => x.toFixed(3)).join(" / ") + " m. Use a percentage like \"80%\" to stay inside");
    }
    const grid = [];
    const n = 8;
    for (let i = -n; i <= n; i++) {
      for (let j = -n; j <= n; j++) {
        if (i || j) grid.push(V.add(V.mul(u, (i > 0 ? hu[0] : hu[1]) * i / n * 0.98), V.mul(w, (j > 0 ? hw[0] : hw[1]) * j / n * 0.98)));
      }
    }
    const far = (h) => V.len(V.flat(V.sub(h.p, mid), d)), best = cast(grid).filter(Boolean).sort((a, b) => Math.round(V.dot(V.sub(b.p, a.p), d) * 1e4) || far(a) - far(b))[0];
    if (!best) throw new Error("Cannot find this face on " + K.say(piece) + ". The part may be too thin or hollowed out");
    return best;
  };

  K.walk = (piece, t) => {
    if (K.longBoxes.has(piece)) return { at: [0, (t - 0.5) * piece.extent[1], 0], along: K.Y, r: 0 };
    if (!piece.path && piece.kind !== "cylinder") throw new Error(K.say(piece) + " has no endpoints. tip, root and along require an elongated part such as cyl, limb, tube or rod");
    const p = piece.path ? piece.path().map((q) => V.had(q, piece.stretch)) : [[0, -piece.sup([0, -1, 0]), 0], [0, piece.sup([0, 1, 0]), 0]];
    const cut = p.slice(1).map((q, i) => V.len(V.sub(q, p[i])));
    const total = cut.reduce((a, b) => a + b, 0) || 1;
    let left = t * total, i = 0;
    while (i < cut.length - 1 && left > cut[i]) left -= cut[i++];
    const k = cut[i] ? API.clamp(left / cut[i], 0, 1) : 0;
    const r = list(piece.spec.r ?? piece.spec.radius ?? 0), q = t * (r.length - 1), j = Math.min(Math.floor(q), Math.max(0, r.length - 2));
    return { at: V.mix(p[i], p[i + 1] ?? p[i], k), along: V.norm(V.sub(p[i + 1] ?? p[i], p[i])), r: r.length > 1 ? API.lerp(r[j], r[j + 1], q - j) : r[0] };
  };

  K.points = (l, who) => l.forEach((p, i) => {
    if (Array.isArray(p) && (p.length !== 3 || !p.every(Number.isFinite))) throw new Error(who + " point " + (i + 1) + " needs three numbers [x, y, z], got " + JSON.stringify(p));
  });
  const pathOf = (piece, raw) => {
    let done = null;
    K.points(raw, K.say(piece) + " path");
    piece.raw = raw;
    piece.resetPath = () => { done = null; };
    const pinned = raw.some((x) => !Array.isArray(x));
    if (pinned) K.depend(piece, raw.filter((x) => !Array.isArray(x)));
    piece.pinned = pinned;
    piece.path = () => {
      if (done) return done;
      const pts = raw.map((x) => {
        if (Array.isArray(x)) return x;
        const a = K.spot(x, "mid0");
        return a.find(piece.parent).p;
      });
      const sag = piece.opts.sag;
      if (sag && pts.length === 2) {
        const n = 2 * FINE;
        done = Array.from({ length: n + 1 }, (_, i) => V.sub(V.mix(pts[0], pts[1], i / n), [0, sag * 4 * (i / n) * (1 - i / n), 0]));
      } else done = piece.opts.curve === false || pts.length < 3 ? pts : K.curve(pts);
      return done;
    };
    if (pinned) piece.how = (_, f) => f;
    return piece;
  };
  K.lie = (piece) => {
    if (piece.spec.up) return piece.spec.up;
    const p = piece.path(), v = V.sub(p[p.length - 1], p[0]);
    return Math.abs(v[1]) < 0.6 * V.len(v) ? [0, 1, 0] : [0, 0, 1];
  };
  K.drape = (piece, f) => {
    const who = K.flat(piece.opts.over);
    who.forEach((w) => { K.links.push([piece, w]); K.depend(piece, w); });
    const drawn = piece.drawn ??= piece.path;
    const space = piece.parent, gap = piece.opts.lift ?? (piece.spec.flat ?? 1) * most(list(piece.spec.r), (r) => r) + 0.001;
    const gapped = [], step = most(list(piece.spec.r), (r) => r) * 0.6;
    for (const [i, p, l] of drawn().map((p, i, l) => [i, p, l])) if (!i || i === l.length - 1 || V.len(V.sub(p, gapped.at(-1))) >= step) gapped.push(p);
    const pts = K.curve(gapped.map((p, i) => {
      if (!i) return p;
      let q = Fr.point(f, V.had(p, piece.stretch));
      for (const w of who) {
        const g = w.seen(space), mid = Fr.point(g, w.mid), n = V.norm(V.sub(q, mid));
        const d = Fr.dirBack(g, n), at = Fr.pointBack(g, q), side = V.flat(V.sub(at, w.mid), d);
        let hit = null;
        try { hit = K.probe(w, d, side, true); } catch { continue; }
        const h = V.dot(V.sub(Fr.point(g, hit.p), q), n) + gap;
        if (h > 0) q = V.add(q, V.mul(n, h));
      }
      return V.had(Fr.pointBack(f, q), piece.stretch.map((k) => 1 / k));
    }));
    piece.path = () => pts;
  };
  Object.defineProperty(Piece.prototype, "mid0", { get() { return new K.Middle(this); } });
  K.Middle = class extends Spot {
    constructor(p) {
      super(p, [0, 1, 0]);
    }
    find(space) {
      const f = this.piece.seen(space);
      return { p: Fr.point(f, V.had(this.piece.mid, this.piece.stretch.map(() => 1))), n: Fr.dir(f, [0, 1, 0]), m: f.m, who: this.piece };
    }
  };
  K.pathOf = pathOf;
  K.vec = vec;
  K.turned = turned;
  K.make = (name, kind, spec, opts) => new Piece(name, kind, spec, opts);
})();
