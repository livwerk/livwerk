import { box, cosd, livwerk, look, rand, sind } from "livwerk"

const gray = () => look({ color: "#85827a", rough: 0.95, on: { noise: 180, bump: 6, mix: 0.5, color: "#69665e" } })

export const bush = () => {
  const crown = Array.from({ length: 7 }, (_, i) => ({ at: [0.42 * sind(i * 137), 0.34 + 0.2 * rand(i), 0.42 * cosd(i * 137)], size: [0.36, 0.3, 0.36], hollow: 0 }))
  livwerk.mesh.tree({
    id: "bush", height: 1.1, seed: 6, wind: true, stems: [[0.3, 0.1], [-0.28, 0.16], [0.05, -0.3]].map(([x, z]) => ({ path: [[0, -0.1, 0], [x * 0.5, 0.18, z * 0.5], [x, 0.4, z]] })),
    crown, points: 900, kill: 0.06, reach: 0.5, step: 0.05, base: 0.025, tip: 0.004, bark: look({ color: "#5d4c3b", rough: 0.95 }).mat,
    leaf: { many: 2600, size: 0.07, under: 0.03, deep: 0.5, colors: [[0.07, 0.12, 0.025], [0.17, 0.2, 0.06]] },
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
