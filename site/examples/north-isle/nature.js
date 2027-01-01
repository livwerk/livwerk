import { box, livwerk, look, rand } from "livwerk"

const gray = () => look({ color: "#85827a", rough: 0.95, on: { noise: 180, bump: 6, mix: 0.5, color: "#69665e" } })

export const spruce = (seed, tall = 1) => () => {
  const high = 11 * tall, rings = 9
  const crown = Array.from({ length: rings }, (_, i) => {
    const k = i / (rings - 1), r = (2.5 * (1 - k) ** 0.9 + 0.22) * (0.85 + 0.3 * rand(seed * 31 + i))
    return { at: [0.25 * (rand(seed + i * 7) - 0.5), 1.5 + k * (high - 2), 0.25 * (rand(seed + i * 13) - 0.5)], size: [r, 0.55, r], hollow: 0.1 }
  })
  livwerk.mesh.tree({
    id: "spruce", height: high, seed, stems: [{ path: [[0, -0.5, 0], [0, 0, 0], [0.06, high * 0.5, 0.04], [0, high, 0]] }], crown, points: 1500, sag: 0.16, power: 2.1, base: 0.19 * tall,
    bark: look({ color: "#55463a", rough: 0.97 }).mat, leaf: { many: 9000, size: 0.17, up: 0.25, deep: 0.9, colors: [[0.018, 0.05, 0.022], [0.05, 0.1, 0.035]] },
  })
}

export const birch = (seed) => () => {
  livwerk.mesh.tree({
    id: "birch", height: 7.5, seed, points: 1400, base: 0.1, sag: 0.14, wander: 0.35,
    bark: look({ color: "#cfcabd", rough: 0.85, on: { noise: [160, 30], color: "#3c3833", mix: 0.55 } }).mat, leaf: { many: 6500, size: 0.12, deep: 0.5, colors: [[0.1, 0.19, 0.035], [0.24, 0.3, 0.06]] },
  })
}

export const bush = () => {
  livwerk.mesh.tree({
    id: "bush", height: 1, seed: 6, stems: [[0.3, 0.1], [-0.28, 0.16], [0.05, -0.3]].map(([x, z]) => ({ path: [[0, -0.1, 0], [x * 0.6, 0.35, z * 0.6], [x, 0.7, z]] })),
    crown: [{ at: [0, 0.5, 0], size: [0.75, 0.42, 0.75], hollow: 0.2 }], points: 400, base: 0.03, bark: look({ color: "#5d4c3b", rough: 0.95 }).mat,
    leaf: { many: 1500, size: 0.09, deep: 0.8, colors: [[0.05, 0.1, 0.02], [0.14, 0.17, 0.05]] },
  })
}

export const boulder = (seed, size = [1.9, 1.2, 1.6]) => () => livwerk.stone.rock({ id: "rock", size, seed, mat: gray().mat })

export const stones = () => {
  const mat = gray()
  return Array.from({ length: 22 }, (_, i) => {
    const line = i < 9 ? 0 : i < 16 ? 1 : 2, n = [9, 7, 6][line], k = i - [0, 9, 16][line]
    return box("stone", { size: [2.3 / n * (0.85 + 0.25 * rand(i)), 0.3, 0.55 - line * 0.1], round: 0.07, mat }).at([-1.1 + (k + 0.5) * 2.2 / n, -0.05 + line * 0.28, 0.06 * (rand(i + 50) - 0.5)], { spin: 8 * (rand(i + 90) - 0.5) })
  })
}

export const fence = () => {
  const mat = { color: "#8b8272", rough: 0.9 }
  return [box("post", { size: [0.11, 1.5, 0.11], round: 0, mat }).at([-1.2, -0.3, 0]), ...[0.35, 0.68, 1].map((y, i) => box("rail", { size: [2.46, 0.1, 0.035], round: 0, mat }).at([0, y, 0.07], { spin: (i - 1) * 0.4 }))]
}
