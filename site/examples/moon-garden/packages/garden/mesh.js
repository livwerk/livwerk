import { sender } from "@livwerk/clay"
export * from "@livwerk/clay"

export const send = sender("plant", {
  bark: { "surf.rough": 0.85 },
  stalk: { "surf.rough": 0.5, "surf.coat": 0.15 },
  leaf: { "surf.rough": 0.38, "surf.coat": 0.25, "surf.coat_rough": 0.3, "surf.trans": 0.7, "surf.trans_color": "#a8c83a" },
})
