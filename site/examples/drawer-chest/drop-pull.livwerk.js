import { ball, cyl, group, mm, tube } from "livwerk"

export const part = {
  name: "Drop pull",
  provide: "furniture.pull",
  note: "A swinging handle between two round plates",
  params: {
    span: { value: 0.128, min: 0.08, max: 0.2, unit: "m", note: "Distance between the screw holes" },
    drop: { value: 0.036, min: 0.02, max: 0.06, unit: "m", note: "How far the handle hangs" },
    finish: { value: { color: "#b98a4e", metal: 1, rough: 0.34 }, role: "hardware" },
  },
  physics: { mass: 0.14 },
}

export default ({ span, drop, finish }) => {
  const half = span / 2, out = mm(13)
  const plates = [1, -1].map((side) =>
    cyl("plate", { key: side > 0 ? "left" : "right", radius: mm(15), top: mm(13), height: mm(4), round: mm(1.2) }).lay("front").center([side * half, 0, mm(2)]))
  const studs = [1, -1].map((side) =>
    cyl("stud", { key: side > 0 ? "left" : "right", radius: mm(5), height: out, round: mm(1) }).lay("front").center([side * half, 0, out / 2]))
  const knobs = [1, -1].map((side) =>
    ball("eye", { key: side > 0 ? "left" : "right", radius: mm(6.5) }).center([side * half, 0, out]))
  const bail = tube("bail", {
    radius: [mm(3), mm(3.4), mm(4.6), mm(3.4), mm(3)],
    path: [[half, 0, out], [half * 0.93, -drop * 0.72, out + mm(3)], [0, -drop, out + mm(5)], [-half * 0.93, -drop * 0.72, out + mm(3)], [-half, 0, out]],
  })
  return group("drop pull", [plates, studs, knobs, bail], { mat: finish })
    .socket("plug", { holes: [[half, 0, 0], [-half, 0, 0]], facing: "back", bore: mm(4) })
}
