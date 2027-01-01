"use strict";
(() => {
  const { V, Fr, X, Y, Z, Piece } = K;
  const neg = (v) => V.mul(v, -1), num = (x) => typeof x === "number" && Number.isFinite(x), cm = (x) => +(x * 100).toFixed(2) + " cm";
  API.proportional = (base, ratio, { min = -Infinity, max = Infinity, step } = {}) => {
    if (!num(base) || !num(ratio)) throw new Error("Use proportional(gift.width, 0.16, { min: 0.02 }) to derive a dimension from another");
    if (min > max) throw new Error("proportional min exceeds max");
    const v = API.clamp(base * ratio, min, max);
    return step > 0 ? Math.round(v / step) * step : v;
  };
  const free = (p, who) => {
    if (!(p instanceof Piece)) throw new Error(who + " requires a part");
    p.open("resize");
    return p;
  };
  API.fitInside = (p, box, { padding = 0, preserveRatio = true, align } = {}) => {
    free(p, "First argument to fitInside");
    const room = !(box instanceof Piece) && Array.isArray(box?.size) && typeof box.fit === "function";
    if (!room && !(box instanceof Piece)) throw new Error("fitInside expects a part or a space returned by scene.between as its second argument");
    if (!(padding >= 0)) throw new Error("fitInside padding must be nonnegative (meters)");
    const inner = (room ? box.size : [box.width, box.height, box.depth]).map((x) => x - 2 * padding), own = [p.width, p.height, p.depth];
    const short = inner.findIndex((x) => !(x > 0));
    if (short >= 0) throw new Error("fitInside: no remaining " + ["width", "height", "depth"][short] + " after padding. Reduce padding");
    const k = own.map((x, i) => (x > 1e-9 ? inner[i] / x : 1));
    if (preserveRatio) p.grow(Math.min(...k));
    else p.grow(k);
    return room ? box.fit(p, { gap: padding }) : p.inside(box, align ?? {});
  };
  const MODES = ["equalGap", "equalCenter", "ends"];
  API.distribute = (list, { between, mode = "equalGap", margin = 0 } = {}) => {
    const l = K.flat(list);
    if (!l.length || l.some((p) => !(p instanceof Piece))) throw new Error("distribute expects a list of parts first");
    if (!Array.isArray(between) || between.length !== 2) throw new Error("Use distribute([a, b, c], { between: [leftWall.right, rightWall.left] })");
    if (!MODES.includes(mode)) throw new Error("distribute mode must be one of " + MODES.join(", "));
    const [a, b] = between.map((x) => K.spot(x, "mid0"));
    const plan = (space) => {
      const p = a.find(space).p, q = b.find(space).p, d = V.sub(q, p), long = V.len(d);
      if (!(long > 1e-6)) throw new Error("distribute endpoints coincide");
      const way = V.mul(d, 1 / long), wide = l.map((x) => { const e = Fr.dirBack({ ...Fr.ID, flip: x.flip }, way); return (x.sup(e) + x.sup(neg(e))) * x.size; });
      const sum = wide.reduce((s, x) => s + x, 0), left = long - sum - 2 * margin, n = l.length;
      if (left < -1e-6) throw new Error("distribute cannot fit total width " + cm(sum) + (margin ? " with end margins of " + cm(margin) : "") + " each into a span of " + cm(long));
      const gap = mode === "ends" ? (n > 1 ? left / (n - 1) : 0) : left / (n + 1);
      let at = margin + (mode === "ends" ? (n > 1 ? 0 : left / 2) : gap);
      return { p, way, spots: wide.map((w, i) => {
        if (mode === "equalCenter") return margin + (long - 2 * margin) * (i + 0.5) / n;
        const c = at + w / 2;
        at += w + gap;
        return c;
      }) };
    };
    l.forEach((p, i) => {
      p.open("distribute");
      const loose = !p.how;
      K.touch(p.parent);
      p.nudges.push((f) => {
        const { p: from, way, spots } = plan(p.parent), mid = Fr.point(f, p.mid), off = V.sub(from, mid);
        const along = V.mul(way, V.dot(off, way) + spots[i]), side = loose ? V.flat([off[0], 0, off[2]], way) : [0, 0, 0];
        return { ...f, t: V.add(V.add(f.t, along), side) };
      });
    });
    return list;
  };
})();
