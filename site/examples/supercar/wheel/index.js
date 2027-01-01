import { group } from "livwerk"
import Rim from "./rim.livwerk.js"
import Brake from "./brake.livwerk.js"
import Tire from "./tire.livwerk.js"

const through = { float: true, through: true }
const spots = { front: { at: [0.8575, 0.3432, 1.35], turn: -90, drop: -0.02 }, rear: { at: [0.8325, 0.3642, -1.35], turn: 90, drop: 0 } }

export const wheels = ({ spokes, accent }) =>
  Object.entries(spots).flatMap(
    ([
      axle,
      {
        at: [x, y, z],
        turn,
        drop,
      },
    ]) =>
      [1, -1].map((side) =>
        group(
          axle + (side > 0 ? " left wheel" : " right wheel"),
          [
            Tire({ axle }), Rim({ axle, spokes, accent }),
            Brake({ axle, accent }).pin([0, drop, 0], { by: [0, 0, 0], spin: turn * side, ...through }),
          ],
          through,
        )
          .lay(side > 0 ? "left" : "right")
          .pin([side * x, y, z], { by: [0, 0, 0], ...through }),
      ),
  )
