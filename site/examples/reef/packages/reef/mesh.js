import { sender } from "@livwerk/clay"
export * from "@livwerk/clay"

export const send = sender("reef", {
  matte: { "surf.rough": 0.78 },
  satin: { "surf.rough": 0.42, "surf.coat": 0.28, "surf.coat_rough": 0.25 },
  thin: { "surf.rough": 0.45, "surf.trans": 0.9, "surf.trans_color": "#c8c83f" },
})

export const params = (size, color, more) => ({
  size: { value: size, min: size / 6, max: size * 8, unit: "m" }, seed: { value: 1, min: 1, max: 9999, step: 1, note: "Another number, another shape" },
  detail: { value: 1, min: 0.15, max: 4, note: "1 for a scene, 3 for a close-up, 0.2 for hundreds" }, color: { value: color, role: "body" }, ...more,
})
