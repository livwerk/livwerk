import { box, cyl, group, lathe, mm, plate, rod } from "livwerk"
import { brass, iron, steel, timber } from "./skins.js"

export const part = {
  name: "Tool board",
  provide: "goods.tools",
  note: "Hammer, saw, try square and a row of chisels on a board. The back is at z = 0, the bottom edge at the origin",
  params: {
    width: { value: 1.1, min: 0.9, max: 2, unit: "m" },
    height: { value: 0.62, min: 0.56, max: 1, unit: "m" },
    chisels: { value: 5, min: 0, max: 8, step: 1 },
    board: { value: "birch", note: "Kind of wood" },
    grip: { value: "cherry", note: "Kind of wood" },
  },
  physics: { density: 650 },
}

export default ({ width, height, chisels, board, grip }) => {
  const birch = timber(board), cherry = timber(grip, "lacquered"), z = mm(20), peg = (x, y, r = 4.5) => cyl("peg", { radius: mm(r), height: mm(44), round: mm(2), mat: brass }).lay("front").center([x, y, z + mm(18)])
  const pts = (list) => list.map((p) => mm(p))
  const back = box("board", { size: [width, height, z], round: mm(4), mat: birch }).center([0, height / 2, z / 2])
  const high = height - mm(90), left = width / 2, f = z + mm(12.5)
  const hx = left - mm(120), hammer = group("hammer", [
    rod("handle", { radius: mm(12), height: mm(290), mat: cherry }).grow([0.8, 1, 1]).center([hx, high - mm(125), f]),
    box("head", { size: mm([62, 26, 26]), round: mm(5), mat: steel }).center([hx - mm(10), high + mm(8), f]), cyl("face", { radius: mm(15), height: mm(24), round: mm(3), mat: steel }).lay("left").center([hx - mm(50), high + mm(8), f]),
    plate("peen", { outline: pts([[0, 11], [0, -11], [46, -4], [46, 2]]), depth: mm(22), round: mm(2), mat: steel }).center([hx + mm(41), high + mm(7), f]),
  ])
  const sx = left - mm(400), blade = pts([[0, 0], [0, -96], [330, -58], [330, 0]]), saw = group("saw", [
    plate("blade", { outline: blade, depth: mm(1.6), round: 0, mat: steel }).center([sx + mm(-20), high - mm(60), z + mm(10)]), box("spine", { size: mm([334, 15, 7]), round: mm(1.5), mat: brass }).center([sx - mm(20), high - mm(8), z + mm(10)]),
    plate("grip", { outline: pts([[0, 30], [40, 46], [72, 34], [60, 6], [66, -30], [92, -66], [60, -92], [18, -84], [0, -60]]), depth: mm(22), round: mm(7), mat: cherry, holes: [pts([[22, 12], [44, 14], [40, -20], [48, -52], [24, -50]])] }).center([sx + mm(188), high - mm(62), z + mm(12)]),
  ])
  const qx = -left + mm(150), square = group("try square", [
    box("stock", { size: mm([30, 150, 18]), round: mm(2), mat: cherry }).center([qx + mm(70), high - mm(78), z + mm(10)]), box("tongue", { size: mm([190, 42, 2.4]), round: mm(0.5), mat: steel }).center([qx - mm(38), high - mm(22), z + mm(10)]),
    ...[20, 48, 76].map((d) => cyl("rivet", { radius: mm(4), height: mm(2), mat: brass }).lay("front").center([qx + mm(70), high - mm(50 + d), z + mm(19.5)])),
  ])
  const rail = chisels ? [box("rail", { size: [chisels * mm(72) + mm(40), mm(26), mm(56)], round: mm(4), mat: birch }).center([0, mm(178), z + mm(27)])] : []
  const sets = Array.from({ length: chisels }, (_, i) => {
    const x = (i + 0.5 - chisels / 2) * mm(72), w = mm(8 + 5 * i), y = mm(192)
    return group("chisel", [
      lathe("handle", { profile: pts([[0, 0], [9, 0], [10, 8], [14, 30], [13, 74], [15, 98], [10, 112], [0, 114]]), mat: cherry }).at([x, y, z + mm(30)], { float: true, by: "origin" }), cyl("ferrule", { radius: mm(10.5), height: mm(14), round: mm(1.5), mat: brass }).center([x, y + mm(5), z + mm(30)]),
      box("blade", { size: [w, mm(132), mm(4)], round: mm(0.6), mat: steel }).center([x, y - mm(64), z + mm(30)]),
    ], { key: i + 1 })
  })
  return group("tool board", [back, hammer, peg(hx - mm(20), high - mm(14)), peg(hx + mm(20), high - mm(14)), saw, peg(sx + mm(182), high - mm(40)), peg(sx - mm(120), high - mm(22)), square, peg(qx + mm(40), high - mm(47)), peg(qx - mm(90), high - mm(47)), ...rail, ...sets])
}
