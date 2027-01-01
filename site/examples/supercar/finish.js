import { fabric, hide, look } from "livwerk"

const shade = (hex, k) =>
  "#" +
  [1, 3, 5]
    .map((i) =>
      Math.round(Math.min(255, parseInt(hex.slice(i, i + 2), 16) * k))
        .toString(16)
        .padStart(2, "0"),
    )
    .join("")
const weave = fabric({ name: "carbon", color: "#464645", weft: "#060606", thread: 4, twill: 2, gap: 0.05, bump: 0.05, metal: 1 })

const lamp = (name, color, power, rough = 0.35) => look({ name, color, rough, glow: { color, power } })
const metal = (name, color, rough, more) => look({ name, color, metal: 1, rough, ...more })
const plain = (name, color, rough, more) => look({ name, color, rough, ...more })
const nap = (name, color, pale, dark, sheen) =>
  look({
    name,
    color,
    rough: 1,
    sheen,
    on: [{ noise: 2.2, color: pale, mix: 0.45 }, { noise: 0.9, color: dark, mix: 0.4, bump: 0.05 }],
  })

export const finish = ({ paint = "#d3d5d8", accent = "#e9540a" } = {}) => ({
  paint: plain("paint", paint, 0.36, { coat: 1, coat_rough: 0.02 }),
  orange: plain("accent", accent, 0.32, { coat: 1, coat_rough: 0.04 }),
  carbon: weave.cut().polish(0.9).coat(),
  black: plain("black", "#070808", 0.55),
  gloss: plain("gloss", "#08090a", 0.12, { coat: 1, coat_rough: 0.03 }),
  deep: plain("deep", "#050506", 0.9),
  rubber: plain("rubber", "#0c0c0d", 0.8),
  mesh: plain("mesh", "#17181a", 0.38, { metal: 0.4, two_sided: true }),
  frit: plain("frit", "#060707", 0.35),
  label: plain("label", "#e8c21a", 0.5),
  stitch: plain("stitch", shade(accent, 1.12), 0.6),
  screen: plain("screen", "#050608", 0.14, { coat: 1, coat_rough: 0.03 }),

  steel: metal("steel", "#b9bcc0", 0.28),
  bright: metal("bright", "#9da0a3", 0.3),
  satin: metal("satin", "#4a4d52", 0.42),
  chrome: metal("chrome", "#cfd3d7", 0.12),
  mirror: metal("mirror", "#cfd4d8", 0.03),
  titan: metal("titanium", "#8b7f78", 0.3, { on: [{ noise: [120, 26], color: "#5d5a86", mix: 0.6 }] }),
  cast: metal("cast", "#a4a8ac", 0.46, { on: [{ noise: 1.6, color: "#8b8f94", mix: 0.4, bump: 0.05 }] }),
  gold: metal("foil", "#d3a548", 0.3, { on: [{ noise: 16, color: "#b88a30", mix: 0.35, bump: 0.8 }] }),
  radiator: look({ name: "radiator", color: "#2a2c2f", metal: 0.8, rough: 0.5, on: [{ grid: [40, 5], gap: 1.2, color: "#0b0c0d", bump: 1.2 }] }),
  hose: fabric({ name: "braid", color: "#6f7479", weft: "#3f4347", thread: 1.1, metal: 1 }).cut().polish(0.9),

  crinkle: hide({ name: "crinkle", color: shade(accent, 0.84), grain: 0.9, bump: 0.16 })
    .cut()
    .polish(0.3),
  crinkleBlack: hide({ name: "crinkle black", color: "#1d1f22", grain: 0.9, bump: 0.16 }).cut().polish(0.3),
  leather: hide({ name: "leather", color: "#2e3034", grain: 2.2 }).cut().polish(0.5),
  perf: look({ name: "perforated leather", color: "#050506", rough: 0.55, on: [{ grid: [5, 5], shift: 0.5, gap: 3.05, color: "#3c4046", mix: 1 }] }),
  alcantara: nap("alcantara", "#585b61", "#6a6e75", "#44474c", 0.5),
  headliner: nap("headliner", "#9a9ea6", "#949aa2", "#686c73", 0.5),
  suede: nap("suede", "#2c2e32", "#383a40", "#212327", 0.35),
  velour: nap("velour", "#3b3e43", "#52565d", "#2c2e32", 0.3),
  carpet: nap("carpet", "#26282b", "#383b40", "#17181a", 0.1),
  belt: fabric({ name: "belt", color: shade(accent, 0.97), weft: shade(accent, 0.79), thread: 1.6, bump: 0.12 }).cut(),

  glass: plain("glass", "#16241e", 0.01, { alpha: 0.2, coat: 1, coat_rough: 0.01, two_sided: true }),
  lens: plain("headlamp glass", "#27313a", 0.01, { alpha: 0.07, coat: 1, coat_rough: 0.01 }),
  lampLens: plain("projector glass", "#5d6b77", 0.02, { alpha: 0.1, coat: 1, coat_rough: 0.01 }),
  lampBody: plain("lamp body", "#0c0d0f", 0.22, { coat: 1, coat_rough: 0.05 }),
  amber: plain("amber lens", "#e07a0a", 0.1, { coat: 1, coat_rough: 0.03 }),
  tail: plain("tail lens", "#3a0508", 0.08, { coat: 1, coat_rough: 0.03 }),
  reflector: plain("reflector", "#a80f12", 0.12, { coat: 1 }),

  drl: lamp("daylight", "#f2f8ff", 7),
  beam: lamp("low beam", "#eef5ff", 16),
  turn: lamp("turn signal", "#d98a2a", 0.02),
  reverse: lamp("reverse light", "#eef2f5", 0.02),
  rain: lamp("rain light", "#ff1c10", 6),
  red: lamp("brake light", "#ff1c10", 6),
  dome: lamp("dome light", "#ffe2b8", 7),
  footlight: lamp("footwell light", "#ffa668", 14),
  ambient: lamp("ambient light", "#ff7420", 3.2),
  dim: lamp("screen gray", "#5b6672", 0.5),
  white: lamp("screen white", "#eef2f6", 1.8),
  hot: lamp("screen orange", "#ff6a14", 2.4),
  good: lamp("screen green", "#4fd08a", 1.8),
})
