import { box, group, limb, mm } from "livwerk"
import { iron, timber } from "./skins.js"

export const part = {
  name: "Wall shelf",
  provide: "furniture.shelf",
  note: "Boards on iron brackets. The back is at z = 0, the lowest board at the origin",
  params: {
    width: { value: 1.2, min: 0.4, max: 3, unit: "m" },
    depth: { value: 0.24, min: 0.14, max: 0.45, unit: "m" },
    tiers: { value: 2, min: 1, max: 6, step: 1 },
    step: { value: 0.34, min: 0.18, max: 0.6, unit: "m", note: "Distance between boards" },
    wood: { value: "walnut", note: "Kind of wood" },
  },
  goals: { clear: { by: "step", note: "Clear height between two boards" } },
  physics: { density: 620, friction: 0.5 },
}

export default ({ width, depth, tiers, step, wood }) => {
  const thick = mm(28), skin = timber(wood, "oiled"), high = (tiers - 1) * step
  const boards = Array.from({ length: tiers }, (_, i) => box("board", { key: i + 1, size: [width, thick, depth], round: mm(3), mat: skin }).at([0, i * step, depth / 2 + mm(6)]))
  const count = Math.max(2, Math.ceil(width / 0.9)), xs = Array.from({ length: count }, (_, i) => (i / (count - 1) - 0.5) * (width - 0.24))
  const brackets = xs.flatMap((x, k) => boards.map((_, i) => {
    const y = i * step, far = depth * 0.86
    return group("bracket", [
      box("wing", { size: [mm(24), mm(5), far], round: mm(1.5), mat: iron }).center([x, y - mm(2.5), far / 2 + mm(3)]), box("plate", { size: [mm(24), mm(150), mm(6)], round: mm(1.5), mat: iron }).center([x, y - mm(75), mm(3)]),
      limb("scroll", { path: [[x, y - mm(138), mm(6)], [x, y - mm(95), far * 0.24], [x, y - mm(38), far * 0.55], [x, y - mm(5), far * 0.9]], radius: mm([5, 5.5, 5.5, 5]), mat: iron }),
    ], { key: k * tiers + i + 1 })
  }))
  const shelf = group("shelf", [...boards, ...brackets])
  return tiers > 1 ? shelf.measure("clear", boards[0].top, boards[1].bottom) : shelf.measure("clear", step - thick)
}
