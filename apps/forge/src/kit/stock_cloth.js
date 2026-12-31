"use strict";
(() => {
  const API = globalThis.__kit.api;
  const K = globalThis.__kit;
  const { KINDS, Stock, Cut, lin } = K.stocks;
  const AIR = 0.62, G = 9.81;
  const two = (x) => (Array.isArray(x) ? x : [x, x]);
  const yarn = (s) => { const e = two(s.ends), pile = s.pile > 0 ? 0.55 : 1; return 2 * Math.sqrt((s.weight * pile) / (100 * (e[0] + e[1])) / (Math.PI * AIR)); };
  const open = (s) => { const d = yarn(s) / 10; return two(s.ends).reduce((k, n) => k * Math.max(0, 1 - n * d), 1); };
  const bent = (weight, fall) => two(fall).map((f) => (weight / 1000) * G * (f / 1000) ** 3);
  const dull = (k, least) => +(least + (0.96 - least) * (1 - k)).toFixed(3);

  KINDS.weave = {
    own: ["weight", "fall", "ends", "over", "color", "pile", "thick", "slub", "stretch", "shear", "grip", "clear", "sheen", "seed", "wide", "long"],
    base: { weight: 280, fall: 25, ends: [14, 13], over: [1, 1], color: "#cfc4b2", pile: 0, slub: 0.3, grip: 0.3, sheen: 0, seed: 1, wide: 2800, long: 30000 },
    body(s) {
      const m = s.weight / 280, float = 2 / (s.over[0] + s.over[1]);
      return { weight: s.weight / 1000, bend: bent(s.weight, s.fall), shear: s.shear ?? 55 * m * float, pull: s.stretch === undefined ? 20000 * m : 40 / Math.max(0.002, s.stretch), thick: (s.thick ?? 1.8 * yarn(s) + s.pile) / 1000, grip: s.grip };
    },
    data(s, { polish = 0 } = {}) {
      const d = yarn(s) / 1000, c = lin(s.color), clear = s.clear ?? open(s), floats = s.over[0] + s.over[1], nap = s.pile > 0 && s.pile < 4;
      const set = { "surf.metal": 0, "surf.rough": dull(Math.max(polish, s.sheen), 0.3), "spec.strength": +(0.25 + 0.5 * s.sheen).toFixed(3), "weave.size": d, "weave.kind": s.sheen > 0.6 && floats > 3 ? 2 : floats > 2 ? 1 : 0, "weave.aniso": s.sheen * 0.8, "weave.depth": 0.45 + 0.6 * s.slub };
      if (clear > 0.01 && !s.pile) Object.assign(set, { "linen.metres": 1, "linen.thread": d * (1 + 0.6 * s.slub), "linen.through": c.map((x) => +Math.min(0.9, clear * 1.6 + 0.35 * x * Math.sqrt(clear)).toFixed(3)) });
      if (nap) Object.assign(set, { "weave.size": 0, "nap.much": Math.min(1.2, 0.35 + 0.22 * s.pile), "nap.size": 0.12 });
      if (s.pile >= 4) Object.assign(set, { "weave.size": 0, "pile.deep": s.pile / 1000, "pile.grain": Math.max(0.002, d * 3), "pile.metres": 1 });
      return { color: s.color, set };
    },
    roll: (s) => [s.wide / 1000, s.long / 1000],
  };
  KINDS.hide = {
    own: ["grain", "deep", "thick", "fall", "color", "seed", "stretch", "grip", "size"],
    base: { grain: 1.1, deep: 0.5, thick: 1.2, fall: 48, color: "#5a3a24", seed: 1, grip: 0.45, size: [2200, 1900] },
    body: (s) => ({ weight: s.thick * 0.86, bend: bent(s.thick * 860, s.fall), shear: 900 * s.thick, pull: s.stretch === undefined ? 40000 * s.thick : 40 / Math.max(0.002, s.stretch), thick: s.thick / 1000, grip: s.grip }),
    data: (s, { polish = 0.35, coat = 0.15 } = {}) => ({ color: s.color, set: { "surf.metal": 0, "surf.rough": dull(polish, 0.22), "spec.strength": 0.8, "surf.coat": coat, "surf.coat_rough": +(0.45 - 0.3 * polish).toFixed(3), "weave.size": s.grain / 1000, "weave.kind": 3, "weave.depth": s.deep } }),
    roll: (s) => s.size.map((x) => x / 1000),
  };

  const mat = Object.getOwnPropertyDescriptor(Cut.prototype, "mat").get, made = new Map();
  Object.defineProperty(Cut.prototype, "mat", {
    get() {
      const kind = KINDS[this.stock.kind];
      if (!kind.roll) return mat.call(this);
      const key = "布_" + this.stock.key + "_" + K.short(JSON.stringify(this.finish));
      if (!made.has(key)) {
        const { color, set } = kind.data(this.stock.spec, this.finish);
        made.set(key, API.forge.call("mat.set", { name: key, color, two_sided: true, set }));
      }
      return key;
    },
  });
  Cut.prototype.sheet = function (w, h) {
    const kind = KINDS[this.stock.kind], who = "裁片";
    if (!kind.roll) throw new Error(who + "要从布或皮上裁");
    const a = this.how.turn ?? 0, size = [this.how.w ?? w, this.how.h ?? h], c = Math.abs(API.cosd(a)), s = Math.abs(API.sind(a));
    K.stocks.fits(who, [size[0] * c + size[1] * s, size[0] * s + size[1] * c], kind.roll(this.stock.spec));
    return { size, cloth: this.stock.body(), mat: this.mat };
  };
  for (const kind of ["weave", "hide"]) API[kind] = (o = {}) => { const odd = Object.keys(o).find((k) => !KINDS[kind].own.includes(k)); if (odd) throw new Error(kind + " 不认识 " + odd + ":有 " + KINDS[kind].own.join("、")); return new Stock(kind, { ...KINDS[kind].base, ...o }); };
})();
