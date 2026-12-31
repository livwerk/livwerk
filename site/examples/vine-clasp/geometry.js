import { clamp } from "livwerk"

export const add = (a, b, k = 1) => [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
export const sub = (a, b) => add(a, b, -1)
export const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
export const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
export const unit = (a) => {
  const l = Math.hypot(...a) || 1
  return a.map((v) => v / l)
}
export const mix = (a, b, t) => a.map((v, k) => v + (b[k] - v) * t)
export const range = (n, fn) => Array.from({ length: n }, (_, i) => fn(i))
export const ease = (from, to, x) => {
  const t = clamp((x - from) / (to - from), 0, 1)
  return t * t * (3 - 2 * t)
}

export const mesh = () => ({ pos: [], tris: [] })

export const grid = (m, rows, { shut = false } = {}) => {
  const base = m.pos.length, wide = rows[0].length, last = shut ? wide : wide - 1
  for (const row of rows) m.pos.push(...row)
  for (let i = 0; i + 1 < rows.length; i++) for (let j = 0; j < last; j++) {
    const a = base + i * wide + j, b = base + i * wide + ((j + 1) % wide)
    m.tris.push([a, b, b + wide], [a, b + wide, a + wide])
  }
  return base
}

export const spline = (points, per = 16) => {
  const at = (i) => points[clamp(i, 0, points.length - 1)]
  const curve = range((points.length - 1) * per, (k) => {
    const i = Math.floor(k / per), t = (k % per) / per
    const [a, b, c, d] = [at(i - 1), at(i), at(i + 1), at(i + 2)]
    return b.map((v, j) => 0.5 * (2 * v + (c[j] - a[j]) * t + (2 * a[j] - 5 * v + 4 * c[j] - d[j]) * t ** 2 + (3 * v - a[j] - 3 * c[j] + d[j]) * t ** 3))
  })
  return [...curve, at(points.length - 1)]
}

export const simplify = (rows, tolerance) => {
  const keep = new Set([0, rows.length - 1])
  const split = (a, b) => {
    const d = sub(rows[b], rows[a]).concat(rows[b][3] - rows[a][3]), long = d.reduce((s, v) => s + v * v, 1e-12)
    let far = tolerance, at = -1
    for (let i = a + 1; i < b; i++) {
      const e = rows[i].map((v, k) => v - rows[a][k])
      const t = clamp(e.reduce((s, v, k) => s + v * d[k], 0) / long, 0, 1)
      const off = Math.hypot(...e.map((v, k) => v - d[k] * t))
      if (off > far) [far, at] = [off, i]
    }
    if (at > 0) [keep.add(at), split(a, at), split(at, b)]
  }
  const half = rows.length >> 1
  keep.add(half)
  split(0, half)
  split(half, rows.length - 1)
  return [...keep].sort((a, b) => a - b)
}
