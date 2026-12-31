import { group, mat, params, render } from "livwerk"
import fir from "./fir.livwerk.js"
import present from "./present.livwerk.js"

const P = params({
  theme: { value: "classic", of: ["classic", "nordic"], note: "Color scheme" },
  star: { value: 0.25, min: 0.18, max: 0.31, unit: "m", note: "Star radius" },
  bauble: { value: 1, min: 0.7, max: 1.15, note: "Bauble scale" },
  ribbon: { value: 0.16, min: 0.12, max: 0.19, unit: "m", note: "Ribbon width" },
  gift: { value: 1, min: 0.72, max: 1.18, unit: "m", note: "Gift width" },
})

const T = {
  classic: { primary: "#b70e32", secondary: "#086755", accent: "#ffc468", neutral: "#ffefd4", metal: mat.gold() },
  nordic: { primary: "#23406b", secondary: "#e8ecee", accent: "#b9c7d6", neutral: "#f7f4ec", metal: mat.silver() },
}[P.theme]

const tree = fir({ star: P.star, bauble: P.bauble, T })
const gift = present({ size: P.gift, ribbon: P.ribbon, T }).at([-0.95 - 0.47 * P.gift, 0, 0.86], { spin: 17 })
gift.state("closed", { Lid: { up: 0 } }).state("open", { Lid: { up: 0.35, spin: 20 }, Bow: { up: 0.35, spin: 20 } })
gift.onClick(() => gift.toggle("open", "closed"))
const lights = tree.select({ tag: "light" })
tree.onClick(() => lights.toggle())
render("snownight", { from: { left: 8, up: 10 }, frame: 0.9, size: [1200, 900] })
export default group("Scene", [tree, gift])
