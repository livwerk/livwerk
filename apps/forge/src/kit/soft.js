"use strict";
(() => {
  const { define } = K.stocks;
  const hex = (c, k) => "#" + [1, 3, 5].map((i) => Math.round(Math.min(255, parseInt(c.slice(i, i + 2), 16) * k)).toString(16).padStart(2, "0")).join(""), dyed = (c, k) => (typeof c === "string" ? hex(c, k) : c.map((x) => Math.min(1, x * k * k)));
  const LAY = ["to", "turn", "flip", "vee"];

  define("fabric", {
    own: ["name", "color", "thread", "weft", "twill", "gap", "slub", "bump", "metal", "soft", "game"],
    base: { color: "#b9b2a6", thread: 1.6 },
    cut: LAY,
    data: (s) => s,
    lay: (how) => (Object.keys(how).length ? how : undefined),
    mat({ stock: { spec: s }, finish: { polish = 1 / 3, sheen, coat } }) {
      if (s.twill !== undefined && !(Number.isInteger(s.twill) && s.twill !== 0 && Math.abs(s.twill) <= 8)) throw new Error("fabric twill must be an integer: 2 for 2×2 twill, 1 for plain weave, negative for the opposite diagonal");
      return K.surface({ kind: "fabric", name: s.name, color: s.color, metal: s.metal, rough: +(0.95 - 0.6 * polish).toFixed(3), sheen, ...(polish > 0.6 ? { aniso: +Math.min(1, polish).toFixed(3) } : {}), ...(coat ? { coat, coat_even: 1 } : {}), ...(s.soft && { soft: s.soft, soft_color: s.color, two_sided: true }), game: s.game, on: [{ weave: s.thread, twill: s.twill, gap: s.gap, vary: s.slub, color: s.weft, bump: s.bump }] }).mat;
    },
    saw: () => {},
  });
  define("hide", {
    own: ["name", "color", "grain", "bump", "vary", "game"],
    base: { color: "#4a2d1d", grain: 1.4, vary: 0.35 },
    cut: [],
    data: (s) => s,
    mat({ stock: { spec: s }, finish: { polish = 0.4, coat } }) {
      return K.surface({ kind: "hide", name: s.name, color: s.color, rough: +(0.75 - 0.5 * polish).toFixed(3), coat, game: s.game, on: [{ noise: [s.grain * 90, s.grain * 60], color: dyed(s.color, 0.8), mix: s.vary }, { noise: s.grain * 24, color: dyed(s.color, 1.16), mix: s.vary }, { hide: s.grain, color: dyed(s.color, 0.62), mix: +Math.min(1, 0.45 + s.vary * 0.6).toFixed(3), bump: s.bump ?? s.grain * 0.13, rough: +(0.9 - 0.4 * polish).toFixed(3) }] }).mat;
    },
    saw: () => {},
  });
})();
