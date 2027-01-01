import { ball, box, group, mm } from "livwerk"

export const part = {
  name: "Cup pull",
  provide: "furniture.pull",
  note: "A cast shell to hook the fingers under",
  params: {
    span: { value: 0.128, of: [0.096, 0.128], note: "Distance between the screw holes" },
    finish: { value: { color: "#c59a55", metal: 1, rough: 0.33 }, role: "hardware" },
  },
  physics: { mass: 0.16 },
}

export default ({ span, finish }) => {
  const [w, h, d] = [span / 2 + mm(17), mm(40), mm(27)]
  const cup = ball("cup", { radius: [w, h, d] }).center([0, 0, 0])
    .subtract(
      ball("hollow", { radius: [w - mm(3), h - mm(3), d - mm(3)] }).center([0, 0, 0]),
      box("wall side", { size: [0.4, 0.2, 0.1] }).center([0, 0, -0.05]),
      box("open side", { size: [0.4, 0.1, 0.2] }).center([0, -0.05, 0]),
    )
  const rim = box("flange", { size: [w * 2 + mm(6), mm(9), mm(2.5)], round: mm(1) }).center([0, mm(4.5), mm(1.25)])
  return group("cup pull", [cup, rim], { mat: finish })
    .socket("plug", { holes: [[span / 2, mm(4.5), 0], [-span / 2, mm(4.5), 0]], facing: "back", bore: mm(4) })
}
