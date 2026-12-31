import { along, ball, cosd, group, lathe, mat, plate, revolve, sind, tube, wood } from "livwerk"

export default function fir({ star = 0.25, bauble = 1, T }) {
  const foot = lathe("Walnut", { profile: [[0.3, 0], [0.33, 0.025], [0.33, 0.075], [0.31, 0.094], [0.22, 0.12], [0.17, 0.15], [0.13, 0.24], [0.125, 0.56]].map(([radius, height]) => ({ radius, height })), mat: wood({ color: "#8a4930", ring: 3.5 }).cut().polish(0.45) })
  const parts = [foot]
  const levels = [[0.39, 0.92, 1, 12, 9], [0.9, 0.76, 0.91, 11, 8], [1.36, 0.59, 0.8, 10, 7], [1.78, 0.43, 0.71, 9, 5]]
  levels.forEach(([base, r, h, waves, n], j) => {
    const skirt = revolve("Pine", { key: "tier-" + j, profile: [[0.08, 0.075], [0.86, 0.026], [0.99, 0.018], [1, 0.044], [0.95, 0.106], [0.74, 0.3], [0.46, 0.58], [0.19, 0.85], [0.048, 0.992]].map(([a, b]) => ({ radius: a * r, height: b * h })), curve: true, wave: { count: waves, radius: 0.04 * r, height: 0.05 * r, twist: 9 }, mat: { color: T.secondary, rough: 0.57, sheen: 0.16 } }).pin([0, base, 0], { by: "origin" })
    const ring = { path: "ring", from: 0.22, wave: 0.07, waves: n, start: j * 17 }
    const wire = along(skirt, { ...ring, count: n * 12, offset: 0.007 }, (at) => at.point)
    parts.push(skirt, tube("Garland", { path: wire, loop: true, radius: 0.007, mat: T.metal }))
    parts.push(along(skirt, { ...ring, count: n * 3, offset: 0.012, start: j * 17 + 13 }, (at, i) => ball("Light", { radius: 0.02, key: j + "-" + i, tags: "light", mat: mat.emissive({ temperature: 2700, power: 4 }) }).center(at)))
    parts.push(along(skirt, { ...ring, count: n, offset: 0.06 }, (at, i) => ball("Bauble", { radius: 0.08 * bauble, key: j + "-" + i, tags: "bauble", mat: [T.primary, T.metal, T.neutral][(i + j) % 3].color ? T.metal : { color: [T.primary, T.accent, T.neutral][(i + j) % 3], rough: 0.2, coat: 0.5 } }).center(at)))
  })
  parts.push(plate("Star", { outline: Array.from({ length: 10 }, (_, i) => { const k = i % 2 ? star * 0.45 : star; return [k * sind(36 * i), k * cosd(36 * i)] }), depth: 0.06, mat: T.metal }).pin([0, 2.47 + star * 0.5, 0], { by: "origin" }))
  return group("Tree", parts)
}
