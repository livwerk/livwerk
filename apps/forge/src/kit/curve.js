"use strict";
(() => {
  const { V } = K;
  const EASE = {
    linear: (p) => p,
    in: (p) => p * p,
    out: (p) => 1 - (1 - p) * (1 - p),
    inout: (p) => p * p * (3 - 2 * p),
    back: (p) => 1 + 2.7 * (p - 1) ** 3 + 1.7 * (p - 1) ** 2,
    step: (p) => (p < 1 ? 0 : 1),
  };
  K.ease = (name, who) => {
    if (name === undefined) return EASE.inout;
    if (!EASE[name]) throw new Error(who + " ease must be " + Object.keys(EASE).join(", ") + ", got " + name);
    return EASE[name];
  };
  const mix = (a, b, k) => (Array.isArray(a) ? a.map((x, i) => x + (b[i] - x) * k) : a + (b - a) * k);
  const tangents = (l) => l.map((k, i) => {
    const z = (j) => {
      if (!i || i === l.length - 1) return 0;
      const at = (q) => (Array.isArray(q.v) ? q.v[j] : q.v), [a, b, c] = [at(l[i - 1]), at(k), at(l[i + 1])];
      return (b - a) * (c - b) <= 0 ? 0 : (c - a) / Math.max(1e-6, l[i + 1].t - l[i - 1].t);
    };
    return Array.isArray(k.v) ? k.v.map((_, j) => z(j)) : z(0);
  });
  K.ramp = (raw, who, ease = "spline", read = (v) => v) => {
    if (!Array.isArray(raw) || !raw.length || raw.some((k) => !Array.isArray(k) || k.length !== 2 || !Number.isFinite(k[0]))) throw new Error(who + " expects moments and values: [[0, 0], [1.5, 1]] (seconds first), got " + JSON.stringify(raw));
    if (ease !== "spline") K.ease(ease, who);
    const l = raw.map(([t, v]) => ({ t: t + K.since, v: read(v) })).sort((a, b) => a.t - b.t), twin = l.findIndex((k, i) => i && k.t === l[i - 1].t);
    if (twin > 0) throw new Error(who + " has two values at " + +(l[twin].t - K.since).toFixed(3) + " s. Move one of them; for a jump use ease: \"step\"");
    const flat = l.map((k) => [k.v].flat(3).length);
    if (flat.some((n) => n !== flat[0])) throw new Error(who + " mixes values of different sizes. Use the same form at every moment");
    const soft = ease === "spline" && l.length > 2, tan = soft && tangents(l), f = ease === "spline" ? EASE.inout : EASE[ease];
    const at = (t) => {
      if (t <= l[0].t) return l[0].v;
      const i = l.findIndex((k) => k.t > t);
      if (i < 0) return l.at(-1).v;
      const [a, b] = [l[i - 1], l[i]], span = b.t - a.t, u = (t - a.t) / span;
      if (!soft) return mix(a.v, b.v, f(u));
      const u2 = u * u, u3 = u2 * u, one = (p, m, q, n) => (2 * u3 - 3 * u2 + 1) * p + (u3 - 2 * u2 + u) * span * m + (3 * u2 - 2 * u3) * q + (u3 - u2) * span * n;
      return Array.isArray(a.v) ? a.v.map((_, j) => one(a.v[j], tan[i - 1][j], b.v[j], tan[i][j])) : one(a.v, tan[i - 1], b.v, tan[i]);
    };
    return Object.assign(at, { from: l[0].t, to: l.at(-1).t });
  };
  K.dense = (f, step = 1 / 30) => {
    const n = Math.max(1, Math.ceil((f.to - f.from) / step - 1e-9));
    return f.to > f.from ? Array.from({ length: n + 1 }, (_, i) => { const t = f.from + (f.to - f.from) * i / n; return [t, f(t)]; }) : [[f.from, f(f.from)]];
  };

  K.way = (x, who) => {
    let pts;
    if (x instanceof K.Piece) {
      let p = x;
      while (p.shell) p = p.kids[0];
      if (!p.path) throw new Error(who + " path expects points or a long piece such as tube or limb. " + K.say(x) + " has no path");
      const f = p.world();
      pts = p.path().map((q) => K.Fr.point(f, q));
    } else {
      if (!Array.isArray(x) || x.length < 2) throw new Error(who + " path expects at least two points: [[0, 0, 0], [1, 0, 0]], or a tube");
      const l = x.map((q) => K.glance(() => K.spot(q, "above").find(null).p));
      pts = l.length > 2 ? K.curve(l) : l;
    }
    const sum = [0];
    for (let i = 1; i < pts.length; i++) sum.push(sum[i - 1] + V.len(V.sub(pts[i], pts[i - 1])));
    const long = sum.at(-1), round = V.len(V.sub(pts[0], pts.at(-1))) < long * 1e-3;
    if (!(long > 1e-9)) throw new Error(who + " path has no length: all its points coincide");
    const spot = (s) => {
      let lo = 0, hi = sum.length - 1;
      while (hi - lo > 1) { const m = (lo + hi) >> 1; if (sum[m] <= s) lo = m; else hi = m; }
      return V.mix(pts[lo], pts[hi], (s - sum[lo]) / Math.max(1e-12, sum[hi] - sum[lo]));
    };
    const wrap = (s) => (round ? ((s % long) + long) % long : API.clamp(s, 0, long));
    return { long, round, at: (s) => spot(wrap(s)), dir(s) { const h = long * 0.004, a = round ? s - h : Math.max(0, Math.min(s, long) - h), b = round ? s + h : Math.min(long, Math.max(0, s) + h); return V.norm(V.sub(spot(wrap(b)), spot(wrap(a)))); } };
  };
  K.since = 0;
})();
