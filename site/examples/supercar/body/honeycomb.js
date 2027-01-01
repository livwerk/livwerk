import { plate, solid } from "livwerk"
import { field } from "../shape/outline.js"

export const slab2 = (name, pts, x, depth, o = {}) =>
  plate(name, { outline: pts.map((p) => (Array.isArray(p) ? [p[0] - 1.35, p[1]] : { ...p, at: [p.at[0] - 1.35, p.at[1]] })), depth, ...o }).pin(
    [x, 0, 0],
    { by: [0, 0, 0], spin: 90 },
  )

const HEX = [[-0.5, 0], [-0.27, -0.5], [0.27, -0.5], [0.5, 0], [0.27, 0.5], [-0.27, 0.5]]
const onto = (loop, p) => {
  let best = p
  let far = Infinity

  loop.forEach((a, i) => {
    const b = loop[(i + 1) % loop.length]
    const d = [b[0] - a[0], b[1] - a[1]]

    const t = Math.min(1, Math.max(0, ((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / (d[0] ** 2 + d[1] ** 2 || 1)))
    const q = [a[0] + d[0] * t, a[1] + d[1] * t]
    const l = Math.hypot(p[0] - q[0], p[1] - q[1])

    if (l < far) [far, best] = [l, q]
  })
  return best
}

export const honeycomb = (
  name,
  { outline, open = field(outline), box, w = 0.034, h = 0.019, wall = 0.0026, depth = 0.01, rim = 0.004, lean = 0, place, flip = false, mat },
) => {
  const xs = outline?.map((p) => p[0])
  const ys = outline?.map((p) => p[1])

  const [x0, y0, x1, y1] = box ?? [Math.min(...xs), Math.min(...ys), Math.max(...xs), Math.max(...ys)]
  const flat = []
  const tris = []
  const slope = (y1 - y0) * Math.abs(lean)

  const quad = (a, b, c, d) =>
    tris.push(
      ...(flip
        ? [[a, c, b], [a, d, c]]
        : [[a, b, c], [a, c, d]]),
    )
  for (let i = 0; x0 - slope + (i - 0.5) * w * 0.77 < x1 + slope; i++)
    for (let j = 0; y0 + (j - 0.5) * h < y1; j++) {
      const cy = y0 + (j + (i % 2) / 2) * h
      const cx = x0 - slope + i * w * 0.77

      const ring = (a, b) => HEX.map(([p, q]) => [cx + p * a + (q * b + cy - y0) * lean, cy + q * b])
      let edge = ring(w, h)
      const hole = ring(w - wall * 1.3, h - wall)
      const inside = edge.map((p) => open(...p))

      if (inside.every((d) => d <= 0) && open(cx + (cy - y0) * lean, cy) <= 0) continue
      if (outline) edge = edge.map((p, k) => (inside[k] < 0 ? onto(outline, p) : p))
      const at = flat.length
      if (!hole.every((p) => open(...p) > rim)) {
        flat.push(...edge.map((p) => [...p, 0]))
        quad(at, at + 1, at + 2, at + 3)
        quad(at, at + 3, at + 4, at + 5)
        continue
      }
      flat.push(...edge.map((p) => [...p, 0]), ...hole.map((p) => [...p, 0]), ...hole.map((p) => [...p, depth]))
      HEX.forEach((_, k) => {
        const n = (k + 1) % 6
        quad(at + k, at + n, at + 6 + n, at + 6 + k)
        quad(at + 6 + k, at + 6 + n, at + 12 + n, at + 12 + k)
      })
    }
  const pos = place ? place(flat) : flat.map(([x, y, d]) => [x, y, depth / 2 - d])
  return solid(name, { pos, tris, crease: 20, mat, float: true, through: true })
}

export const below = (skin, aim, drop) => (flat) =>
  skin.raycast(flat.map(([a, b]) => aim(a, b))).map((hit, i) => {
    if (hit) return hit.point.map((v, k) => v - hit.normal[k] * (drop + flat[i][2]))
    const { origin, direction } = aim(flat[i][0], flat[i][1])
    return origin.map((v, k) => v + direction[k] * 2)
  })
