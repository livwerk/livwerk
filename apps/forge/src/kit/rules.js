"use strict";
(() => {
  const { V, Fr, X, Y, Z } = K;
  const NOW = 2;
  API.kit = (n) => {
    if (n > NOW) throw new Error("This file uses syntax version " + n + " but this Livwerk build supports only version " + NOW + ". Update Livwerk first");
    if (n !== NOW) throw new Error("kit(" + n + ") is obsolete. Remove this line and use numeric material settings (help kit look)");
  };

  const neg = (v) => V.mul(v, -1);
  K.detail = 1;
  K.slackOf = (p) => {
    if (K.baring) return K.baring;
    const top = K.unit(p), u = top.unit || top.frozen ? top : p.parent ?? p, e = u.unit?.error;
    if (K.feeling && !K.within(u, K.feeling)) K.leans = true;
    return K.detail * (e ? e / 1000 : API.clamp((u.slack ??= Math.max(...K.guessed(() => u.extent))) * u.world().s * 0.00025, 0.00004, 0.001));
  };
  K.bevel = (p, most, placing) => {
    const r = p.opts.round;
    if (r === false || r === 0) return 0;
    const m = Math.min(...p.extent), e = typeof r === "number" ? r : Math.min(m * 0.08, 0.004 + m * 0.01, most ?? Infinity);
    return !placing && e * 0.4 < K.slackOf(p) * 0.5 ? 0 : e;
  };
  K.shade = (a) => engine.call("stage.shade", K.detail > 1 ? { ...a, coarse: K.detail } : a);
  K.origin = {
    foot: (p, d) => K.tab(p, "f", d, (q) => K.origin.sole(q, d)),
    sole(p, d) {
      const low = p.sup(neg(d));
      let c = p.mid;
      if (p.path && d[1] > 0.5) return V.had(p.path()[0], p.stretch);
      if (p.kids.length) {
        const h = low + p.sup(d);
        const feet = K.grown(p).map((k) => ({ k, f: k.local() })).filter(({ k, f }) => V.dot(f.t, neg(d)) + f.s * k.sup(Fr.dirBack(f, neg(d))) > low - h * 0.05);
        const lo = [Infinity, Infinity, Infinity], hi = [-Infinity, -Infinity, -Infinity];
        for (const { k, f } of feet) {
          const q = d[1] > 0 ? null : Fr.point(f, k.foot(V.norm(Fr.dirBack(f, d))));
          [X, Y, Z].forEach((a, i) => {
            hi[i] = Math.max(hi[i], q ? q[i] : f.t[i] + f.s * k.sup(Fr.dirBack(f, a)));
            lo[i] = Math.min(lo[i], q ? q[i] : f.t[i] - f.s * k.sup(Fr.dirBack(f, neg(a))));
          });
        }
        if (feet.length) c = V.mul(V.add(lo, hi), 0.5);
      }
      return V.add(V.flat(c, d), V.mul(d, -low));
    },
    rest(p, rough) {
      const drawn = (q) => !q.how && (q.asis || q.path || q.kind === "lathe" || q.kind === "extrude" || q.kids.length > 0 && q.kids.every(drawn));
      const held = K.stand(p, rough);
      if (held) return held;
      if (p.kind === "group" || p.kind === "csg" || p.kind === "mesh" && !p.own || (K.sealed(p) ? p.seal.drawn : drawn(p))) return rough;
      return { ...rough, t: neg(Fr.point(rough, p.foot(Y))) };
    },
  };

  const thin = (pts, e) => {
    const keep = new Set([0, pts.length - 1]);
    const cut = (a, b) => {
      let far = 0, at = -1;
      for (let i = a + 1; i < b; i++) {
        const d = pts[b].map((x, k) => x - pts[a][k]), q = pts[i].map((x, k) => x - pts[a][k]);
        const t = API.clamp(d.reduce((s, x, k) => s + x * q[k], 0) / Math.max(1e-18, d.reduce((s, x) => s + x * x, 0)), 0, 1);
        const off = Math.sqrt(q.reduce((s, x, k) => s + (x - d[k] * t) ** 2, 0));
        if (off > far) [far, at] = [off, i];
      }
      if (far <= e) return;
      keep.add(at);
      cut(a, at);
      cut(at, b);
    };
    cut(0, pts.length - 1);
    return [...keep].sort((a, b) => a - b);
  };
  const sides = (p, r) => Math.ceil(180 / API.acosd(1 - Math.min(K.slackOf(p) / Math.max(r, 1e-6), 0.5)) / 4) * 4;
  const few = (n, least = 6) => Math.max(least, 2 * Math.round(n / Math.sqrt(Math.max(1, K.detail)) / 2));
  const turns = (p, r, least) => API.clamp(sides(p, r), few(r < 0.005 ? least : 32), 160);
  K.rings = {
    ring: (p, r) => turns(p, r, 12),
    ball: (p, r) => [turns(p, r, 16), Math.max(few(8, 4), Math.round(turns(p, r, 16) / 2))],
    lathe: (p, r) => (p.opts.segs > 16 ? Math.min(p.opts.segs, turns(p, r, 16)) : p.opts.segs ?? turns(p, r, 16)),
    side: (p, r) => API.clamp(sides(p, r), few(8, 5), 160),
    tube: () => few(20, 5),
    cap: () => (K.detail > 20 ? [45] : K.detail > 3 ? [70, 35] : [80, 60, 40, 20]),
    cell: () => API.clamp(Math.sqrt(K.detail), 1, 3),
    edge: (p, r) => API.clamp(Math.ceil(45 / API.acosd(1 - Math.min(0.5, K.slackOf(p) / r))), 1, 6),
    run: (p, pts) => thin(pts, K.slackOf(p) * 0.6),
  };
})();
