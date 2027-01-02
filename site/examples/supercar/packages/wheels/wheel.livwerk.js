import { group } from "livwerk"
import StockBrake from "./brake.livwerk.js"
import StockRim, { part as rim } from "./rim.livwerk.js"
import StockTire, { part as tire } from "./tire.livwerk.js"

const { rim: inches, rimWidth, dish, spokes, accent } = rim.params
export const part = {
  name: "Wheel with brake",
  provide: "vehicle.wheel",
  note: "Tire, rim and brake. Turning the tire turns the disc, the caliper stays. Axle along up, outer face up, origin at the wheel center",
  params: { ...tire.params, rim: inches, rimWidth, dish, spokes, accent, axle: { value: "front", of: ["front", "rear"], note: "Size of the brake" }, caliper: { value: -90, min: -180, max: 180, unit: "deg", note: "Where the caliper sits" }, drop: { value: 0, min: -0.05, max: 0.05, unit: "m", note: "Moves the brake along the axle" } },
  slots: { tire: { type: "vehicle.tire" }, rim: { type: "vehicle.rim" }, brake: { type: "vehicle.brake" } },
  goals: { radius: { by: "aspect", note: "Rolling radius" } },
}

const free = { float: true, through: true }
export default ({ width, aspect, rim: inch, rimWidth, dish, spokes, accent, axle, caliper, drop }, { tire: Tire = StockTire, rim: Rim = StockRim, brake: Brake = StockBrake }) => {
  const rubber = Tire({ width, aspect, rim: inch, rimWidth }), brake = Brake({ axle, accent }).pin([0, drop, 0], { by: [0, 0, 0], spin: caliper, ...free })
  const rolling = group("rolling", [rubber, Rim({ rim: inch, rimWidth, dish, spokes, accent })], { ...free, spots: { axis: [0, 0, 0] } }).hinge("axis")
  rolling.drives(brake.inner("disc"), 1)
  return group("wheel", [rolling, brake], free).socket("plug", { at: [0, 0, 0], facing: "down" }).measure("radius", rubber.measure("radius"))
}
