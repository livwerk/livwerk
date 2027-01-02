import { look, mat } from "livwerk"

export const KINDS = "oak, walnut, maple, pine, cherry, ash, teak, birch"
export const timber = (kind, finish = "satin") => {
  if (!KINDS.split(", ").includes(kind)) throw new Error("timber expects one of: " + KINDS + ", got " + kind)
  return mat[kind]({ finish })
}
export const paint = (color, wear = 0.5) => look({ color, rough: 0.48, ...(!wear && { tile: 0.6, size: 512 }), on: [{ noise: [90, 260], color: "#8d8574", mix: 0.1 }, ...(wear ? [{ edge: 2.5, color: "#a98a62", mix: wear }] : [])] })
export const iron = look({ name: "black iron", color: "#2b2c2e", metal: 0.9, rough: 0.52 })
export const steel = look({ name: "worn steel", color: "#a7abad", metal: 1, rough: 0.3 })
export const brass = look({ name: "old brass", color: "#c79a4e", metal: 1, rough: 0.28 })
export const glass = { name: "window glass", color: "#eef4f2", clear: 0.96, rough: 0.02, ior: 1.05 }
