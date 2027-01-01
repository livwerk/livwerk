import { box, casing, corners, cyl, group, look, machine, mm, params, scene, tube } from "livwerk"

const { length, width, height, wall, lift, tint } = params({
  length: { value: 118, min: 100, max: 160, unit: "mm", note: "Length" },
  width: { value: 78, min: 70, max: 110, unit: "mm", note: "Width" },
  height: { value: 38, min: 32, max: 60, unit: "mm", note: "Height" },
  wall: { value: 2.4, min: 1.8, max: 4, unit: "mm", note: "Wall thickness" },
  lift: { value: 46, min: 0, max: 90, unit: "mm", note: "How far the lid is lifted" },
  tint: { value: "#e8e3d8", note: "Shell color" },
})
const shell = look({ color: tint, rough: 0.55 }), dark = look({ color: "#2b323b", rough: 0.5 })
const green = look({ color: "#1f6b45", rough: 0.45 }), gold = look({ color: "#d9b25f", metal: 1, rough: 0.3 })
const t = mm(wall), lid = mm(8), rise = mm(6)

const base = box("base", { size: mm([length, height - 8, width]), round: 0, mat: shell })
  .round(mm(6), ["upright", "bottom"]).shell({ wall: t, open: "top" })
const cover = box("lid", { size: mm([length, 8, width]), round: 0, mat: dark })
  .round(mm(6), "upright").on(base.top, { gap: mm(lift) })
const rim = cover.bottom.lip({ name: "rim", thick: mm(1.6), height: mm(4), inset: t + mm(0.2), mat: dark })

const mounts = corners(base.inside.bottom, { inset: mm(10) })
const posts = mounts.map(at => machine.standoff("M3", { height: rise, mat: shell }).on(at))
const pcb = box("pcb", { size: [mm(length) - 2 * t - mm(12), mm(1.6), mm(width) - 2 * t - mm(12)], round: 0, mat: green })
  .at([0, t + rise, 0])
pcb.top.drill(mounts, { radius: machine.metric("M3").clearance })
const screws = mounts.map(at => machine.bolt("M3", { length: mm(6), head: "socket", mat: gold }).pin(at, { by: "origin", up: rise + mm(1.6) }))
const chip = box("chip", { size: mm([16, 2, 16]), round: mm(0.3), mat: dark }).on(pcb, { left: mm(14) })
const sensor = cyl("sensor", { radius: mm(6), height: mm(7), mat: gold }).on(pcb, { right: mm(24) })

base.back.vents({ count: 9, size: mm([2.4, 16]), gap: mm(3.2), round: mm(1), depth: t * 2 })
const port = base.right.cutout("cable", { radius: mm(5), depth: t * 2 })
const gland = port.rim("gland", { section: mm([2, 2]), mat: dark })
const cable = tube("cable", { path: [port.center, [-mm(length) * 0.75, mm(height) * 0.4, 0], [-mm(length) * 1.05, mm(5), mm(20)], [-mm(length) * 1.3, mm(5), mm(70)]], radius: mm(3.4), mat: dark, through: true })
cover.top.drill(mounts, { name: "screw", radius: machine.metric("M3").clearance, counterbore: { radius: mm(3), depth: mm(3) } })
const window = cover.top.cutout("window", { radius: mm(9), at: mm([-24, 0]) })
const ring = window.rim("bezel", { section: mm([2, 1.6]), mat: gold })

scene.require(pcb, { name: "board clears the walls", clearance: { to: base, min: mm(1) } })
export default group("sensor", [base, cover, rim, posts, pcb, screws, chip, sensor, gland, cable, ring])
