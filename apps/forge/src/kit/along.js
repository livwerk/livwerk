"use strict";
(() => {
  const { V, Piece } = K;
  const OWN = ["path", "turns", "from", "to", "start", "wave", "waves", "count", "spacing", "offset", "avoid", "clear", "dense", "edge"];
  const turned = (a) => ((a % 360) + 360) % 360;
  const track = (p, o, who) => {
    const { path = "spiral", turns = 3, from = path === "ring" ? 0.5 : 0.12, to = 0.92, start = 0, wave = 0, waves = 0 } = o;
    if (Array.isArray(path) || path === "edge") {
      const l = path === "edge" ? p.outline(o.edge ?? "top").rim : path.map((q) => (q instanceof K.Spot || q instanceof K.Point ? K.glance(() => q.find(null).p) : q?.point ?? q));
      if (l.length < 2) throw new Error(who + " path requires at least two points");
      const closed = V.len(V.sub(l[0], l.at(-1))) < 1e-6, cut = [0];
      for (let i = 1; i < l.length; i++) cut.push(cut[i - 1] + V.len(V.sub(l[i], l[i - 1])));
      const at = (t) => {
        const s = t * cut.at(-1);
        let i = 1;
        while (i < cut.length - 1 && cut[i] < s) i++;
        return V.mix(l[i - 1], l[i], API.clamp((s - cut[i - 1]) / Math.max(1e-12, cut[i] - cut[i - 1]), 0, 1));
      };
      return { closed, n: API.clamp(l.length * 4, 64, 1200), find: (ts) => p.closestPoint(ts.map(at)) };
    }
    if (path !== "spiral" && path !== "ring") throw new Error(who + " path must be spiral, ring, edge or a list of points");
    for (const [k, v] of [["from", from], ["to", to]]) if (!(v >= 0 && v <= 1)) throw new Error(who + " " + k + " must be a fraction of the height from bottom to top (0 to 1)");
    const tall = K.glance(() => p.extent[1] * p.world().s), ring = path === "ring", all = ring ? 1 : turns;
    if (!(all > 0 && all <= 400)) throw new Error(who + " turns must be positive (total revolutions)");
    const spot = (t) => ({ height: tall * API.clamp((ring ? from : API.lerp(from, to, t)) + wave * API.cosd(360 * waves * (ring ? t : t * turns)), 0.002, 0.998), azimuth: start + 360 * all * t });
    return { closed: ring, n: API.clamp(Math.round(all * (waves ? Math.max(72, waves * 14) : 72)), 72, 2400), find: (ts) => p.surface(ts.map(spot)), azimuth: (t) => turned(start + 360 * all * t) };
  };
  const away = (list, pts, clear) => {
    if (!list.length) return pts.map(() => false);
    const all = list.map((q) => q.closestPoint(pts));
    return pts.map((_, i) => all.some((l) => l[i] && l[i].distance < clear));
  };
  K.alongPath = (p, o, who) => {
    const { count, spacing, offset = 0, dense = 0, clear = 0.02 } = o, way = track(p, o, who), n = way.n;
    if ((count === undefined) === (spacing === undefined)) throw new Error(who + " requires either count (instances) or spacing (meters), not both");
    if (count !== undefined && !(Number.isInteger(count) && count >= 0)) throw new Error(who + " count must be an integer");
    if (spacing !== undefined && !(spacing > 0)) throw new Error(who + " spacing must be positive (meters)");
    const avoid = K.flat(o.avoid).map((x) => (typeof x === "string" ? API.scene.get(x) : x));
    const ts = Array.from({ length: n + 1 }, (_, i) => i / n), hits = way.find(ts), have = hits.filter(Boolean).length;
    if (have < hits.length * 0.6) throw new Error(who + ": " + Math.round((1 - have / hits.length) * 100) + "% of the path misses the surface of " + K.say(p) + ". " + (K.missed?.() ?? "Change from, to or path"));
    const shut = away(avoid, hits.map((h) => h?.point ?? [1e9, 0, 0]), clear), sum = [0], bend = [];
    let long = 0;
    for (let i = 1; i <= n; i++) {
      const [a, b] = [hits[i - 1], hits[i]], open = a && b && !shut[i - 1] && !shut[i], d = open ? V.len(V.sub(b.point, a.point)) : 0;
      bend.push(open && d > 1e-9 ? Math.acos(API.clamp(V.dot(a.normal, b.normal), -1, 1)) / d : 0);
      long += d;
      sum.push(d);
    }
    if (!(long > 0)) throw new Error(who + ": avoid blocks the entire path. Reduce clear or change the path");
    const mean = bend.reduce((s, x) => s + x, 0) / Math.max(1, bend.filter((x) => x > 0).length) || 1;
    for (let i = 1; i <= n; i++) sum[i] = sum[i - 1] + sum[i] * (1 + Math.max(0, dense) * Math.min(4, bend[i - 1] / mean));
    const total = sum[n], many = count ?? Math.max(1, Math.round(long / spacing) + (way.closed ? 0 : 1));
    const seek = (s) => {
      let lo = 1, hi = n;
      while (lo < hi) { const m = (lo + hi) >> 1; if (sum[m] < s) lo = m + 1; else hi = m; }
      const w = sum[lo] - sum[lo - 1];
      return (lo - 1 + (w > 0 ? (s - sum[lo - 1]) / w : 0)) / n;
    };
    const at = Array.from({ length: many }, (_, i) => seek(total * (way.closed ? i / many : many === 1 ? 0.5 : i / (many - 1))));
    const big = K.glance(() => p.world().s), got = way.find(at), next = way.find(at.map((t) => (way.closed ? (t + 1e-3) % 1 : Math.min(1, t + 1e-3)))), prev = way.find(at.map((t) => (way.closed ? (t + 1 - 1e-3) % 1 : Math.max(0, t - 1e-3))));
    return at.map((t, i) => {
      const h = got[i];
      if (!h) return null;
      const point = V.add(h.point, V.mul(h.normal, offset)), dir = next[i] && prev[i] ? V.sub(next[i].point, prev[i].point) : [0, 0, 0], out = { point, normal: h.normal, tangent: V.norm(V.flat(dir, h.normal), K.tangent(h.normal)[0]), azimuth: way.azimuth?.(t) ?? 0, t, index: i, piece: h.piece };
      return Object.defineProperty(out, "of", { value: h.of && { piece: p, p: V.add(h.of.p, V.mul(h.of.n, offset / big)), n: h.of.n } });
    }).filter(Boolean);
  };
  API.along = (p, o, fn) => {
    if (!(p instanceof Piece)) throw new Error("Use along(tree, { path: \"spiral\", turns: 4, count: 80, offset: 0.02 }, (at, i) => ball({ radius: 0.02 }).center(at))");
    const who = "along " + K.say(p);
    if (typeof fn !== "function") throw new Error(who + " expects a function as its third argument: (at, i) => part. at contains point, normal, tangent and azimuth");
    const odd = Object.keys(o ?? {}).find((k) => !OWN.includes(k));
    if (odd) throw new Error(who + " does not recognize " + odd + ". Options: " + OWN.join(", "));
    return K.made("along", K.alongPath(p, o ?? {}, who).map((at, i) => fn(at, i)));
  };
})();
