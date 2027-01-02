import { crowd, livwerk, solid } from "livwerk"
import { dice } from "../lib/mesh.livwerk.js"
import { sprigCard } from "../plants/bouquet.livwerk.js"
import { shoreAt } from "../plan.livwerk.js"
import { groundAt } from "./land.livwerk.js"

const { sin, cos, PI } = Math
const barks = () => { for (const [name, color] of [["barkGrey", "#6d6252"], ["barkPine", "#7a5a44"]]) livwerk.mat.set({ name, color, set: { "surf.rough": 0.95 } }) }

export const shrub = (id, seed, colors, high = 1.15) => {
  barks()
  const r = dice(seed), crown = Array.from({ length: 9 }, () => { const a = r() * 2 * PI, q = 0.36 * Math.sqrt(r()); return { at: [q * cos(a), high * (0.42 + 0.34 * r()), q * sin(a)], size: [0.34, 0.27, 0.34], hollow: 0.3 } })
  const stems = [0, 1, 2, 3].map((k) => { const a = k * 1.6 + r(); return { path: [[0, -0.1, 0], [0.05 * cos(a), 0.08, 0.05 * sin(a)], [0.24 * cos(a), high * 0.45, 0.24 * sin(a)]] } })
  livwerk.mesh.tree({ id, seed, height: high, stems, crown, points: 1100, base: 0.022, bark: "barkGrey", leaf: { cells: sprigCard().cells, mat: "sprigCard", many: 1500, size: 0.2, scale: [0.75, 1.25], colors, deep: 0.6, under: 0.012 } })
  return solid(id)
}
export const pine = (id, seed) => {
  barks()
  const r = dice(seed), H = 9.5, stems = [{ path: [[0, -0.4, 0], [0.1, 1.5, 0], [0.5, 4, 0.2], [0.2, 6.2, 0.1], [0.4, 7.4, 0]] }], crown = []
  for (let k = 0; k < 9; k++) { const a = (k / 9) * 2 * PI + 0.4 * r(), out = 1.6 + 2.2 * r(), y = 7.7 + 0.9 * r() - 0.12 * out; stems.push({ path: [[0.35, 5.2 + 1.6 * r(), 0.1], [out * 0.5 * cos(a), 6.9 + 0.4 * r(), out * 0.5 * sin(a)], [out * cos(a), y - 0.2, out * sin(a)]] }); crown.push({ at: [out * cos(a), y, out * sin(a)], size: [1.35, 0.42, 1.35], hollow: 0.1 }) }
  crown.push({ at: [0.2, 8.7, 0], size: [1.9, 0.5, 1.9], hollow: 0.1 })
  livwerk.mesh.tree({ id, seed, height: H, stems, crown, points: 4200, base: 0.21, open: 0.45, bark: "barkPine", leaf: { many: 42000, size: 0.075, up: 0.7, colors: [[0.12, 0.2, 0.08], [0.2, 0.3, 0.12]], deep: 0.8 } })
  return solid(id)
}

export default () => {
  const r = dice(29), kinds = [shrub("shrubA", 1, [[0.14, 0.21, 0.09], [0.26, 0.34, 0.16]]), shrub("shrubB", 2, [[0.17, 0.23, 0.12], [0.3, 0.36, 0.22]], 0.95), shrub("shrubC", 3, [[0.1, 0.17, 0.07], [0.2, 0.29, 0.12]], 1.3)], list = []
  for (let i = 0; i < 150; i++) { const x = -44 + 88 * r(), z = shoreAt(x) - 0.4 - 1.4 * r() - (Math.abs(x) > 17 ? 6 * r() : 0); list.push({ at: [x, groundAt(x, z) - 0.05, z], spin: 360 * r(), scale: (Math.abs(x) < 14 ? 0.55 : 0.9) * (0.75 + 0.6 * r()), kind: Math.floor(3 * r()) }) }
  for (let i = 0; i < 520; i++) {
    const a = r() * 2 * PI, q = 30 + 70 * r() ** 1.2, x = q * cos(a), z = -4 + q * sin(a)
    if (z < shoreAt(x) - 3 && (Math.abs(x) > 24 || z < -26) && x > -88 && x < 88 && z > -29) list.push({ at: [x, groundAt(x, z) - 0.06, z], spin: 360 * r(), scale: 1 + 1.5 * r(), kind: Math.floor(3 * r()) })
  }
  crowd("shrubs", kinds, list.filter(({ at: [x, , z] }) => !(x > -13.6 && x < 14.6 && z < 22)))
  crowd("pines", [pine("pineA", 4), pine("pineB", 9)], [[20.5, 12, 0], [27, 19, 1], [31, 6, 0], [-22, 16, 1], [-29, 8, 0], [-34, 19, 1], [38, 14, 1]].map(([x, z, kind], i) => ({ at: [x, groundAt(x, z) - 0.1, z], spin: i * 77, scale: 0.9 + 0.08 * (i % 3), kind })))
}
