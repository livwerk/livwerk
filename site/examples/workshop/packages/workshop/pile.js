import { rand } from "livwerk"

const { abs, ceil, cos, floor, hypot, max, min, PI, sin } = Math, CELL = 0.002, STEEP = 0.9

const lowest = (f) => {
  const search = (g) => { let [a, b] = [-STEEP, STEEP]; for (let i = 0; i < 22; i++) { const p = a + (b - a) * 0.382, q = a + (b - a) * 0.618; if (g(p) < g(q)) b = q; else a = p } return (a + b) / 2 }
  const along = (x) => { const z = search((v) => f(x, v)); return [x, z, f(x, z)] }
  const x = search((v) => along(v)[2])
  return along(x)
}

export const disc = (radius, thick) => ({ reach: radius, thick, inside: (u, v) => hypot(u, v) <= radius, rim: Array.from({ length: 30 }, (_, i) => { const a = (i * PI) / 12, r = i < 24 ? radius : radius * 0.5; return [r * cos(a), r * sin(a)] }) })
export const stick = (length, radius) => ({ reach: length / 2, thick: radius * 2, inside: (u, v) => abs(u) <= radius && abs(v) <= length / 2, rim: Array.from({ length: 18 }, (_, i) => [i % 2 ? radius * 0.6 : -radius * 0.6, length * (floor(i / 2) / 8 - 0.5)]) })

export function pile(pieces, { width, depth, height, floor: ground, nest = 0, seed = 1, tries = 3 }) {
  const cols = ceil(width / CELL), rows = ceil(depth / CELL), top = Float64Array.from({ length: cols * rows }, () => ground)
  const cell = (x, z) => max(0, min(rows - 1, floor((z + depth / 2) / CELL))) * cols + max(0, min(cols - 1, floor((x + width / 2) / CELL)))
  let n = seed * 4001
  return pieces.map((piece) => {
    const { reach, thick, rim, inside } = piece, found = []
    for (let k = 0; k < tries; k++) {
      const x = (rand(n++) * 2 - 1) * (width / 2 - reach), z = (rand(n++) * 2 - 1) * (depth / 2 - reach), turn = rand(n++) * 2 * PI, [c, s] = [cos(turn), sin(turn)]
      if (nest && hypot(x, z) < nest + reach) continue
      const spots = rim.map(([u, v]) => { const p = u * c - v * s, q = u * s + v * c; return [p, q, top[cell(x + p, z + q)]] })
      const [gx, gz, y] = lowest((a, b) => max(...spots.map(([p, q, h]) => h - a * p - b * q))), high = y + reach * hypot(gx, gz) + thick
      if (high < height) found.push({ x, y, z, gx, gz, c, s, high })
    }
    if (!found.length) return null
    const { x, y, z, gx, gz, c, s } = found.reduce((a, b) => (b.high < a.high ? b : a)), long = hypot(gx, 1, gz), up = [-gx / long, 1 / long, -gz / long], r = ceil(reach / CELL)
    for (let j = -r; j <= r; j++) for (let i = -r; i <= r; i++) {
      const [p, q] = [i * CELL, j * CELL]
      if (inside(p * c + q * s, q * c - p * s)) { const k = cell(x + p, z + q); top[k] = max(top[k], y + gx * p + gz * q + thick * long) }
    }
    const run = [-s, gz * c - gx * s, c], size = hypot(...run)
    return { piece, at: [x, y, z], up, run: run.map((v) => v / size) }
  }).filter(Boolean)
}
