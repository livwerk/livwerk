import { board, box, corners, cyl, frame, group, look, mm, tray, wood } from "livwerk"
import BarPull from "./bar-pull.livwerk.js"

export const part = {
  name: "Chest of drawers",
  provide: "furniture.chest",
  params: {
    width: { value: 0.52, min: 0.36, max: 1.2, unit: "m" },
    height: { value: 0.74, min: 0.5, max: 1.3, unit: "m" },
    depth: { value: 0.42, min: 0.34, max: 0.6, unit: "m" },
    drawers: { value: 3, min: 1, max: 6, step: 1 },
    timber: { value: "#b58351", role: "wood" },
    paint: { value: "", note: "A color such as #5d7668 paints the drawer fronts" },
  },
  slots: { pull: { type: "furniture.pull", note: "Two screws, 128 mm apart" } },
  goals: {
    drawerWidth: { by: "width", note: "Clear width inside a drawer" },
    drawerHeight: { by: ["height", "drawers"], note: "Depth of the top drawer, from rim to bottom" },
  },
  physics: { density: 650, friction: 0.5 },
}

export default ({ width, height, depth, drawers, timber, paint }, { pull: Pull = BarPull }) => {
  const legs = mm(150), oak = wood({ color: timber }), inner = look({
    name: "birch", color: "#d9be94", rough: 0.62, size: 512, tile: 0.19,
    on: [{ noise: [5, 160], color: "#c3a171", mix: 0.5 }],
  })
  const front = paint ? { color: paint, rough: 0.5 } : oak
  const Panel = board.define({ thick: mm(18), mat: oak, round: mm(1.5) })

  const body = frame("body", {
    size: [width, height - legs, depth],
    left: Panel, right: Panel, bottom: Panel,
    top: Panel({ thick: mm(22), overhang: mm(10), round: mm(5) }),
    back: board(mm(6), { mat: inner }),
  }).at([0, legs, 0])
  const feet = corners(mm([48, 48]).map((inset, i) => [width, depth][i] / 2 - inset), (at, i) =>
    cyl("leg", { key: i + 1, radius: mm(11), top: mm(19), height: legs, mat: oak, round: mm(2) })
      .under(body.wall("bottom"), at))

  const share = Array.from({ length: drawers }, (_, i) => `${(1 + 0.18 * (drawers - 1 - i)).toFixed(2)}fr`)
  const bays = body.inside.split({ along: "up", tracks: share, divider: Panel("rail", { thick: mm(14) }) })
  const Tray = tray.define({ wall: board(mm(11), { mat: inner }), bottom: board(mm(6), { mat: inner }) })
  const list = bays.map((bay, i) => bay.fit((room) => {
    const face = box("front", { size: [room.width, room.height, mm(18)], round: mm(2), mat: front })
      .center([0, 0, (room.depth - mm(18)) / 2])
    const held = Tray("box", { size: [room.width - mm(20), room.height - mm(26), room.depth - mm(18)] })
      .center([0, -mm(3), -mm(9)])
    return group("drawer", [face, held], { key: drawers - i })
  }, { gap: { left: mm(2), right: mm(2), top: mm(2), bottom: mm(2), back: mm(20) } })
    .rail("front", [0, depth * 0.72]))
  const pulls = list.map((drawer) => {
    const face = drawer.kids[0]
    face.socket("pull", { at: face.front, pitch: mm(128), bore: mm(4.5) })
    return Pull().named("pull " + drawer.key).connect(face.socket("pull"))
  })

  const top = list.at(-1).kids[1]
  return group("chest", [body, feet, list, pulls])
    .measure("drawerWidth", top.wall("left").right, top.wall("right").left)
    .measure("drawerHeight", top.wall("bottom").top, top.wall("left").top)
}
