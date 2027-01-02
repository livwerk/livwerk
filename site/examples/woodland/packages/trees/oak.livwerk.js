import { bark, cosd, sind } from "livwerk"
import { chance, grow, params, WOOD } from "./grow.js"

export const part = {
  name: "Oak",
  provide: "plant.tree",
  note: "A broad crown on a short heavy trunk. Origin on the ground, the trunk goes 0.5 m below",
  params: { ...params, height: params.height(9, 3, 24), wide: { value: 1, min: 0.6, max: 1.5, note: "Width of the crown" } },
  ...WOOD,
}

export default ({ height: h, seed, lush, detail, wide, ages }) => {
  const { roll, both, between } = chance(seed), fork = between(0.24, 0.31), lean = [both(0.02), both(0.02)], top = [lean[0] * h, fork * h, lean[1] * h]
  const stems = [{ path: [[0, -0.5, 0], [0, 0, 0], [lean[0] * 0.3 * h, fork * 0.5 * h, lean[1] * 0.4 * h], top, [lean[0] * 1.4 * h + both(0.05) * h, 0.62 * h, lean[1] * 1.4 * h + both(0.05) * h]] }], crown = []
  const limbs = 6, start = roll() * 360
  for (let i = 0; i < limbs; i++) {
    const turn = start + (360 / limbs) * i + both(18), far = between(0.27, 0.37) * wide * h, end = between(0.5, 0.7) * h, from = (fork - 0.03 + 0.05 * (i % 3)) * h
    const on = (t, y) => [top[0] + sind(turn + 14 * t) * far * t, y, top[2] + cosd(turn + 14 * t) * far * t]
    stems.push({ path: [[top[0] * 0.9, from, top[2] * 0.9], on(0.35, from + (end - from) * 0.42), on(0.75, from + (end - from) * 0.72), on(1, end)] })
    for (const [t, y, k] of [[1.02, end + 0.02 * h, 1], [0.66, end + 0.12 * h, 1.1], [0.95, end - 0.1 * h, 0.78], [0.5, end - 0.03 * h, 0.8]]) crown.push({ at: on(t, y + both(0.02) * h), size: [0.155, 0.072, 0.155].map((s) => s * k * h * between(0.85, 1.15)), hollow: 0.35 })
  }
  for (let i = 0; i < 5; i++) crown.push({ at: [top[0] + sind(i * 137) * 0.1 * h * (i > 0), (0.9 - 0.035 * i) * h, top[2] + cosd(i * 137) * 0.13 * h * (i > 0)], size: [0.16 * h, 0.075 * h, 0.16 * h], hollow: 0.3 })
  return grow("oak", {
    seed, height: h, detail, lush, ages, stems, crown, points: 3000, base: 0.041 * h, flare: 0.45, lobes: 0.07, wander: 0.42, sag: 0.05, power: 2.3, thin: 0.011,
    bark: bark({ color: "#7b6b57", dark: "#2c241c", ridge: 42, depth: 14, green: 0.25, grey: 0.4 }).cut({ mm: 2.2 }).mat, tint: { base: [1, 1, 1], mottle: 0.25 },
    leaf: { many: 12500, scale: 0.86, under: 0.03, up: 0.35, spread: 1.1 },
  })
}
