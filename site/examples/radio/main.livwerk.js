import { across, board, box, cyl, down, group, layout, look, mm, params, shell, space, strip, wood } from "livwerk"

const { width, vents, tint } = params({
  width: { value: 0.32, min: 0.29, max: 0.45, unit: "m" },
  vents: { value: 18, min: 12, max: 23, step: 1 },
  tint: { value: "#b77544" },
})
const walnut = wood({ color: tint })
const black = look({ color: "#262023", rough: 0.65 })
const trim = look({ color: "#e2ba76", metal: 0.72, rough: 0.3 })
const t = mm(8)
const casework = shell("receiver", {
  size: [width, mm(160), mm(118)], wall: t, open: "front", mat: walnut,
}).at([0, mm(10), 0])
const feet = casework.wall("bottom").bottom.feet({ inset: mm(21), radius: mm(10), height: mm(10), mat: black })
const controls = down(space("dial"), board("rail", mm(2)), space("knobs", mm(54)))
const face = across(space("speaker"), board("divider", mm(2)), space("controls", mm(103), controls))
const fascia = casework.inside.face("front", mm(6)).fit(({ width, height, depth }) =>
  layout("fascia", { size: [width, height, depth], mat: trim }, face))
const grille = fascia.region("speaker").face("front", mm(6)).fit(board("grille", mm(6), { mat: walnut }))
grille.front.vents({ count: vents, size: mm([4, 102]), gap: mm(3), round: mm(1.7) })
const display = fascia.region("controls.dial").face("front", mm(6)).fit(board("dial", mm(6), { mat: black }))
const window = display.front.cutout("scale", { size: mm([84, 38]), round: mm(3) })
const rim = strip("bezel", { section: mm([1.5, 1.5]), mat: trim }).along(window.border)
const glass = window.fit(board("glass", mm(3), { mat: { color: "#fac15c", glow: { color: "#ffb855", power: 0.4 } } }), { gap: mm(1) })
const panel = fascia.region("controls.knobs").face("front", mm(6)).fit(board("knobs", mm(6), { mat: black }))
const knobs = [-1, 1].map(side => cyl("knob", { radius: mm(15), height: mm(16), mat: trim })
  .lay("front").against(panel.front, { left: side * mm(24) }))
const fabric = box("cloth", { size: [width - mm(20), mm(140), mm(3)], mat: black }).at([0, mm(20), mm(49)])
export default group("radio", [casework, feet, fascia, grille, display, rim, glass, panel, knobs, fabric])
