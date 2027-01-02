import { bark, cosd, group, livwerk, rand, sind, solid } from "livwerk"
import { blossoms } from "./blossom.js"

export const part = {
  name: "Cherry tree",
  provide: "plant.tree",
  note: "In full blossom. Origin on the ground, the trunk goes 0.4 m below",
  params: {
    height: { value: 4.6, min: 1.5, max: 12, unit: "m" },
    lean: { value: 0.3, min: -1, max: 1, note: "Leans to the left, or to the right below 0" },
    bloom: { value: 1, min: 0, max: 1.6, note: "How many blossoms" },
    detail: { value: 1, min: 0.15, max: 2, note: "1 near the camera, 0.3 far away" },
    seed: { value: 1, min: 1, max: 999, step: 1 },
  },
  physics: { density: 650 },
}

let count = 0
export default ({ height: h, lean, bloom, detail, seed }) => {
  let n = seed * 53
  const both = (k) => (rand(n++) * 2 - 1) * k, id = "cherry-" + ++count, x = lean * 0.3, top = [x * h, 0.34 * h, both(0.03) * h], stems = [{ path: [[0, -0.4, 0], [0, 0, 0], [x * 0.3 * h, 0.17 * h, both(0.03) * h], top] }], crown = [], start = rand(n++) * 360
  for (let i = 0; i < 6; i++) {
    const a = start + i * 60 + both(16), far = (0.34 + both(0.07)) * h, end = (0.62 + both(0.1)) * h, on = (t, y) => [top[0] + sind(a + 18 * t) * far * t, y, top[2] + cosd(a + 18 * t) * far * t]
    stems.push({ path: [top, on(0.35, 0.47 * h), on(0.7, end), on(1, end + 0.02 * h)] })
    for (const [t, y, s] of [[1.05, end, 1], [0.75, end + 0.07 * h, 1.05], [0.45, end + 0.13 * h, 0.95]]) crown.push({ at: on(t, y), size: [0.15 * s * h, 0.065 * s * h, 0.15 * s * h], hollow: 0.2 })
  }
  crown.push({ at: [top[0], 0.83 * h, top[2]], size: [0.2 * h, 0.08 * h, 0.2 * h], hollow: 0.2 })
  const size = Math.min(2, detail ** -0.45)
  livwerk.mesh.tree({
    id, seed, height: h, wind: true, stems, crown, points: 2600, base: 0.034 * h, tip: 0.003, flare: 0.5, lobes: 0.1, roots: 5, rough: 0.0016 * h, wander: 0.5, sag: 0.07, power: 2.3, thin: 0.007 / Math.sqrt(detail), fine: Math.max(0.62, Math.min(1.5, Math.sqrt(detail))), tile: 0.9,
    bark: bark({ color: "#4b3c36", dark: "#1d1614", ridge: 30, length: 60, depth: 6, grey: 0.35, flake: 0.3 }).cut({ mm: 2 }).mat,
    ...(bloom && { leaf: { mat: "blossom", cells: blossoms(), many: Math.round(5200 * bloom * detail), scale: [0.8 * size, 1.25 * size], rows: 1, fold: detail < 0.5 ? 0 : 0.14, droop: 0.1, round: 0.6, warm: 0, dark: [-h, 0], under: 0.02, up: 0.2, spread: 1.2 } }),
  })
  return group("cherry", [solid("tree", id)], { float: true, spots: { base: [0, 0, 0] } })
}
