import { ball, box, cyl, group, mm, rod, torus, tray } from "livwerk"
import { brass, iron, steel, timber } from "./skins.js"

export const part = {
  name: "Workbench",
  provide: "furniture.workbench",
  note: "Thick top with dog holes, a front vise, two drawers and a slatted shelf",
  params: {
    width: { value: 1.8, min: 1.1, max: 3, unit: "m" },
    depth: { value: 0.72, min: 0.55, max: 1, unit: "m" },
    height: { value: 0.9, min: 0.7, max: 1.1, unit: "m" },
    drawers: { value: 2, min: 1, max: 4, step: 1 },
    vise: { value: 0.05, min: 0, max: 0.16, unit: "m", note: "How far the vise stands open" },
    top: { value: "oak", note: "Kind of wood" },
    legs: { value: "pine", note: "Kind of wood" },
  },
  goals: { knee: { by: "height", note: "Clear height between shelf and drawers" } },
  physics: { density: 680, friction: 0.6 },
}

export default ({ width, depth, height, drawers, vise, top: kind, legs: soft }) => {
  const oak = timber(kind, "oiled"), pine = timber(soft), thick = mm(64), leg = mm(86), under = height - thick
  const slab = box("bench top", { size: [width, thick, depth], round: mm(5), mat: oak }).at([0, under, 0])
  const dogs = Array.from({ length: Math.floor((width - 0.5) / 0.14) }, (_, i) => cyl("dog hole", { radius: mm(10), height: 0.2 }).center([-width / 2 + 0.16 + i * 0.14, height, depth / 2 - mm(85)]))
  slab.subtract(...dogs)
  const [lx, lz] = [width / 2 - leg / 2 - mm(70), depth / 2 - leg / 2 - mm(30)]
  const legs = [1, -1].flatMap((x) => [1, -1].map((z) => box("leg", { size: [leg, under, leg], round: mm(5), mat: pine }).at([x * lx, 0, z * lz])))
  const span = 2 * lx - leg, bar = (name, size, at) => box(name, { size, round: mm(4), mat: pine }).center(at)
  const rails = [...[1, -1].map((z) => bar("stretcher", [span, mm(90), mm(42)], [0, mm(180), z * lz])), ...[1, -1].map((x) => bar("end rail", [mm(42), mm(90), 2 * lz - leg], [x * lx, mm(180), 0])), ...[1, -1].map((x) => bar("end apron", [mm(42), mm(120), 2 * lz - leg], [x * lx, under - mm(60), 0])), bar("back apron", [span, mm(150), mm(30)], [0, under - mm(75), -lz])]
  const n = Math.floor((span + mm(10)) / mm(105)), slats = Array.from({ length: n }, (_, i) => bar("slat", [mm(92), mm(20), 2 * lz + mm(30)], [(i + 0.5 - n / 2) * (span / n), mm(236), 0]))
  const deep = mm(150), front = lz + mm(8), start = -span / 2, room = (lx - mm(225) - start) / drawers, runner = bar("drawer rail", [span, mm(30), mm(40)], [0, under - deep - mm(17), lz - mm(4)])
  const list = Array.from({ length: drawers }, (_, i) => {
    const x = start + (i + 0.5) * room, size = [room - mm(6), deep - mm(6), mm(22)], y = under - deep / 2 - mm(5)
    const face = box("front", { size, round: mm(3), mat: oak }).center([x, y, front + mm(11)])
    const held = tray("box", { size: [size[0] - mm(24), size[1] - mm(24), 2 * lz - mm(30)], wall: mm(12), bottom: mm(6), mat: pine }).center([x, y, front - lz + mm(15)])
    const cup = torus("pull", { radius: mm(26), tube: mm(4.5), mat: brass }).lay("front").center([x, y - mm(8), front + mm(27)])
    return group("drawer", [face, held, cup, ball("boss", { radius: mm(9), mat: brass }).center([x, y + mm(18), front + mm(25)])], { key: i + 1 }).rail("front", [0, lz * 1.35])
  })
  const cheek = bar("vise apron", [span / 2 - lx + mm(222), deep, mm(26)], [(span / 2 + lx - mm(222)) / 2, under - deep / 2, front - mm(4)])
  const jaw = mm(44), at = lx - mm(40), cy = under - mm(28), z0 = depth / 2
  const fixed = box("vise back", { size: [mm(330), mm(150), mm(30)], round: mm(3), mat: oak }).center([at, cy - mm(45), z0 - mm(16)])
  const handle = mm(300), nose = z0 + jaw + mm(62), y = cy - mm(70)
  const moving = group("vise", [
    box("jaw", { size: [mm(330), mm(175), jaw], round: mm(8), mat: oak }).center([at, cy - mm(2), z0 + mm(1) + jaw / 2]),
    rod("screw", { radius: mm(14), height: mm(330), mat: steel }).lay("front").center([at, y, nose - mm(165)]),
    cyl("collar", { radius: mm(30), height: mm(16), round: mm(4), mat: iron }).lay("front").center([at, y, z0 + jaw + mm(8)]),
    cyl("hub", { radius: mm(21), height: mm(44), round: mm(5), mat: iron }).lay("front").center([at, y, nose - mm(10)]),
    rod("handle", { radius: mm(8.5), height: handle, mat: oak }).lay("left").center([at, y, nose - mm(6)]),
    ...[1, -1].map((s) => ball("knob", { radius: mm(14), mat: oak }).center([at + (s * handle) / 2, y, nose - mm(6)])),
    ...[1, -1].map((s) => rod("guide", { radius: mm(9), height: mm(300), mat: steel }).lay("front").center([at + s * mm(110), y, z0 + jaw - mm(152)])),
  ]).rail("front", [0, mm(160)], { value: vise })
  return group("workbench", [slab, ...legs, ...rails, ...slats, runner, cheek, ...list, fixed, moving]).measure("knee", slats[0].top, runner.bottom)
}
