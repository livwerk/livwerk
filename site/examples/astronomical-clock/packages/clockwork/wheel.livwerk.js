import { cosd, cyl, group, mm, plate, sind } from "livwerk"
import { outline, pitch } from "./teeth.js"

export const part = {
  name: "Clock wheel",
  provide: "mechanism.wheel",
  note: "Involute teeth at 28 degrees, so pinions down to 10 leaves mesh without undercut",
  params: {
    teeth: { value: 64, min: 8, max: 160, step: 1, note: "Number of teeth" },
    module: { value: 0.0014, min: 0.0003, max: 0.02, unit: "m", note: "Pitch diameter divided by teeth. Meshing wheels share it" },
    thick: { value: 0.0035, min: 0.0005, max: 0.05, unit: "m" },
    bore: { value: 0.006, min: 0.0005, max: 0.05, unit: "m", note: "Diameter of the hole for the arbor" },
    pin: { value: 0, min: 0, max: 0.05, unit: "m", note: "Distance of two driving pins from the center, 120 degrees apart; 0 for none" },
    spokes: { value: 5, min: 0, max: 8, step: 1, note: "0 leaves the wheel solid" },
    fine: { value: 6, min: 1, max: 12, step: 1, note: "Points along the flank of a tooth; below 4 the edges stay sharp" },
    phase: { value: 0, min: -360, max: 360, unit: "deg" },
    finish: { value: { color: "#d8a64c", metal: 1, rough: 0.24 }, role: "wheel" },
  },
  goals: { pitch: { by: "teeth", note: "Radius where the teeth of two wheels meet" } },
  physics: { density: 8500, friction: 0.15 },
}

const arc = (radius, from, to, steps) => Array.from({ length: steps + 1 }, (_, i) => {
  const a = from + ((to - from) * i) / steps
  return [-radius * sind(a), radius * cosd(a)]
})

export default ({ teeth, module, thick, bore, pin, spokes, fine, phase, finish }) => {
  const r = pitch(teeth, module), rim = r - module * 3.4, hub = Math.max(bore * 1.25, pin + bore * 0.42, r * 0.17)
  const spoke = Math.max(module * 1.7, r * 0.085), open = spokes > 1 && rim - hub > module * 4
  const windows = !open ? [] : Array.from({ length: spokes }, (_, i) => {
    const mid = phase + (360 * (i + 0.5)) / spokes, half = 180 / spokes
    const wide = (at) => half - (Math.asin(Math.min(0.95, spoke / 2 / at)) * 180) / Math.PI
    const corner = ([x, y]) => ({ at: [x, y], round: module * 0.9 })
    const outer = arc(rim, mid - wide(rim), mid + wide(rim), 10), inner = arc(hub, mid + wide(hub), mid - wide(hub), 4)
    return [corner(outer[0]), ...outer.slice(1, -1), corner(outer.at(-1)), corner(inner[0]), ...inner.slice(1, -1), corner(inner.at(-1))]
  })
  const circle = (radius, x = 0, y = 0) => arc(radius, 0, 352.5, 47).map(([u, v]) => [u + x, v + y])
  const pins = pin ? [0, 120].map((a) => [-pin * sind(phase + a), pin * cosd(phase + a)]) : []
  const turn = ([x, y]) => [x * cosd(phase) - y * sind(phase), x * sind(phase) + y * cosd(phase)]
  const disc = plate("teeth", {
    outline: outline({ teeth, module, steps: fine }).map(turn), depth: thick, round: fine < 4 ? 0 : module * 0.08,
    holes: [circle(bore / 2), ...pins.map((at) => circle(bore * 0.19, ...at)), ...windows],
  }).pin([0, 0, 0], { by: "origin" })
  const collar = open && !pin && fine > 3 ? [cyl("collar", { radius: hub * 0.8, top: hub * 0.72, height: thick * 0.7, round: thick * 0.12 }).lay("front").center([0, 0, thick * 0.8])
    .subtract(cyl("hole", { radius: bore / 2, height: thick * 4 }).lay("front").center([0, 0, 0]))] : []
  const back = -thick / 2
  return group("wheel", [disc, ...collar], { mat: finish, spots: { axis: disc.axis } })
    .socket("plug", { holes: [[0, 0, back], ...pins.map((at) => [...at, back])], facing: "back", bore: Math.min(bore, mm(40)) })
    .measure("pitch", r)
}
