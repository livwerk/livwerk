"use strict";
(() => {
  const read = (c) => [1, 3, 5].map((i) => parseInt(c.slice(i, i + 2), 16) / 255);
  const hex = (l) => "#" + l.map((x) => Math.round(API.clamp(x, 0, 1) * 255).toString(16).padStart(2, "0")).join("");
  const shade = (c, k, warm = 0) => hex(read(c).map((x, i) => x * k * (1 + warm * (1 - i))));
  const mix = (a, b, k) => hex(read(a).map((x, i) => API.lerp(x, read(b)[i], k)));
  const num = (x) => +x.toFixed(4);
  const part = (who, k, v, hi = 1) => { if (!(v >= 0 && v <= hi)) throw new Error(who + " " + k + " must be a number from 0 to " + hi); return v; };
  const WOOD = {
    oak: { sawn: 72, color: "#a8804f", ring: 2.6, contrast: 0.42, pore: 0.34, ray: 1, streak: 0.6, wave: 10 },
    walnut: { sawn: 76, color: "#5b3d2a", ring: 2.8, contrast: 0.48, pore: 0.26, ray: 0.3, streak: 0.8, wave: 14, red: 0.1 },
    maple: { color: "#cfae7f", ring: 1.9, contrast: 0.16, pore: 0.07, ray: 0.7, streak: 0.45, vary: 0.3, wave: 6 },
    pine: { sawn: 84, color: "#c9a26e", ring: 5.2, contrast: 0.36, pore: 0.06, streak: 0.35, vary: 0.5, wave: 12 },
    cherry: { sawn: 78, color: "#95552f", ring: 2.1, contrast: 0.24, pore: 0.09, ray: 0.6, streak: 0.5, wave: 10, red: 0.25 },
    mahogany: { color: "#6b3220", ring: 2.4, contrast: 0.26, pore: 0.22, streak: 0.8, wave: 6, red: 0.35 },
    teak: { sawn: 64, color: "#8f6233", ring: 2.2, contrast: 0.42, pore: 0.24, streak: 0.9, wave: 12 },
    ash: { sawn: 80, color: "#c3a47a", ring: 3.4, contrast: 0.36, pore: 0.24, streak: 0.6, wave: 12 },
    birch: { color: "#d4b88d", ring: 2.2, contrast: 0.1, pore: 0.07, streak: 0.4, vary: 0.25, wave: 9 },
    ebony: { color: "#241a15", ring: 1.5, contrast: 0.34, pore: 0.1, streak: 1, wave: 5 },
  };
  const timber = (kind) => ({
    own: ["color", "ring", "contrast", "finish", "seed", "grain"],
    make: ({ finish = "satin", grain, ...o }) => {
      const how = { raw: [0.06, 0], satin: [0.36, 0], oiled: [0.55, 0], lacquered: [0.72, 0.85] }[finish];
      if (!how) throw new Error("mat." + kind + " finish must be raw, satin, oiled or lacquered");
      const { sawn, ...tree } = WOOD[kind], blank = API.wood({ ...tree, ...o }).cut(grain === undefined ? {} : { grain });
      if (sawn) blank.how.sawn = sawn;
      const c = blank.polish(how[0]);
      return how[1] ? c.coat(how[1]).fill(0.7) : c;
    },
  });
  const surface = (kind, spec) => K.surface({ kind, ...spec });
  const KINDS = {
    ...Object.fromEntries(Object.keys(WOOD).map((k) => [k, timber(k)])),
    leather: {
      own: ["color", "grain", "polish", "age"],
      make: ({ color = "#6b3f22", grain = 1.3, polish = 0.45, age = 0.35 }) => API.hide({ color, grain, vary: num(0.25 + 0.5 * part("mat.leather", "age", age)) }).cut().polish(polish),
    },
    suede: {
      own: ["color"],
      make: ({ color = "#9b7a55" }) => surface("suede", { name: "suede " + color, color, rough: 1, sheen: mix(shade(color, 0.5), "#ffffff", 0.12), on: [{ noise: [26, 44], color: shade(color, 0.8), mix: 0.4 }, { noise: [5, 9], color: shade(color, 1.14), mix: 0.34 }, { noise: [0.35, 0.9], color: shade(color, 0.7), mix: 0.45, bump: 0.1 }] }),
    },
    concrete: {
      own: ["color", "finish", "pores", "seed"],
      make: ({ color = "#a19d95", finish = "smooth", pores = 0.45, seed = 1 }) => {
        part("mat.concrete", "pores", pores);
        if (finish === "formed") return API.cast({ color, seed, pits: num(pores * 0.5), pock: num(pores) }).cut();
        if (finish !== "smooth" && finish !== "polished") throw new Error("mat.concrete finish must be smooth, polished or formed (formwork joints and tie holes, for walls)");
        const shine = finish === "polished";
        return surface("concrete", {
          name: "concrete " + finish + " " + color, color, seed, rough: shine ? 0.34 : 0.86, coat: shine ? 0.25 : undefined, coat_rough: shine ? 0.18 : undefined, size: 2048,
          on: [
            { noise: [420, 300], color: shade(color, 0.8, 0.02), mix: 0.55, rough: shine ? 0.46 : 0.92 }, { noise: [110, 150], color: shade(color, 1.16), mix: 0.42, amount: 0.42 }, { noise: [34, 42], color: shade(color, 0.84), mix: 0.3 },
            { noise: [9, 11], color: shade(color, 0.9), mix: 0.3 }, { cement: 5.5, amount: pores, color: shade(color, 0.5), mix: 0.8, bump: shine ? 0.7 : 1.5, rough: 0.95, vary: 0.07 },
          ],
        });
      },
    },
    terrazzo: {
      own: ["color", "chips", "size", "seed"],
      make: ({ color = "#d9d4ca", chips = ["#a89f94", "#6f6862", "#c98f6b", "#efe9de", "#4b5a55"], size = 14, seed = 1 }) => surface("terrazzo", {
        name: "terrazzo " + color, color, seed, rough: 0.26, coat: 0.35, coat_rough: 0.08, size: 2048,
        on: [{ noise: [60, 80], color: shade(color, 0.93), mix: 0.5 }, { noise: [1.4, 1.6], color: shade(color, 0.78), mix: 0.35 }, { grain: [num(size * 0.16), size], color: [].concat(chips), amount: 0.62, mix: 0.94, vary: 0.12 }],
      }),
    },
    marble: {
      own: ["color", "vein", "contrast", "polish", "seed"],
      make: ({ color = "#e9e5dd", vein = "#857b72", contrast = 0.5, polish = 0.85, seed = 1 }) => API.stone({ color, dye: vein, contrast, seed, vein: 5, gap: 110 }).cut().polish(polish),
    },
    granite: {
      own: ["color", "grain", "polish", "seed"],
      make: ({ color = "#9a8f88", grain = 3.4, polish = 0.75, seed = 1 }) => surface("granite", {
        name: "granite " + color, color, seed, rough: num(0.7 - 0.55 * part("mat.granite", "polish", polish)), coat: num(0.45 * polish), coat_rough: 0.08, size: 2048,
        on: [
          { noise: [70, 90], color: shade(color, 0.86), mix: 0.4 }, { grain: [num(grain * 0.5), num(grain * 1.5)], color: [shade(color, 1.28), shade(color, 1.12, 0.05), shade(color, 0.82), mix(color, "#efe9e2", 0.6)], amount: 0.8, mix: 0.85, vary: 0.14 },
          { grain: [num(grain * 0.35), num(grain * 0.8)], color: ["#2a2826", "#3a3734", "#4c4741"], amount: 0.3, mix: 0.88, vary: 0.2 }, { noise: num(grain * 0.24), color: shade(color, 0.72), mix: 0.3 },
        ],
      }),
    },
    stone: {
      own: ["color", "seed"],
      make: ({ color = "#8d8a83", seed = 1 }) => surface("stone", {
        name: "stone " + color, color, seed, rough: 0.9, size: 2048,
        on: [
          { noise: [260, 180], color: shade(color, 0.66), mix: 0.6, bump: 5 }, { noise: [90, 60], color: shade(color, 1.34), mix: 0.55, amount: 0.45, bump: 3 }, { noise: [300, 26], color: mix(color, "#8a6f4f", 0.4), mix: 0.4, amount: 0.35 },
          { noise: [24, 18], color: shade(color, 0.7), mix: 0.45, bump: 1.6 }, { crack: 240, amount: 0.45, color: shade(color, 0.36), mix: 0.8, bump: 3 }, { grain: [2, 6], color: [shade(color, 1.4), shade(color, 0.5)], amount: 0.3, mix: 0.7 },
        ],
      }),
    },
    terracotta: {
      own: ["color", "seed"],
      make: ({ color = "#b5653f", seed = 1 }) => surface("terracotta", {
        name: "terracotta " + color, color, seed, rough: 0.92,
        on: [{ noise: [150, 90], color: shade(color, 0.84), mix: 0.42 }, { noise: [90, 46], color: mix(color, "#e8c7a8", 0.3), mix: 0.22 }, { noise: [13, 9], color: shade(color, 0.9), mix: 0.22 }, { noise: [60, 1.4], color: shade(color, 0.88), mix: 0.3, bump: 0.08 }, { cement: 1.7, amount: 0.16, color: shade(color, 0.55), mix: 0.7, bump: 0.35, vary: 0.06 }],
      }),
    },
    linen: {
      own: ["color", "thread"],
      make: ({ color = "#cfc3ac", thread = 0.7 }) => API.fabric({ color, thread, slub: 0.22, gap: num(thread * 0.12), weft: shade(color, 0.72) }).cut().polish(0.06),
    },
    denim: {
      own: ["color", "thread"],
      make: ({ color = "#26364f", thread = 0.62 }) => surface("denim", { name: "denim " + color, color, rough: 0.97, sheen: shade(color, 0.35), on: [{ noise: [120, 160], color: shade(color, 1.5), mix: 0.28 }, { noise: [1.6, 34], color: shade(color, 1.45), mix: 0.34 }, { weave: thread, twill: 3, vary: 0.24, color: mix(color, "#dcdcd6", 0.62), bump: num(thread * 0.16), gap: num(thread * 0.24) }, { noise: [0.4, 0.9], color: shade(color, 1.9), mix: 0.22 }] }),
    },
    wool: {
      own: ["color", "thread"],
      make: ({ color = "#857b6e", thread = 1.1 }) => surface("wool", { name: "wool " + color, color, rough: 1, sheen: mix(shade(color, 0.5), "#ffffff", 0.14), on: [{ noise: [30, 46], color: shade(color, 0.84), mix: 0.4 }, { weave: thread, twill: 2, vary: 0.14, color: shade(color, 0.7), bump: num(thread * 0.1) }, { noise: [0.7, 0.24], color: shade(color, 1.35), mix: 0.55, bump: 0.13 }, { noise: [0.3, 1.1], color: shade(color, 0.62), mix: 0.5, bump: 0.1 }] }),
    },
    paper: {
      own: ["color"],
      make: ({ color = "#efe8da" }) => surface("paper", { name: "paper " + color, color, rough: 0.96, soft: 0.25, soft_color: color, on: [{ noise: [3, 4], color: shade(color, 0.94), mix: 0.5, bump: 0.05 }, { noise: [0.4, 2.2], color: shade(color, 0.88), mix: 0.4, bump: 0.03 }] }),
    },
    carPaint: {
      own: ["color", "flake"],
      make: ({ color = "#9c1f22", flake = 0.5 }) => surface("carPaint", { name: "carPaint " + color, color, metal: num(0.15 + 0.5 * part("mat.carPaint", "flake", flake)), rough: 0.34, coat: 1, coat_rough: 0.03, coat_even: 1, on: flake > 0 ? [{ noise: 0.5, color: mix(color, "#ffffff", 0.4), mix: num(0.4 * flake), bump: num(0.03 * flake) }] : undefined }),
    },
    water: {
      own: ["tint", "clarity", "ripple", "size", "seed"],
      make: ({ tint = "#a9dedb", clarity = 3, ripple = 0.15, size = 180, seed = 1 }) => {
        if (!(clarity > 0)) throw new Error("mat.water clarity is how many meters you can see into the water: 0.3 murky, 2 a pond, 20 a clear sea");
        part("mat.water", "ripple", ripple);
        const absorb = read(tint).map((x) => num(Math.min(400, -Math.log(API.clamp(x ** 2.2, 0.004, 0.98)) / clarity)));
        return surface("water", { name: ["water", tint, clarity, ripple].join(" "), color: "#ffffff", rough: 0.02, seed, "surf.absorb": absorb, clear: 1, ior: 1.33, ...(ripple ? { on: [{ ripple: size, bump: num(size * 0.1 * ripple), amount: 0.45, mix: 0 }], size: 1024 } : {}) });
      },
    },
    jelly: {
      own: ["color", "clarity", "rough"],
      make: ({ color = "#e0432f", clarity = 0.05, rough = 0.05 }) => {
        if (!(clarity > 0)) throw new Error("mat.jelly clarity is the thickness in meters that shows the full color: 0.02 dense, 0.05 a pudding, 0.2 pale");
        return surface("jelly", { name: ["jelly", color, clarity].join(" "), color: "#ffffff", rough, clear: 1, ior: 1.35, "surf.absorb": read(color).map((x) => num(Math.min(400, -Math.log(API.clamp(x ** 2.2, 0.004, 0.98)) / clarity))) });
      },
    },
    ice: {
      own: ["tint", "frost", "cracks", "seed"],
      make: ({ tint = "#cfeaf2", frost = 0.25, cracks = 0.5, seed = 1 }) => surface("ice", {
        name: ["ice", tint, frost, cracks].join(" "), color: "#f4fafc", seed, rough: num(0.03 + 0.35 * part("mat.ice", "frost", frost)), clear: num(0.97 - 0.3 * frost), ior: 1.31, "surf.absorb": read(tint).map((x) => num(-Math.log(API.clamp(x ** 2.2, 0.004, 0.98)) / 0.15)),
        on: [
          { noise: [46, 38], bump: 0.55, mix: 0 }, { crack: 58, gap: 0.5, amount: num(0.75 * part("mat.ice", "cracks", cracks)), bump: 0.5, color: "#ffffff", mix: 0.6, rough: 0.5 },
          { crack: 21, gap: 0.22, amount: num(0.4 * cracks), bump: 0.22, color: "#ffffff", mix: 0.5, rough: 0.5 }, { cement: 1.3, amount: num(0.2 + 0.4 * frost), bump: 0.35, color: "#ffffff", mix: 0.5, rough: 0.4, vary: 0 },
        ],
      }),
    },
  };
  K.matter = Object.fromEntries(Object.entries(KINDS).map(([name, { own, make }]) => [name, (o = {}) => {
    const odd = !K.isPlain(o) ? "this argument format" : Object.keys(o).find((x) => !own.includes(x));
    if (odd) throw new Error("mat." + name + " does not recognize " + odd + ". Options: " + own.join(", "));
    return make(o);
  }]));
})();
