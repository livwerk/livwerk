import Wheel from "@livwerk/wheels"

const AXLES = {
  front: { at: [0.8575, 0.3432, 1.35], caliper: -90, drop: -0.02, width: 255, aspect: 35, rim: 20, rimWidth: 9, dish: 0.044 },
  rear: { at: [0.8325, 0.3642, -1.35], caliper: 90, width: 325, aspect: 30, rim: 21, rimWidth: 12, dish: 0.066 },
}

export const wheels = ({ spokes, accent }) => Object.entries(AXLES).flatMap(([axle, { at: [x, y, z], caliper, ...size }]) => [1, -1].map((side) =>
  Wheel({ ...size, axle, spokes, accent, caliper: caliper * side }).named(axle + (side > 0 ? " left" : " right") + " wheel").lay(side > 0 ? "left" : "right").pin([side * x, y, z], { by: [0, 0, 0], float: true, through: true })))
