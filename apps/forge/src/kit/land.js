"use strict";
(() => {
  const NUM = { size: [1, 20000], cells: [16, 1024], seed: [0, 1e9], height: [0, 5000], rough: [0, 1], erode: [0, 3], sea: [-1e4, 1e4], snow: [-1e4, 1e5] };
  const KEYS = [...Object.keys(NUM), "shape", "hold", "grass", "rock", "sand", "key", "tags"];
  const vec = (v, who) => { if (!Array.isArray(v) || v.length !== 3 || !v.every(Number.isFinite)) throw new Error(who + " must be a point [x, y, z], got " + K.lit(v)); return v; };
  API.waterfall = (name, o = {}) => {
    if (typeof name !== "string" || !K.isPlain(o)) throw new Error('waterfall expects a name and two ends: waterfall("fall", { from: [0, 9, 0], to: [2, 0, 0], width: 2 })');
    K.known(o, ["from", "to", "width", "spread", "seed"], "waterfall");
    const from = vec(o.from, "waterfall from"), to = vec(o.to, "waterfall to"), { width = 1.5, spread = 1.35, seed = 1 } = o, drop = from[1] - to[1];
    if (!(drop > 0)) throw new Error("waterfall from must be higher than to");
    const ahead = [to[0] - from[0], to[2] - from[2]], long = Math.hypot(...ahead), way = long > 1e-6 ? ahead.map((v) => v / long) : [0, 1], across = [way[1], -way[0]], secs = Math.sqrt(2 * drop / 9.81), rows = 48, cols = 40, pos = [], uv = [], tris = [];
    for (let j = 0; j <= rows; j++) for (let i = 0; i <= cols; i++) {
      const t = j / rows, u = i / cols - 0.5, k = (Math.sin(u * 23 + seed * 7 + t * 2) + Math.sin(u * 51 + seed * 3 - t * 3) * 0.6) * 0.6 * (0.25 + t) * width * 0.16, a = u * width * (1 + (spread - 1) * t), b = long * t + k;
      pos.push([from[0] + across[0] * a + way[0] * b, from[1] - drop * t * t, from[2] + across[1] * a + way[1] * b]), uv.push([u + 0.5, t * secs]);
      if (i < cols && j < rows) { const p = j * (cols + 1) + i, q = p + cols + 1; tris.push(p, q, q + 1, p, q + 1, p + 1); }
    }
    return API.solid(name, { pos, tris, uv, crease: 180 }, { float: true, through: true, mat: API.look({ name: "waterfall", color: "#dfeaed", rough: 0.25, alpha: 0.72, two_sided: true }) }).pin([0, 0, 0], { by: "origin" });
  };
  API.sprout = (who, o = {}) => {
    K.known(o, ["at", "for"], "sprout");
    const at = o.at ?? 0, secs = o.for ?? 6;
    for (const p of K.cast(who, "sprout expects a tree: sprout(tree, { for: 6 })")) {
      const ages = K.facesOf(p).filter((n) => /^grow\d+$/.test(n)).sort((a, b) => a.slice(4) - b.slice(4)), when = (k) => at + secs * k / ages.length;
      if (!ages.length) throw new Error(K.say(p) + " has no ages to grow through. Build the tree with livwerk.mesh.tree({ …, grow: 8 })");
      API.keys(p, { face: Object.fromEntries(ages.map((n, k) => [n, [...(k ? [[when(k - 1), 0]] : []), [when(k), 1], [when(k + 1), 0]]])) });
    }
    return who;
  };
  API.land = (name, o = {}) => {
    if (typeof name !== "string" || !K.isPlain(o)) throw new Error('land expects a name and settings: land("hills", { size: 200, height: 24, shape: "island" })');
    const odd = Object.keys(o).find((k) => !KEYS.includes(k));
    if (odd) throw new Error("land does not recognize " + odd + ". Options: " + KEYS.join(", "));
    for (const [k, [lo, hi]] of Object.entries(NUM)) if (o[k] !== undefined && !(Number.isFinite(o[k]) && o[k] >= lo && o[k] <= hi)) throw new Error("land " + k + " must be a number from " + lo + " to " + hi + ", got " + K.lit(o[k]));
    const hold = (o.hold ?? []).map((h) => {
      if (!K.isPlain(h) || !Array.isArray(h.at) || h.at.length !== 2 || !(h.radius > 0)) throw new Error("land hold expects level places: hold: [{ at: [x, z], radius: 6, y: 3, blend: 5 }]");
      return [h.at[0], h.at[1], h.radius, h.blend ?? h.radius, ...(h.y === undefined ? [] : [h.y])];
    });
    const id = K.fresh("_land"), quiet = K.quiet, size = o.size ?? 200, tall = o.height ?? 24, { key, tags, ...rest } = o;
    K.quiet = true;
    API.forge.call("mat.set", { name: "terrain", color: "#ffffff", set: { "surf.rough": 0.95 } });
    const { n, step, level } = API.forge.call("mesh.land", JSON.parse(JSON.stringify({ ...rest, hold, id, mat: "terrain" })));
    K.quiet = quiet;
    const p = K.make(name, "mesh", { id, box: [[-size / 2, (o.sea ?? 0) - tall * 0.5, -size / 2], [size / 2, (o.sea ?? 0) + tall * 1.3, size / 2]] }, { mat: { mat: "terrain" }, float: true, through: true, key, tags });
    p.own = true;
    p.pin([0, 0, 0], { by: "origin" });
    const at = (x, z) => {
      const u = Math.min(n - 1.001, Math.max(0, (x + size / 2) / step)), v = Math.min(n - 1.001, Math.max(0, (z + size / 2) / step)), i = Math.floor(u), j = Math.floor(v), a = u - i, b = v - j, k = j * n + i;
      return (level[k] * (1 - a) + level[k + 1] * a) * (1 - b) + (level[k + n] * (1 - a) + level[k + n + 1] * a) * b;
    };
    Object.defineProperty(p, "level", { value: at });
    Object.defineProperty(p, "slope", { value: (x, z) => Math.hypot(at(x + step, z) - at(x - step, z), at(x, z + step) - at(x, z - step)) / (2 * step) });
    return p;
  };
})();
