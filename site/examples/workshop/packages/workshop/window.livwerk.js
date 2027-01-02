import { box, cyl, group, limb, mm } from "livwerk"
import { brass, glass, paint } from "./skins.js"

export const part = {
  name: "Casement window",
  provide: "opening.window",
  note: "Two sashes that open outwards. Origin at the bottom center of the frame, the outside faces forward",
  params: {
    width: { value: 1.1, min: 0.5, max: 2.4, unit: "m" },
    height: { value: 1.25, min: 0.5, max: 2.4, unit: "m" },
    depth: { value: 0.09, min: 0.06, max: 0.3, unit: "m", note: "Depth of the frame" },
    cols: { value: 2, min: 1, max: 4, step: 1, note: "Panes across one sash" },
    rows: { value: 3, min: 1, max: 6, step: 1 },
    sill: { value: 0.07, min: 0, max: 0.25, unit: "m", note: "How far the sill stands out; 0 for none" },
    color: { value: "#ece6d6", role: "paint" },
  },
  goals: { clear: { by: "width", note: "Clear width with both sashes open" } },
  physics: { density: 700 },
}

export default ({ width, height, depth, cols, rows, sill, color }) => {
  const t = mm(46), skin = paint(color, 0.25), bar = (name, size, at, round = mm(3)) => box(name, { size, round, mat: skin }).center(at)
  const sides = [1, -1].map((s) => bar("jamb", [t, height, depth], [(s * (width - t)) / 2, height / 2, 0]))
  const ends = [t / 2, height - t / 2].map((y) => bar("head", [width - 2 * t, t, depth], [0, y, 0]))
  const ledge = sill ? [bar("sill", [width + mm(60), mm(28), depth / 2 + sill], [0, -mm(4), (depth / 2 + sill) / 2], mm(8))] : []
  const room = [width - 2 * t, height - 2 * t], gap = mm(2.5), w = room[0] / 2 - gap * 1.5, h = room[1] - gap * 2, s = mm(42), d = mm(38), z = depth / 2 - d / 2 - mm(4), mid = height / 2
  const sash = (side) => {
    const x = side * (room[0] / 2 - gap - w / 2), inner = [w - 2 * s, h - 2 * s], wide = mm(18)
    const pieces = [
      ...[1, -1].map((k) => bar("stile", [s, h, d], [x + (k * (w - s)) / 2, mid, z])), ...[1, -1].map((k) => bar("rail", [inner[0], s, d], [x, mid + (k * (h - s)) / 2, z])),
      ...Array.from({ length: cols - 1 }, (_, i) => bar("glazing bar", [wide, inner[1], mm(26)], [x + inner[0] * ((i + 1) / cols - 0.5), mid, z], mm(5))),
      ...Array.from({ length: rows - 1 }, (_, i) => bar("glazing rail", [inner[0], wide, mm(24)], [x, mid + inner[1] * ((i + 1) / rows - 0.5), z], mm(5))),
      box("glass", { size: [inner[0] + mm(8), inner[1] + mm(8), mm(4)], round: 0, mat: glass }).center([x, mid, z - mm(3)]),
    ]
    const pull = side < 0 ? [cyl("rose", { radius: mm(11), height: mm(4), round: mm(1), mat: brass }).lay("front").center([x - side * (s - w) / 2, mid, z - d / 2 - mm(1.5)]), limb("latch", { path: [[x - side * (s - w) / 2, mid, z - d / 2 - mm(3)], [x - side * (s - w) / 2, mid, z - d / 2 - mm(22)], [x - side * (s - w) / 2, mid - mm(62), z - d / 2 - mm(26)]], radius: [mm(5), mm(5), mm(6.5)], mat: brass })] : []
    const pins = [-1, 1].map((k) => cyl("hinge", { radius: mm(6), height: mm(60), round: mm(2), mat: brass }).center([side * (room[0] / 2 - gap), mid + k * h * 0.36, depth / 2]))
    return [group(side > 0 ? "left sash" : "right sash", [...pieces, ...pull]).hinge(side > 0 ? "left" : "right", [0, 105]), ...pins]
  }
  return group("window", [...sides, ...ends, ...ledge, ...[1, -1].flatMap(sash)]).measure("clear", sides[0].right, sides[1].left)
}
