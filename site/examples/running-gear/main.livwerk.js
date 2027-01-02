import { params } from "livwerk"
import Wheel from "@livwerk/wheels"
import Suspension from "@livwerk/wheels/suspension"

const { travel, steer, off, spokes } = params({
  travel: { value: 0, min: -0.07, max: 0.07, unit: "m", note: "Wheel up or down" },
  steer: { value: 0, min: -35, max: 35, unit: "deg", note: "Turn the wheel" },
  off: { value: 0.34, min: 0, max: 0.6, unit: "m", note: "Pull the wheel off its hub" },
  spokes: { value: 10, min: 5, max: 14, step: 1, note: "Spokes" },
})
const corner = Suspension({ travel, steer }).at([0, 0, 0], { by: "origin", float: true })
const wheel = Wheel({ spokes, drop: -0.02 }).connect(corner.inner("upright").socket("hub"), { gap: off, float: true, through: true })
export { corner, wheel }
