import { cyl, group, mm, rod } from "livwerk"

export const part = {
  name: "Bar pull",
  provide: "furniture.pull",
  note: "A round bar on two posts",
  params: {
    span: { value: 0.128, min: 0.064, max: 0.32, unit: "m", note: "Distance between the screw holes" },
    finish: { value: { color: "#232527", metal: 1, rough: 0.42 }, role: "hardware" },
  },
  physics: { mass: 0.11 },
}

export default ({ span, finish }) => {
  const reach = mm(28)
  const bar = rod("bar", { radius: mm(5.5), height: span + mm(40), round: mm(1) }).lay("left").center([0, 0, reach])
  const posts = [1, -1].map((side) =>
    cyl("post", { key: side > 0 ? "left" : "right", radius: mm(4.6), top: mm(3.8), height: reach }).lay("front").center([side * span / 2, 0, reach / 2]))
  const collars = [1, -1].map((side) =>
    cyl("collar", { key: side > 0 ? "left" : "right", radius: mm(7), height: mm(2), round: mm(0.6) }).lay("front").center([side * span / 2, 0, mm(1)]))
  return group("bar pull", [bar, posts, collars], { mat: finish })
    .socket("plug", { holes: [[span / 2, 0, 0], [-span / 2, 0, 0]], facing: "back", bore: mm(4) })
}
