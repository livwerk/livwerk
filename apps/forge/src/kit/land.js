"use strict";
(() => {
  const NUM = { size: [1, 20000], cells: [16, 1024], seed: [0, 1e9], height: [0, 5000], rough: [0, 1], erode: [0, 3], sea: [-1e4, 1e4], snow: [-1e4, 1e5] };
  const KEYS = [...Object.keys(NUM), "shape", "hold", "grass", "rock", "sand", "key", "tags"];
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
