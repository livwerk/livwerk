"use strict";
(() => {
  const { Fr } = K;
  const list = new Map();
  const pathOf = (p) => {
    let q = p;
    while (q.shell) q = q.kids[0];
    if (!q.path || q.kind !== "limb" && !q.pinned) return null;
    const f = q.world(), pts = q.path().map((x) => Fr.point(f, x)), step = Math.max(1, Math.floor(pts.length / 400));
    return pts.filter((_, i) => i % step === 0 || i === pts.length - 1);
  };
  const long = (pts) => pts.reduce((s, q, i) => s + (i ? K.V.len(K.V.sub(q, pts[i - 1])) : 0), 0);
  API.draw = (who, o = {}) => {
    K.known(o, ["at", "for", "ease", "from"], "draw");
    const all = K.cast(who, "draw expects a tube, limb or any part: draw(line, { at: 0.5, for: 2 })"), from = o.from ?? "bottom", at = (o.at ?? 0) + K.since, secs = o.for ?? 1.5;
    if (!K.WORDS[from]) throw new Error("draw from must be a side such as bottom, left or front, got " + JSON.stringify(from));
    if (!Number.isFinite(at) || !(secs > 0)) throw new Error("draw at and for must be seconds (for must be positive)");
    const ease = K.ease(o.ease ?? (all.length > 1 ? "linear" : undefined), "draw"), parts = all.flatMap(K.leavesOf).map((p) => { K.touch(p); const path = pathOf(p); return { p, path, size: path ? long(path) : K.box(p).hi[1] - K.box(p).lo[1] }; }), whole = parts.reduce((s, x) => s + x.size, 0);
    let done = 0;
    for (const x of parts) {
      const a = done / whole, b = (done += x.size) / whole;
      list.set(x.p, { ...x, at, to: at + secs, axis: K.V.mul(K.WORDS[from], -1), k: (t) => API.clamp((ease(API.clamp((t - at) / secs, 0, 1)) - a) / (b - a), 0, 1) });
    }
    K.turnover();
    return who;
  };
  K.drawn = (q) => list.has(q);
  K.drawEnd = () => [...list.values()].reduce((m, x) => Math.max(m, x.to), 0);
  K.drawList = () => [...list.values()].map((x) => ({ who: x.p, what: "draw", at: x.at, to: x.to }));
  K.draws = (from, to, fps) => [...list.values()].filter((x) => x.p.ids).map((x) => ({
    ids: x.p.ids, from, fps, ...(x.path ? { path: x.path, tip: Math.max(...[].concat(K.core(x.p).spec.r ?? 0.005)) * 1.6 } : { axis: x.axis }),
    set: { k: Array.from({ length: Math.max(1, Math.round((to - from) * fps)) + 1 }, (_, i) => [Math.round(x.k(from + i / fps) * 1e6) / 1e6]) },
  }));
})();
