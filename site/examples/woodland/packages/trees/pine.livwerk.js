import { bark, cosd, sind } from "livwerk"
import { chance, grow, params, WOOD } from "./grow.js"

export const part = {
  name: "Pine",
  provide: "plant.tree",
  note: "Bare trunk turning orange towards flat clouds of needles. Origin on the ground, the trunk goes 0.5 m below",
  params: { ...params, height: params.height(13, 4, 32), windswept: { value: 0.25, min: 0, max: 1, note: "Leans to the left like a tree by the sea" } },
  ...WOOD,
}

export default ({ height: h, seed, lush, detail, windswept, ages }) => {
  const { roll, both, between } = chance(seed), bend = both(0.014), away = both(0.02), lean = 0.34 * windswept
  const core = (t) => [(lean * t ** 1.6 + bend * Math.sin(t * 4)) * h, t * h, away * h * t]
  const stems = [{ path: [[0, -0.5, 0], [0, 0, 0], ...[0.18, 0.36, 0.54, 0.72, 0.88, 0.96].map(core)] }], crown = [], limbs = 19, start = roll() * 360
  for (let i = 0; i < limbs; i++) {
    const k = i / (limbs - 1), t = 0.42 + 0.5 * k, turn = start + i * 137.5 + both(20), far = h * (0.1 + 0.17 * Math.sin(Math.PI * (0.2 + 0.72 * k)) * between(0.75, 1.2)) * (1 - 0.35 * k), base = core(t)
    const push = 1 + windswept * 0.5 * sind(turn), on = (s, up) => [base[0] + sind(turn) * far * s * push, base[1] + up * h, base[2] + cosd(turn) * far * s]
    stems.push({ path: [base, on(0.4, 0.002), on(0.78, 0.018), on(1, 0.05)] })
    for (const [s, up, size] of [[1, 0.055, 1], [0.66, 0.045, 0.92], [0.95, 0.02, 0.6]]) crown.push({ at: on(s, up), size: [0.082 * h * size, 0.022 * h * size, 0.082 * h * size].map((x) => x * between(0.85, 1.15)), hollow: 0 })
  }
  for (const [t, s] of [[0.99, 0.055], [0.94, 0.085]]) crown.push({ at: core(t), size: [s * h, 0.026 * h, s * h], hollow: 0 })
  return grow("pine", {
    seed, height: h, detail, lush, ages, stems, crown, points: 3200, kill: 0.02 * h, reach: 0.14 * h, base: 0.0235 * h, flare: 0.22, lobes: 0.04, open: 0.6, apart: 2, wander: 0.3, sag: 0.04, power: 2.05, taper: 0.6, thin: 0.01,
    bark: bark({ color: "#8a6a50", dark: "#2a1d15", ridge: 64, length: 190, depth: 13, flake: 0.8, grey: 0.25 }).cut({ mm: 2.2 }).mat,
    tint: { base: [1, 1, 1], mottle: 0.2, layers: [{ y: [0.3 * h, 0.58 * h], color: [1.5, 0.92, 0.6], wave: [0.05 * h, 1.5] }] },
    leaf: { many: 15000, scale: 0.78, under: 0.02, up: 0.9, spread: 0.9, droop: 0.05 },
  })
}
