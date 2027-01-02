import { board, frame, furniture, group, look, mm, params, scene, wood } from "livwerk"

const { width, height, drawers, open, timber } = params({
  width: { value: 1.7, min: 1.3, max: 2.2, unit: "m", note: "Overall width" },
  height: { value: 0.82, min: 0.65, max: 1, unit: "m", note: "Overall height" },
  drawers: { value: 3, min: 2, max: 5, step: 1, note: "Number of drawers" },
  open: { value: 0.45, min: 0, max: 1, note: "How far things stand open" },
  timber: { value: "#a9774b", note: "Wood color" },
})
const oak = wood({ color: timber })
const brass = look({ color: "#cf9f5c", metal: 0.85, rough: 0.3 })
const Panel = board.define({ thick: mm(18), mat: oak })
const plinth = mm(80), style = { mat: oak, metal: brass }

const body = frame("case", {
  size: [width, height, mm(440)],
  left: Panel, right: Panel, back: Panel.derive({ thick: mm(6) }),
  top: Panel({ overhang: mm(12) }), bottom: Panel({ up: plinth }),
})
const [left, middle, right] = body.inside.split({
  along: "right", tracks: ["3fr", "2fr", "3fr"], divider: Panel("upright"),
})

const fronts = middle.split({ along: "down", count: drawers, divider: Panel("rail") })
  .map((cell, i) => cell.fit(furniture.drawer({ ...style, open: i ? 0 : open })))
const doors = [left, right].map((side, i) => side.face("front", mm(20)).fit(furniture.door({
  ...style, thick: mm(20), handle: "knob", panel: { rail: mm(64), inset: mm(7) },
  side: i ? "right" : "left", open: i ? open * 0.8 : 0,
})))
for (const side of [left, right]) side.inset({ front: mm(40) })
  .split({ along: "up", count: 2, divider: Panel("shelf") })

const kick = Panel("kick", { thick: plinth })
  .between(body.wall("left").right, body.wall("right").left, { align: "bottom", gap: { front: mm(21), back: mm(401) } })

scene.require(kick, { name: "no gap under the case", clearance: { to: body.wall("bottom"), max: mm(1) } })
export default group("sideboard", [body, fronts, doors, kick])
