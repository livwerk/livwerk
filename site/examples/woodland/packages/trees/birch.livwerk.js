import { cosd, look, sind } from "livwerk"
import { chance, grow, params, WOOD } from "./grow.js"

export const part = {
  name: "Birch",
  provide: "plant.tree",
  note: "Slender, white bark, fine twigs that hang. Origin on the ground, the trunk goes 0.5 m below",
  params: { ...params, height: params.height(10, 3, 22), stems: { value: 1, min: 1, max: 3, step: 1, note: "Trunks from one root" } },
  ...WOOD,
}

export default ({ height: h, seed, lush, detail, stems: trunks, ages }) => {
  const { roll, both, between } = chance(seed), stems = [], crown = []
  for (let n = 0; n < trunks; n++) {
    const tall = h * (n ? between(0.78, 0.92) : 1), away = trunks > 1 ? 0.13 : 0, side = roll() * 60 + n * 130, bend = [both(0.018), both(0.018)]
    const core = (t) => [(sind(side) * away * t + bend[0] * Math.sin(t * 4)) * tall, t * tall, (cosd(side) * away * t + bend[1] * Math.sin(t * 3)) * tall]
    stems.push({ path: [[0, -0.5, 0], [sind(side) * 0.1 * n, 0, cosd(side) * 0.1 * n], ...[0.2, 0.42, 0.64, 0.84, 0.97].map(core)] })
    const limbs = 13, start = roll() * 360
    for (let i = 0; i < limbs; i++) {
      const t = 0.3 + (0.58 * i) / limbs, turn = start + i * 137.5 + both(14), far = tall * (0.06 + 0.17 * Math.sin(Math.PI * Math.min(1, (t - 0.16) / 0.86) ** 1.1)) * between(0.8, 1.15), base = core(t)
      const on = (k, up) => [base[0] + sind(turn) * far * k, base[1] + up * tall, base[2] + cosd(turn) * far * k]
      stems.push({ path: [base, on(0.45, 0.065), on(0.85, 0.095), on(1.05, 0.075)] })
      for (const [k, up, s] of [[0.98, 0.04, 1], [0.62, 0.075, 0.95], [1.05, -0.03, 0.72]]) crown.push({ at: on(k, up), size: [0.066 * tall * s, 0.056 * tall * s, 0.066 * tall * s], hollow: 0.1 })
    }
    crown.push({ at: core(0.95), size: [0.05 * tall, 0.07 * tall, 0.05 * tall], hollow: 0 }, { at: core(0.86), size: [0.075 * tall, 0.06 * tall, 0.075 * tall], hollow: 0 })
  }
  return grow("birch", {
    seed, height: h, detail, lush, ages, stems, crown, points: 3200, kill: 0.022 * h, base: 0.0155 * h, flare: 0.45, lobes: 0.04, wander: 0.3, sag: 0.24, pull: [0, -0.1, 0], power: 2.15, thin: 0.008,
    bark: look({ color: "#e4dfd2", rough: 0.78, on: { noise: [150, 16], color: "#2e2a26", mix: 0.5, bump: 1.5 } }).mat,
    tint: { base: [0.3, 0.22, 0.18], mottle: 0.12, layers: [{ y: [-2, -1], color: [3.3, 4.4, 5.2], thick: 0.035 }, { y: [0.11 * h, -0.02 * h], color: [0.32, 0.29, 0.26], wave: [0.06 * h, 2.2] }] },
    leaf: { many: 9000, scale: 0.72, under: 0.014, up: -0.55, spread: 0.9, droop: 0.25 },
  })
}
