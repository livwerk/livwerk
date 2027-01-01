import { budget, detail, params } from "livwerk"
import { aero, chassis, doors, hoods, interior } from "./car.js"
import { wheels } from "./wheel/index.js"

const P = params({
  spokes: { value: 10, min: 5, max: 14, step: 1, note: "Spokes per wheel" },
  doors: { value: 0, min: 0, max: 70, unit: "deg", note: "How far the doors swing up" },
  cover: { value: 0, min: 0, max: 48, unit: "deg", note: "Engine cover angle" },
  hood: { value: 0, min: 0, max: 45, unit: "deg", note: "Front hood angle" },
  paint: { value: "#d3d5d8", note: "Body paint" },
  accent: { value: "#e9540a", note: "Accent color" },
  only: { value: "all", of: ["all", "wheels", "body"], note: "Build section" },
})
budget({ near: 2, side: 512 })
detail(4)

if (P.only !== "body") wheels(P)
if (P.only !== "wheels") {
  const shell = chassis(P)
  aero(shell)
  interior(shell)
  doors(shell, P.doors)
  hoods(shell, P.hood, P.cover)
}
