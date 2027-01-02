export const rounded = (pts, seg = 8) => {
  const out = []
  pts.forEach((p, i) => {
    const r = p[2] ?? 0
    const a = pts[(i + pts.length - 1) % pts.length]
    const b = pts[(i + 1) % pts.length]

    if (!r) return out.push([p[0], p[1]])
    const u = [a[0] - p[0], a[1] - p[1]]
    const v = [b[0] - p[0], b[1] - p[1]]
    const lu = Math.hypot(...u)
    const lv = Math.hypot(...v)
    const k = Math.min(r, lu * 0.49, lv * 0.49)

    const s = [p[0] + (u[0] / lu) * k, p[1] + (u[1] / lu) * k]
    const e = [p[0] + (v[0] / lv) * k, p[1] + (v[1] / lv) * k]

    for (let j = 0; j <= seg; j++) {
      const t = j / seg
      const q = (1 - t) ** 2
      const w = 2 * t * (1 - t)
      const z = t * t

      out.push([q * s[0] + w * p[0] + z * e[0], q * s[1] + w * p[1] + z * e[1]])
    }
  })
  return out
}

export const field = (poly) => {
  const seg = poly.map((p, i) => {
    const q = poly[(i + 1) % poly.length]
    const d = [q[0] - p[0], q[1] - p[1]]

    return [p[0], p[1], d[0], d[1], d[0] * d[0] + d[1] * d[1] || 1e-12]
  })
  const lo = [0, 1].map((k) => Math.min(...poly.map((p) => p[k])))
  const hi = [0, 1].map((k) => Math.max(...poly.map((p) => p[k])))

  return (x, y) => {
    if (x < lo[0] - 0.05 || x > hi[0] + 0.05 || y < lo[1] - 0.05 || y > hi[1] + 0.05) return -0.05
    let m = 1e9
    let inside = false

    for (const [a, b, u, v, l] of seg) {
      const t = Math.min(1, Math.max(0, ((x - a) * u + (y - b) * v) / l))
      const e = x - a - u * t
      const g = y - b - v * t

      m = Math.min(m, e * e + g * g)
      if (b > y !== b + v > y && x < (u * (y - b)) / v + a) inside = !inside
    }
    return (inside ? 1 : -1) * Math.sqrt(m)
  }
}

export const planLine = (f, x0, x1, inward) => {
  const N = 600
  const pts = []
  const len = [0]

  for (let i = 0; i <= N; i++) {
    const t = i / N
    const x = x0 + (x1 - x0) * (1 - (1 - t) ** 1.6)

    pts.push([f(x), x])
    if (i) len.push(len[i - 1] + Math.hypot(pts[i][0] - pts[i - 1][0], pts[i][1] - pts[i - 1][1]))
  }
  const L = len[N]
  const at = (l) => {
    let lo = 0
    let hi = N

    while (hi - lo > 1) {
      const m = (lo + hi) >> 1
      if (len[m] <= l) lo = m
      else hi = m
    }
    const t = (l - len[lo]) / (len[hi] - len[lo])
    const x = pts[lo][1] + (pts[hi][1] - pts[lo][1]) * t
    const e = 1e-4
    const d = (f(x + e) - f(x - e)) / (2 * e)
    const k = Math.hypot(1, d)

    return { p: [f(x), x], n: [inward / k, (-inward * d) / k] }
  }

  const near = (s, x) => {
    let b = 0
    let m = 1e9

    for (let i = 0; i <= N; i += 6) {
      const d = (pts[i][0] - s) ** 2 + (pts[i][1] - x) ** 2
      if (d < m) {
        m = d
        b = i
      }
    }
    let lo = len[Math.max(0, b - 6)]
    let hi = len[Math.min(N, b + 6)]

    for (let i = 0; i < 22; i++) {
      const a = lo + (hi - lo) / 3
      const c = hi - (hi - lo) / 3
      const q = (l) => {
        const w = at(l).p
        return (w[0] - s) ** 2 + (w[1] - x) ** 2
      }

      if (q(a) < q(c)) hi = c
      else lo = a
    }
    const l = (lo + hi) / 2
    const c = at(l)

    return { l, d: (s - c.p[0]) * c.n[0] + (x - c.p[1]) * c.n[1] }
  }
  return { L, at, near }
}

export const inset = (pts, d) => {
  const n = pts.length
  const area = pts.reduce((s, p, i) => s + p[0] * pts[(i + 1) % n][1] - pts[(i + 1) % n][0] * p[1], 0)
  const k = area > 0 ? 1 : -1

  return pts.map((p, i) => {
    const a = pts[(i + n - 1) % n]
    const b = pts[(i + 1) % n]
    const t = [b[0] - a[0], b[1] - a[1]]
    const l = Math.hypot(...t) || 1

    return [p[0] - ((k * t[1]) / l) * d, p[1] + ((k * t[0]) / l) * d]
  })
}
