import { beam, board, box, corners, frame, ground, group, look, mm, params, post, tray, wood } from "livwerk"

const { width, depth, height, timber, open } = params({
  width: { value: 1.2, min: 0.9, max: 2, unit: "m" },
  depth: { value: 0.65, min: 0.6, max: 0.9, unit: "m" },
  height: { value: 0.75, min: 0.6, max: 0.95, unit: "m" },
  timber: { value: "#ae7350" },
  open: { value: 0.12, min: 0, max: 0.35, unit: "m" },
})

const oak = wood({ color: timber })
const brass = look({ color: "#d2a361", metal: 0.8, rough: 0.3 })
const Panel = board.define({ thick: mm(18), mat: oak, round: mm(1) })
const top = Panel("top", { size: [width, depth], thick: mm(30), round: mm(6) })
  .pin([0, height, 0], { by: "top" })

const mounts = corners(top.bottom, { inset: mm(60) })
const legs = mounts.map(at => post("leg", { section: mm([48, 48]), mat: oak })
  .support(at, { to: ground }))
const aprons = mounts.edges({ except: "front" }, (a, b) =>
  beam("apron", { section: mm([22, 90]), mat: oak })
    .between(a, b, { below: top, trim: mm(24) }))

const storage = frame("storage", {
  between: legs.front, below: top, height: mm(120), depth: mm(420),
  bottom: Panel, back: Panel, left: Panel, right: Panel,
})
const bays = storage.inside.split({
  along: "right", tracks: ["1fr", "2fr", "1fr"],
  names: ["left", "center", "right"], divider: Panel,
})

const drawers = bays.map(bay => {
  const drawer = bay.fit(tray("drawer", {
    key: bay.name, wall: mm(12), bottom: mm(6), front: Panel, mat: oak,
  }), { gap: mm(2) })
  return drawer.rail("front", [0, mm(350)], { value: bay.name === "center" ? open : 0 })
})
const pulls = drawers.map(drawer => box("pull", {
  size: mm([96, 12, 18]), round: mm(3), mat: brass,
}).against(drawer.wall("front").front))

export default group("desk", [top, legs, aprons, storage, drawers, pulls])
