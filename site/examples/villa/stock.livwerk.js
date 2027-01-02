import { cast, look, metal, plaster, porous, rock, stone, wood } from "livwerk"

export const walnut = wood({ ring: 2.8, contrast: 0.4, color: "#543e2c", wave: 12, pore: 0.26, seed: 3 })
export const oak = wood({ ring: 2.9, contrast: 0.24, color: "#7a5634", wave: 17, pore: 0.24, streak: 0.5, vary: 0.35, seed: 9 })
export const teak = wood({ ring: 3.4, contrast: 0.3, color: "#8f6338", wave: 14, pore: 0.22, streak: 0.8, seed: 12 })
export const cedar = wood({ ring: 2.6, contrast: 0.42, color: "#94603f", wave: 10, pore: 0.1, streak: 1.1, vary: 0.6, seed: 17 })
export const travertine = porous({ color: "#bbae9b", dark: "#8d7d69", pale: "#d2c8b8", band: 30, contrast: 0.6, pore: 9, holes: 0.42, wave: 40, grit: 0.04, seed: 6 })
export const whiteMarble = stone({ vein: 40, gap: 290, color: "#d8d0c5", dye: "#5b4833", rust: "#7f6345", contrast: 0.75, flow: 30, seed: 5, thread: 2.9, strands: 4, fan: 19, twigs: 34, hairs: 90 })
export const greenMarble = stone({ vein: 76, gap: 400, color: "#0a1f18", dye: "#c8c4b1", contrast: 0.7, flow: 55, seed: 11, thread: 5.5, strands: 5, dark: "#143528", pale: "#355a49", rust: "#93a68f", net: 0.5, shard: 110, fill: 0.4, fan: 26, twigs: 60, hairs: 60, grit: 0.05 })
export const blackStone = rock({ grain: 0.6, color: "#3f3e3b", dark: "#262523", black: 0.2, white: 0.06, cloud: 0.3, seed: 4 })
export const limeWash = plaster({ color: "#d9d0c3", blade: 240, arc: 620, depth: 0.3, wave: 3, drag: 0.5, cloud: 0.8, seed: 8 })
export const ceilingCoat = plaster({ color: "#e4ddd2", blade: 300, arc: 700, depth: 0.12, wave: 1, drag: 0.3, cloud: 0.4, seed: 18 })
export const concrete = cast({ color: "#b0aba1", cloud: 0.4, pock: 0.45, pit: 8, pits: 0.12, leak: 0.7, grit: 0.12, cone: 13, seed: 4 })
export const bronze = metal({ color: "#6e5232", patina: "#241a10" })
export const gilt = metal({ color: "#b08a4c", patina: "#4a3015" })

export const paint = {
  frame: look({ name: "frame", color: "#34312f", rough: 0.4, metal: 0.55 }),
  rubber: look({ name: "rubber", color: "#171717", rough: 0.88 }),
  rail: look({ name: "rail", color: "#c8c8cb", rough: 0.34, metal: 1 }),
  spacer: look({ name: "spacer", color: "#3a3a3b", rough: 0.5, metal: 0.4 }),
  glass: look({ name: "glass", color: "#1b2422", rough: 0.02, alpha: 0.07 }),
  railGlass: look({ name: "railGlass", color: "#23302d", rough: 0.02, alpha: 0.06 }),
  shadow: look({ name: "shadow", color: "#17130f", rough: 0.95 }),
  steelBlack: look({ name: "steelBlack", color: "#1b1b1c", rough: 0.5 }),
  soot: look({ name: "soot", color: "#141210", rough: 0.95, two_sided: true }),
  white: look({ name: "white", color: "#ece7de", rough: 0.45 }),
  ledWarm: look({ name: "ledWarm", color: "#fff0dc", rough: 0.6, glow: { color: "#ffc88a", power: 2.2 } }),
  lampWarm: look({ name: "lampWarm", color: "#fff0dc", rough: 0.6, glow: { color: "#ffd2a0", power: 3 } }),
  porcelain: look({ name: "porcelain", color: "#efece4", rough: 0.14, coat: 0.6 }),
  celadon: look({ name: "celadon", color: "#a9b6a8", rough: 0.2, coat: 0.7 }),
  stoneware: look({ name: "stoneware", color: "#9a958b", rough: 0.55, on: [{ noise: 26, color: "#7e776c", mix: 0.35 }, { noise: 3, color: "#5c564c", amount: 0.2, mix: 0.5 }] }),
  terracotta: look({ name: "terracotta", color: "#a7694a", rough: 0.85, on: [{ noise: 40, color: "#8d5138", mix: 0.5 }] }),
  soil: look({ name: "soil", color: "#2d221a", rough: 0.95 }),
}
const plank = (name, color, dark, pale, rough) => look({ name, color, rough, tile: 1.2, size: 1024, on: [{ noise: [22, 900], color: dark, mix: 0.6 }, { noise: [7.8, 420], color: pale, mix: 0.45 }, { noise: [7.8, 60], color: dark, mix: 0.25, amount: 0.35 }] })
export const plankLook = {
  oak: plank("oakPlank", "#8a6238", "#65431f", "#a67c4c", 0.36),
  cedar: plank("cedarPlank", "#94603f", "#5f3820", "#b57f56", 0.6),
  teak: plank("teakPlank", "#8d6440", "#5d3f25", "#a98258", 0.6),
}
export const brass = gilt.cut().brush(0.22).polish(0.44)
export const brassTurned = gilt.cut().turned(0.2).polish(0.46)
export const bronzeTurned = bronze.cut().turned(0.18).polish(0.36)
export const bronzeBrushed = bronze.cut().brush(0.18).polish(0.36)
