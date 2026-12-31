import { ball, both, box, group, pattern, tube } from "livwerk"

export default function present({ size = 1, ribbon = 0.16, T }) {
  const h = 0.68 * size
  const body = box("Parcel", { size: [size, h, size], round: 0.031, mat: { color: T.primary, rough: 0.46, coat: 0.23 } })
  const rim = box("Edge", { size: [size + 0.041, 0.018, size + 0.041], round: 0.007, mat: T.metal }).on(body, { sink: 0 })
  const lid = box("Lid", { size: [size + 0.05, 0.163, size + 0.05], round: 0.024, mat: { color: T.primary, rough: 0.38, coat: 0.26 } }).on(rim, { sink: 0 })
  const bands = [[body, h], [lid, 0.18]].flatMap(([on, tall]) =>
    ["front", "back", "left", "right"].map((side) => box("Band", { size: [ribbon, tall, 0.012], round: 0.005, mat: T.metal, key: on.name + "-" + side, tags: "ribbon" }).against(on[side], { u: 0, sink: 0.003 })))
  const foil = ["front", "back", "left", "right"].map((side) => pattern(body[side], { motif: "star", size: 0.07, layout: "diamond", spacing: [0.2, 0.26], margin: 0.05, avoid: bands, mat: T.metal, name: "Foil-" + side }))
  const cross = box("Crosswise", { size: [size + 0.05, 0.012, ribbon], round: 0.005, mat: T.metal, tags: "ribbon" }).on(lid, { sink: 0.002 })
  const along = box("Lengthwise", { size: [ribbon, 0.014, size + 0.05], round: 0.005, mat: T.metal, tags: "ribbon" }).on(lid, { sink: 0.002 })
  const loops = both((side, s) => tube("Loop", { path: [[0.02 * s, 0.05, 0], [0.2 * s, 0.24, 0], [0.38 * s, 0.2, 0], [0.34 * s, 0.05, 0], [0.02 * s, 0.03, 0]], section: [[-ribbon * 0.45, -0.006], [ribbon * 0.45, -0.006], [ribbon * 0.45, 0.006], [-ribbon * 0.45, 0.006]], up: [0, 0, 1], mat: T.metal }))
  const knot = ball("Knot", { radius: [0.08, 0.06, 0.09], mat: T.metal }).at([0, 0, 0])
  const bow = group("Bow", [loops, knot]).on(lid, { by: "origin" })
  return group("Gift", [body, rim, lid, bands, foil, cross, along, bow])
}
