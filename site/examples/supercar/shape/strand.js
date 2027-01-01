const { sin, cos, PI, hypot } = Math
export const add = (a, b, k = 1) => [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
const sub = (a, b) => add(a, b, -1)

const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2]

export const unit = (a) => {
  const l = hypot(...a) || 1
  return a.map((x) => x / l)
}
export const mesh = () => ({ pos: [], tris: [], uv: [] })
export const rope = (m, pts, r, sides, { shut = false, caps = true, from = 0 } = {}) => {
  const n = pts.length
  const way = (i) => unit(sub(pts[shut ? (i + 1) % n : Math.min(n - 1, i + 1)], pts[shut ? (i + n - 1) % n : Math.max(0, i - 1)]))

  let u = unit(cross(way(0), Math.abs(way(0)[1]) > 0.8 ? [1, 0, 0] : [0, 1, 0]))
  let s = from

  const base = m.pos.length
  const w = sides + 1
  const rows = shut ? n + 1 : n

  for (let i = 0; i < rows; i++) {
    const p = pts[i % n]
    const t = way(i % n)
    const R = typeof r === "function" ? r(i / (rows - 1)) : r

    u = unit(
      sub(
        u,
        t.map((x) => x * dot(u, t)),
      ),
    )
    const v = cross(t, u)
    if (i) s += hypot(...sub(p, pts[(i - 1) % n]))
    for (let k = 0; k <= sides; k++) {
      const a = (2 * PI * k) / sides
      m.pos.push(add(add(p, u, cos(a) * R), v, sin(a) * R))
      m.uv.push([(2 * PI * R * k) / sides, s])
    }
  }
  for (let i = 0; i + 1 < rows; i++)
    for (let k = 0; k < sides; k++) {
      const a = base + i * w + k
      m.tris.push([a, a + 1, a + w + 1], [a, a + w + 1, a + w])
    }
  if (!shut && caps)
    for (const [i, f] of [[0, 1], [rows - 1, 0]])
      for (let k = 1; k + 1 < sides; k++) {
        const a = base + i * w
        m.tris.push(f ? [a, a + k + 1, a + k] : [a, a + k, a + k + 1])
      }
  return s
}

export const grid = (m, nu, nv, f, uv, flip) => {
  const base = m.pos.length
  const w = nu + 1

  for (let j = 0; j <= nv; j++)
    for (let i = 0; i <= nu; i++) {
      m.pos.push(f(i / nu, j / nv))
      m.uv.push(uv(i / nu, j / nv))
    }
  for (let j = 0; j < nv; j++)
    for (let i = 0; i < nu; i++) {
      const a = base + j * w + i
      const q = [[a, a + 1, a + w + 1], [a, a + w + 1, a + w]]

      m.tris.push(...(flip ? q.map(([x, y, z]) => [x, z, y]) : q))
    }
}
export const noise = (seed) => {
  const h = (i, j) => {
    const s = sin(i * 127.1 + j * 311.7 + seed * 74.7) * 43758.5453
    return s - Math.floor(s)
  }
  return (x, y) => {
    const i = Math.floor(x)
    const j = Math.floor(y)
    const u = x - i
    const v = y - j
    const a = u * u * (3 - 2 * u)
    const b = v * v * (3 - 2 * v)

    return (h(i, j) * (1 - a) + h(i + 1, j) * a) * (1 - b) + (h(i, j + 1) * (1 - a) + h(i + 1, j + 1) * a) * b - 0.5
  }
}
