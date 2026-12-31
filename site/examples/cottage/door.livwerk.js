import { ball, box, group, look } from "livwerk"

export default ({ width, height }, trim) => {
  const paint = look({ color: trim, rough: 0.4, coat: 0.4 })
  const brass = look({ color: "#c99b4c", metal: 1, rough: 0.3 })
  const leaf = box("leaf", { size: [width, height, 0.07], round: 0.004, mat: paint })
  const panels = [-1, 1].flatMap((s) => [-0.24, 0.22].map((y) =>
    box("panel", { size: [width * 0.34, height * (y > 0 ? 0.4 : 0.3), 0.02], round: 0.008, mat: paint })
      .against(leaf.front.slide({ left: s * width * 0.22, up: y * height }), { sink: 0.004 })))
  const knob = ball("knob", { radius: 0.035 }).look(brass).on(leaf.front, { right: "84%", down: 0.06 })
  return group("door", [leaf, ...panels, knob])
}
