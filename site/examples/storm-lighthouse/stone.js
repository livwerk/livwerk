import { crowd, livwerk, look, rand, solid, waterfall } from "livwerk"

const gray = look({ color: "#5d5853", rough: 0.92, on: { noise: 220, bump: 8, mix: 0.5, color: "#3f3b38" } })
const kinds = [[2.6, 1.9, 2.1], [1.8, 2.6, 1.7], [3.4, 1.5, 2.4]].map((size, i) => {
  livwerk.stone.rock({ id: "reef rock " + i, size, seed: 11 + i * 7, mat: gray.mat })
  livwerk.uv.facet({ id: "reef rock " + i })
  return solid("reef rock " + i)
})

function shore(isle, turn) {
  for (let r = 108; r > 20; r -= 0.5) {
    const x = Math.sin(turn) * r, z = Math.cos(turn) * r
    if (isle.level(x, z) > 0) return [x, z, r]
  }
  return null
}

export function rocks(isle, seed) {
  const list = []
  for (let i = 0; i < 220; i++) {
    const turn = i / 220 * 2 * Math.PI + 0.02 * rand(seed + i), at = shore(isle, turn)
    if (!at) continue
    const out = 0.4 + 5 * rand(seed * 3 + i) ** 2, x = at[0] + Math.sin(turn) * out, z = at[1] + Math.cos(turn) * out
    list.push({ at: [x, Math.min(isle.level(x, z), 0.3) - 0.7, z], spin: 360 * rand(i * 5), scale: 0.6 + 1.6 * rand(seed + i * 9) ** 3, kind: i % 3 })
  }
  return crowd("shore rocks", kinds, list)
}

export function skerries(isle, seed) {
  const list = []
  for (let k = 0; k < 6; k++) {
    const turn = 0.35 + k * 0.42 + 0.3 * rand(seed + k), at = shore(isle, turn)
    if (!at) continue
    const far = 14 + 22 * rand(seed * 5 + k), x = at[0] + Math.sin(turn) * far, z = at[1] + Math.cos(turn) * far
    for (let j = 0; j < 4; j++) {
      const px = x + 6 * (rand(k * 9 + j) - 0.5), pz = z + 6 * (rand(k * 7 + j) - 0.5), bed = isle.level(px, pz)
      list.push({ at: [px, bed - 0.5, pz], spin: 360 * rand(k * 3 + j), scale: (2 + 2.6 * rand(k * 4 + j) - bed) / 2, kind: (k + j) % 3 })
    }
  }
  return crowd("skerries", kinds, list)
}

export function brook(isle, turn, width) {
  const [x, z, r] = shore(isle, turn), way = [Math.sin(turn), Math.cos(turn)]
  let back = r
  while (back > r - 30 && (isle.slope(way[0] * back, way[1] * back) > 0.8 || isle.level(way[0] * back, way[1] * back) < 8)) back -= 0.5
  return waterfall("brook", { from: [way[0] * back, isle.level(way[0] * back, way[1] * back) + 0.15, way[1] * back], to: [x + way[0] * 5, 0, z + way[1] * 5], width })
}
