"use strict";
(() => {
  const { V, Fr, Y, Piece, dim, designRule } = K;
  const paths = new WeakSet();
  const find = (x) => K.spot(x, "mid0").find(null).p;
  const route = (a, b, offset) => {
    const p = find(a), q = find(b);
    const span = V.len(V.flat(V.sub(q, p), Y));
    dim(span, "horizontal span");
    const at = (t) => {
      if (!Number.isFinite(t) || t < 0 || t > 1) throw new Error("Path fraction must be between 0 and 1");
      return V.add(V.mix(p, q, t), [0, offset(t, span), 0]);
    };
    const path = Object.freeze({
      span, at,
      tangent(t) { return V.norm(V.sub(at(Math.min(1, t + 0.00001)), at(Math.max(0, t - 0.00001)))); },
      sample({ count = 33 } = {}) {
        if (K.patternCount(count) < 2) throw new Error("Path sampling needs at least two points");
        return Array.from({ length: count }, (_, i) => at(i / (count - 1)));
      },
    });
    paths.add(path);
    return path;
  };
  API.parabola = (a, b, o = {}) => {
    K.options(o, ["sag", "rise"], "parabola");
    if (o.sag !== undefined && o.rise !== undefined) throw new Error("Choose sag or rise, not both");
    const h = o.sag === undefined ? dim(o.rise ?? 0, "rise", true) : -dim(o.sag, "sag", true);
    return route(a, b, (t) => 4 * h * t * (1 - t));
  };
  API.arc = (a, b, { rise }) => {
    const h = dim(rise, "arc rise");
    if (Math.abs(find(a)[1] - find(b)[1]) > 1e-8) throw new Error("arc requires level ends");
    const path = route(a, b, (t, s) => {
      const r = h / 2 + s * s / (8 * h), x = s * (t - 0.5);
      return h - x * x / (r + Math.sqrt(Math.max(0, r * r - x * x)));
    });
    if (h > path.span / 2) throw new Error("arc rise exceeds half the span");
    return path;
  };
  const asPath = (v) => paths.has(v) ? v : Array.isArray(v) && v.length === 2 ? API.parabola(...v) : null;
  const onRails = (o, fn) => {
    K.options(o, ["between", "count", "spacing", "ends", "match"], "row");
    const [a, b] = o.between.map(asPath);
    if (!a || !b || o.match !== "vertical" || typeof fn !== "function") throw new Error("Use match: vertical with two profile paths or endpoint pairs");
    const same = (u, v) => V.len(V.flat(V.sub(u, v), Y)) < 1e-7;
    const reverse = same(a.at(0), b.at(1));
    if (!same(a.at(0), b.at(+reverse)) || !same(a.at(1), b.at(+!reverse))) throw new Error("Vertical matching requires paths over the same horizontal span");
    if ((o.count === undefined) === (o.spacing === undefined)) throw new Error("Specify count or spacing");
    const ends = !!o.ends;
    const n = K.patternCount(o.count ?? Math.max(1, Math.round(a.span / dim(o.spacing, "spacing"))) + (ends ? 1 : 0));
    return Array.from({ length: n }, (_, i) => {
      const t = n === 1 ? 0.5 : ends ? i / (n - 1) : (i + 0.5) / n;
      const p = fn(a.at(t), i, b.at(reverse ? 1 - t : t));
      return p instanceof Piece ? designRule(p, "vertical", { index: i, count: n, fraction: t }, [], (part) => {
        const f = part.local(), d = Fr.dir(f, Y);
        if (part.path) {
          const pts = part.path();
          return V.len(V.flat(Fr.dir(f, V.sub(pts.at(-1), pts[0])), Y));
        }
        return V.len(V.flat(d, Y)) * part.height;
      }) : p;
    });
  };
  API.planks = (path, o) => {
    if (!paths.has(path)) throw new Error("planks needs an arc or parabola");
    const { count, width, gap = 0, follow = "tangent", thick = 0.04, name = "plank", ...style } = o;
    if (!["tangent", "level"].includes(follow)) throw new Error("Expected tangent or level");
    const pitch = path.span / K.patternCount(count), length = dim(pitch - dim(K.amount(gap, pitch, "planks"), "plank gap", true), "plank length");
    return Array.from({ length: count }, (_, index) => {
      const t = (index + 0.5) / count, d = path.tangent(t), z = V.norm(V.cross(d, Y));
      const up = follow === "level" ? Y : V.norm(V.cross(z, d));
      const m = Fr.basis(up, z), pos = V.sub(path.at(t), V.mul(up, thick / 2));
      const size = [length / V.len(V.flat(m[0], Y)), dim(thick, "thick"), dim(width, "width")];
      const p = API.box(name, { ...style, size }).place((me, rough) => ({ ...rough, m, t: pos }), "place plank");
      return designRule(p, "planks", { index, count, follow, gap });
    });
  };
  K.constructors.push(() => {
    const row = API.row;
    API.row = (o, ...args) => o?.match === "vertical" ? onRails(o, ...args) : row(o, ...args);
  });
})();
