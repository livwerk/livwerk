"use strict";
(() => {
  const { V, Fr, Piece, Spot } = K;
  const poly = (n, r) => Array.from({ length: n }, (_, i) => { const k = r(i); return [k * API.sind(360 * i / n), k * API.cosd(360 * i / n)]; });
  const MOTIF = {
    star: () => poly(10, (i) => (i % 2 ? 0.42 : 1)),
    dot: () => poly(20, () => 1),
    diamond: () => [[0, 1], [0.62, 0], [0, -1], [-0.62, 0]],
    cross: () => [[0.3, 1], [0.3, 0.3], [1, 0.3], [1, -0.3], [0.3, -0.3], [0.3, -1], [-0.3, -1], [-0.3, -0.3], [-1, -0.3], [-1, 0.3], [-0.3, 0.3], [-0.3, 1]],
    snow: () => poly(24, (i) => (i % 4 === 0 ? 1 : i % 4 === 2 ? 0.52 : 0.3)),
    leaf: () => Array.from({ length: 20 }, (_, i) => { const t = i / 20 * 360; return [0.46 * API.sind(t) * (1 - 0.25 * API.cosd(t)), API.cosd(t)]; }),
    heart: () => Array.from({ length: 28 }, (_, i) => { const t = 360 * i / 28; return [API.sind(t) ** 3 * 0.96, (13 * API.cosd(t) - 5 * API.cosd(2 * t) - 2 * API.cosd(3 * t) - API.cosd(4 * t)) / 16.5]; }),
  };
  const MODES = ["print", "emboss", "engrave", "inlay", "cutout", "decal", "stitch"], LAYOUTS = ["grid", "diamond", "brick", "row", "ring", "scatter"];
  const cells = (layout, [w, h], [sx, sy], half, seed) => {
    const line = (long, step) => { const n = Math.max(0, Math.floor((long - 2 * half) / step + 1e-6) + 1); return Array.from({ length: long < 2 * half - 1e-9 ? 0 : n }, (_, i) => (i - (n - 1) / 2) * step); };
    if (layout === "ring") {
      const r = Math.min(w, h) / 2 - half, n = r > 0 ? Math.max(1, Math.floor(2 * Math.PI * r / sx)) : 0;
      return Array.from({ length: n }, (_, i) => [r * API.sind(360 * i / n), r * API.cosd(360 * i / n), 360 * i / n]);
    }
    if (layout === "scatter") {
      const out = [], want = Math.floor(w * h / (sx * sy) * 0.7);
      for (let i = 0; out.length < want && i < want * 60; i++) {
        const p = [(API.rand(seed * 7919 + i * 2) - 0.5) * (w - 2 * half), (API.rand(seed * 7919 + i * 2 + 1) - 0.5) * (h - 2 * half), API.rand(seed * 104729 + i) * 360];
        if (out.every((q) => Math.hypot(q[0] - p[0], q[1] - p[1]) >= Math.min(sx, sy) * 0.72)) out.push(p);
      }
      return out;
    }
    if (layout === "row") return line(w, sx).map((x) => [x, 0, 0]);
    const rows = line(h, layout === "diamond" ? sy / 2 : sy);
    return rows.flatMap((y, j) => (layout === "grid" || j % 2 === 0 ? line(w, sx) : line(w - sx, sx)).map((x) => [x, y, 0]));
  };
  const stitched = (piece, side, o, who) => {
    const { size = 0.012, spacing = size * 1.8, margin = size * 0.6, mat: m, name = "Stitch" } = o, step = [].concat(spacing)[0];
    const edge = piece.outline(side).offset(-margin), n = Math.max(3, Math.round(edge.length / step)), pts = edge.sample({ count: n * 2 });
    if (n > 4000) throw new Error(who + ": would require " + n + " stitches. Increase spacing");
    return API.group(name, Array.from({ length: n }, (_, i) => {
      const a = pts[i * 2], b = pts[(i * 2 + 1) % pts.length], c = V.mul(V.add(a, b), 0.5), d = V.mul(V.norm(V.sub(b, a)), size / 2), r = size * 0.11, up = V.mul(edge.normal, r * 1.1);
      return API.limb("针脚", [V.sub(c, d), V.add(V.mix(V.sub(c, d), c, 0.35), up), V.add(V.mix(V.add(c, d), c, 0.35), up), V.add(c, d)], { radius: r, mat: m, segs: 8 });
    }), { float: true });
  };
  API.pattern = (target, o = {}) => {
    const spot = target instanceof Piece ? target.front : target;
    if (!(spot instanceof Spot) || !(spot.piece instanceof Piece)) throw new Error("Use pattern(gift.front, { motif: \"star\", size: 0.05, spacing: 0.15, layout: \"diamond\" })");
    const p = spot.piece, who = "pattern " + K.say(p), { mode = "emboss", layout = "grid", motif = "dot", seed = 1, turn = 0, margin = 0, area, avoid, name = "Pattern" } = o;
    if (!MODES.includes(mode)) throw new Error(who + " mode must be one of " + MODES.join(", "));
    if (!LAYOUTS.includes(layout)) throw new Error(who + " layout must be one of " + LAYOUTS.join(", "));
    const side = ["top", "bottom", "left", "right", "front", "back"].find((w) => V.dot(K.WORDS[w], spot.d) > 0.999);
    if (mode === "stitch") {
      if (!side) throw new Error(who + ": stitch follows a face boundary. Use pattern(bag.front, { mode: \"stitch\" })");
      return stitched(p, side, o, who);
    }
    const [U, W] = K.tangent(spot.d), span = (q, l) => K.glance(() => l.map((d) => q.sup(d) + q.sup(V.mul(d, -1)))), wide = span(p, [U, W, spot.d]), made = motif instanceof Piece ? Math.max(...span(motif, [[1, 0, 0], [0, 1, 0]])) : 0, size = o.size ?? (made || Math.min(wide[0], wide[1]) * 0.08);
    const step = o.spacing === undefined ? [size * 2.2, size * 2.2] : Array.isArray(o.spacing) ? o.spacing : [o.spacing, o.spacing];
    if (!(size > 0) || !step.every((x) => x > 0)) throw new Error(who + " size and spacing must be positive (meters)");
    const room = (area ?? [wide[0], wide[1]]).map((x) => x - 2 * margin);
    let list = cells(layout, room, step, size / 2, seed);
    if (list.length > 3000) throw new Error(who + ": would place " + list.length + " instances. Increase spacing");
    const block = K.flat(avoid);
    if (block.length && list.length) {
      const pts = list.map(([u, v]) => K.glance(() => spot.slide({ u, v }).find(null).p)), near = block.map((b) => b.closestPoint(pts));
      list = list.filter((_, i) => near.every((l) => !l[i] || l[i].distance > size * 0.5));
    }
    if (!list.length) throw new Error(who + ": no instance fits. Available face dimensions: " + room.map((x) => +x.toFixed(3)).join(" × ") + " m. Reduce size or margin");
    if (made) motif.guide();
    const one = made ? () => { const q = motif.clone(); if (Math.abs(size / made - 1) > 1e-6) q.grow(size / made); return o.mat ? q.look(o.mat) : q; } : motif, flat = made && span(motif, [[0, 0, 1]])[0] < made * 0.25, own = typeof one === "function", shape = own ? null : (typeof motif === "string" ? MOTIF[motif]?.() : motif);
    if (!own && !Array.isArray(shape)) throw new Error(who + " motif must be one of " + Object.keys(MOTIF).join(", ") + ", a loop of points, a part or (i) => part");
    const line = shape && (typeof motif === "string" ? shape.map(([x, y]) => [x * size / 2, y * size / 2]) : shape);
    const deep = o.depth ?? { emboss: size * 0.06, decal: 0.0004, print: 0.00015, engrave: size * 0.06, inlay: size * 0.06, cutout: wide[2] * 2 + 0.01 }[mode];
    const put = (thick, sink, mat) => list.map(([u, v, spin], i) => {
      const q = own ? one(i) : API.plate("Motif", line, { depth: thick, round: mode === "emboss" ? Math.min(thick * 0.3, size * 0.02) : 0, mat });
      if (!own || flat) [q, ...q.kids].forEach((x) => { x.slight = true; });
      return q.against(spot.slide({ u, v }), { follow: true, spin: spin + turn, sink });
    });
    if (mode === "cutout") return p.subtract(put(deep, deep / 2));
    if (mode === "engrave") return p.subtract(put(deep * 2, deep), o.mat ? { skin: o.mat } : {});
    if (mode === "inlay") {
      const fill = put(deep, deep - 0.00005, o.mat ?? API.mat.brass());
      p.subtract(put(deep * 2, deep));
      return API.group(name, fill, { through: true });
    }
    return API.group(name, put(deep, mode === "emboss" ? deep * 0.15 : 0, o.mat), { through: true });
  };
})();
