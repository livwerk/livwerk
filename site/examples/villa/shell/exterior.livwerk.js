import { group, look } from "livwerk"
import { attic, ceiling, roof, storey } from "../plan.livwerk.js"
import { planks, span } from "../lib/parts.livwerk.js"
import { concrete, paint, plankLook } from "../stock.livwerk.js"

const zinc = look({ name: "zinc", color: "#6b6e70", rough: 0.46, metal: 0.55 })
const steel = look({ name: "steel", color: "#c0c0c2", rough: 0.28, metal: 1 })

export default () => {
  const poured = concrete.cut({ tile: [1.8, 0.9], tie: [0.6, 0.45], many: [4, 4] }).polish(0.1)
  const block = (name, a, b, round = 0.01) => { span(name, a, b, undefined, round).material = poured }
  block("roofSlab", [-13.2, attic + 0.04, -9.2], [14.2, roof, 11])
  for (const [a, b] of [[-12.15, -4.95], [5.95, 13.15]]) block("balcony", [a, ceiling + 0.1, 8.15], [b, storey - 0.03, 10.2])
  for (const x of [-12.05, -5.05, 6.05, 13.05]) block("column", [x - 0.155, -0.3, 9.875], [x + 0.155, attic + 0.02, 10.185], 0.012)
  const plank = (name, o) => planks(name, plankLook.cedar, { wide: 0.122, gap: 0.006, long: 3.6, side: -1, ...o })
  plank("soffitSouth", { x0: -13.14, x1: 14.14, z0: 8.17, z1: 10.94, y0: attic + 0.02, y1: attic + 0.038, seed: 3 })
  plank("soffitWest", { x0: -12.1, x1: -5, z0: 8.17, z1: 10.15, y0: ceiling + 0.08, y1: ceiling + 0.098, seed: 11 })
  plank("soffitEast", { x0: 6, x1: 13.1, z0: 8.17, z1: 10.15, y0: ceiling + 0.08, y1: ceiling + 0.098, seed: 13 })
  span("fasciaSouth", [-13.28, attic + 0.015, 11.06], [14.28, roof + 0.03, 11.085], zinc)
  span("fasciaWest", [-13.285, attic + 0.015, -9.28], [-13.26, roof + 0.03, 11.085], zinc)
  span("fasciaEast", [14.26, attic + 0.015, -9.28], [14.285, roof + 0.03, 11.085], zinc)
  span("fasciaRailSouth", [-13.2, roof - 0.12, 11], [14.2, roof - 0.04, 11.06], paint.shadow, 0)
  span("fasciaRailWest", [-13.26, roof - 0.12, -9.2], [-13.2, roof - 0.04, 11], paint.shadow, 0)
  span("fasciaRailEast", [14.2, roof - 0.12, -9.2], [14.26, roof - 0.04, 11], paint.shadow, 0)
  for (const [x0, x1] of [[-12.1, -5], [6, 13.1]]) {
    const parts = [], rail = (a, b) => {
      const flat = a[1] === b[1], long = flat ? b[0] - a[0] : b[1] - a[1], n = Math.max(1, Math.round(long / 1.45)), p = (t) => (flat ? [a[0] + long * t, a[1]] : [a[0], a[1] + long * t])
      for (let i = 0; i < n; i++) { const [q, s] = [p((i + 0.006) / n), p((i + 0.994) / n)]; parts.push(span("balustrade", [q[0] - (flat ? 0 : 0.001), storey + 0.028, q[1] - (flat ? 0.001 : 0)], [s[0] + (flat ? 0 : 0.001), storey + 1.03, s[1] + (flat ? 0.001 : 0)], paint.railGlass, 0)) }
      parts.push(span(flat ? "handrail" : "handrailSide", [a[0] - 0.019, storey + 1.03, a[1] - 0.019], [b[0] + 0.019, storey + 1.052, b[1] + 0.019], steel, 0.004))
    }
    rail([x0, 10.15], [x1, 10.15]); rail([x0, 8.2], [x0, 10.15]); rail([x1, 8.2], [x1, 10.15])
    group("balconyRail", parts, { through: true })
  }
}
