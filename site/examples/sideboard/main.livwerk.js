import { board, furniture, group, look, mm, params, scene, wood } from "livwerk"

const { width, height, drawers, open, timber } = params({
  width: { value: 1.7, min: 1.3, max: 2.2, unit: "m", note: "Overall width" },
  height: { value: 0.82, min: 0.65, max: 1, unit: "m", note: "Overall height" },
  drawers: { value: 3, min: 2, max: 5, step: 1, note: "Number of drawers" },
  open: { value: 0.45, min: 0, max: 1, note: "How far things stand open" },
  timber: { value: "#a9774b", note: "Wood color" },
})
const oak = wood({ color: timber })
const brass = look({ color: "#cf9f5c", metal: 0.85, rough: 0.3 })
const style = { mat: oak, metal: brass }
const plinth = mm(80)

const cabinet = furniture.cabinet("sideboard", {
  size: [width, height, mm(440)], plinth, overhang: mm(12), mat: oak,
  columns: ["3fr", "2fr", "3fr"],
  rows: column => column === 1 ? drawers : 1,
  fill: (cell, column, row) => column === 1
    ? furniture.drawer({ ...style, open: row === 0 ? open : 0 })
    : cell.face("front", mm(20)).fit(furniture.door({
        ...style, thick: mm(20), panel: { rail: mm(64), inset: mm(7) }, handle: "knob",
        side: column ? "right" : "left", open: column ? open * 0.8 : 0,
      })),
})
const body = cabinet.inner("case")
const kick = board("kick", { size: [width - mm(36), mm(18)], thick: plinth, mat: oak })
  .under(body.wall("bottom").bottom, { front: mm(190) })

const [left, , right] = body.inside.split({ along: "right", tracks: ["3fr", "2fr", "3fr"], gap: mm(18) })
for (const side of [left, right]) side.inset({ front: mm(40) }).split({ along: "up", count: 2, divider: board("shelf", mm(18), { mat: oak }) })

scene.require(kick, { name: "toe space", clearance: { to: body.wall("bottom"), max: mm(1) } })
export default group("dresser", [cabinet, kick])
