import { assemble, cyl, group, hinge, look, params } from "livwerk"
import arm from "./arm.livwerk.js"
import shade from "./shade.livwerk.js"

const { shoulder, elbow, tilt, lower, upper, paint } = params({
  shoulder: { value: -24, min: -60, max: 40, unit: "deg", note: "First joint" },
  elbow: { value: 96, min: 10, max: 140, unit: "deg", note: "Second joint" },
  tilt: { value: -50, min: -110, max: 0, unit: "deg", note: "Shade angle" },
  lower: { value: 0.3, min: 0.18, max: 0.42, unit: "m", note: "Lower arm length" },
  upper: { value: 0.27, min: 0.18, max: 0.42, unit: "m", note: "Upper arm length" },
  paint: { value: "#c8452f", note: "Paint color" },
})
const enamel = look({ color: paint, rough: 0.35, coat: 0.5 })
const brass = look({ color: "#cc9a55", metal: 1, rough: 0.3 })

const foot = cyl("foot", { radius: 0.085, height: 0.022, round: 0.008, mat: enamel })
const pivot = cyl("pivot", { radius: 0.018, height: 0.024, round: 0.002, mat: brass }).lay("front").on(foot, { sink: 0.003 })
const base = group("base", [foot, pivot]).port("pivot", { axis: pivot.axis, seat: pivot.tip })
const first = arm("lower arm", lower, enamel, brass)
const second = arm("upper arm", upper, enamel, brass)
const head = shade(enamel, brass)

assemble("lamp", [base, first, second, head], [
  hinge("shoulder", base.port("pivot"), first.port("near"), { range: [-60, 40], value: shoulder }),
  hinge("elbow", first.port("far"), second.port("near"), { range: [10, 140], value: elbow }),
  hinge("tilt", second.port("far"), head.port("collar"), { range: [-110, 0], value: tilt }),
])
