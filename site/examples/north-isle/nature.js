import { box, cosd, livwerk, look, rand, sind } from "livwerk"

const gray = () => look({ color: "#85827a", rough: 0.95, on: { noise: 180, bump: 6, mix: 0.5, color: "#69665e" } })

export const spruce = (seed, tall = 1) => () => {
  const high = 11 * tall, rings = 12
  const stems = [{ path: [[0, -0.5, 0], [0, 0, 0], [0.06, high * 0.5, 0.04], [0, high, 0]] }], crown = []
  for (let i = 0; i < rings; i++) {
    const k = i / (rings - 1), y = 1 + k * (high - 1.5), r = 2.7 * (1 - k) ** 0.85 + 0.18
    for (let j = 0; j < 6; j++) {
      const turn = j * 60 + i * 37 + 20 * rand(seed + i * 11 + j), far = r * (0.72 + 0.4 * rand(seed * 7 + i * 5 + j)), at = (t, drop) => [sind(turn) * far * t, y - drop * far, cosd(turn) * far * t]
      if (i % 2 === 0 && j % 2 === 0 && far > 0.9) stems.push({ path: [[0, y + 0.1, 0], at(0.5, 0.06), at(1, 0.3)] })
      crown.push({ at: at(0.52, 0.14), size: [far * 0.5, 0.2 + far * 0.11, far * 0.5], hollow: 0 })
    }
    crown.push({ at: [0, y, 0], size: [r * 0.35, 0.4, r * 0.35], hollow: 0 })
  }
  livwerk.mesh.tree({
    id: "spruce", height: high, seed, stems, crown, points: 4200, kill: 0.22, reach: 1.6, step: 0.15, sag: 0.1, power: 2.1, base: 0.19 * tall, thin: 0.02,
    bark: look({ color: "#6b5847", rough: 0.97 }).mat, leaf: { many: 17000, size: 0.13, up: 0.35, deep: 0.4, colors: [[0.035, 0.085, 0.035], [0.1, 0.17, 0.055]] },
  })
}

export const birch = (seed) => () => {
  livwerk.mesh.tree({
    id: "birch", height: 7.5, seed, points: 3000, kill: 0.2, base: 0.1, sag: 0.14, wander: 0.35,
    bark: look({ color: "#cfcabd", rough: 0.85, on: { noise: [160, 30], color: "#3c3833", mix: 0.55 } }).mat, leaf: { many: 11000, size: 0.1, deep: 0.35, colors: [[0.1, 0.19, 0.035], [0.24, 0.3, 0.06]] },
  })
}

export const bush = () => {
  const crown = Array.from({ length: 7 }, (_, i) => ({ at: [0.42 * sind(i * 137), 0.34 + 0.2 * rand(i), 0.42 * cosd(i * 137)], size: [0.36, 0.3, 0.36], hollow: 0 }))
  livwerk.mesh.tree({
    id: "bush", height: 1.1, seed: 6, stems: [[0.3, 0.1], [-0.28, 0.16], [0.05, -0.3]].map(([x, z]) => ({ path: [[0, -0.1, 0], [x * 0.5, 0.18, z * 0.5], [x, 0.4, z]] })),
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
