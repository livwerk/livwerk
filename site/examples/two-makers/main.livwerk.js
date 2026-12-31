import { params } from "livwerk"
import Bench from "@lin/tideline"
import Tram from "@yu/tram"

const { width, gap } = params({
  width: { value: 1.1, min: 0.7, max: 1.6, unit: "m", note: "Width of both benches" },
  gap: { value: 0.3, min: 0.1, max: 0.8, unit: "m", note: "Space between them" },
})

const original = Bench({ width })
Tram({ width }).beside(original, "right", { gap })
