import { look, mat } from "livwerk"

export const stone = (color = "#8b8a83", moss = 0.5) => look({ name: "garden stone " + color + " " + moss, color, rough: 0.94, tile: 0.36, size: 1024, on: [
  { noise: [7, 11], color: "#6c6b65", mix: 0.45, bump: 0.7 }, { noise: [60, 90], color: "#a9a79d", mix: 0.35 }, { noise: 2.3, color: "#55544f", mix: 0.35 },
  ...(moss ? [{ noise: [55, 80], color: "#5d6e35", mix: 0.75 * moss, amount: 0.55 * moss }] : []),
] })
export const bamboo = (color = "#a8a35c") => look({ name: "bamboo " + color, color, rough: 0.42, coat: 0.2, tile: 0.3, size: 512, on: [{ noise: [5, 150], color: "#7f7f42", mix: 0.45 }, { noise: [70, 90], color: "#c6bd80", mix: 0.35 }], each: { color: 0.08 } })
export const cord = look({ name: "black cord", color: "#25201c", rough: 0.95 })
export const timber = () => mat.cherry({ finish: "satin" })
export const cedar = () => mat.walnut({ finish: "raw" })
export const lacquer = (color) => look({ name: "lacquer " + color, color, rough: 0.34, coat: 0.35, tile: 0.6, size: 512, on: [{ noise: [18, 260], color: "#6d1d16", mix: 0.25 }] })
