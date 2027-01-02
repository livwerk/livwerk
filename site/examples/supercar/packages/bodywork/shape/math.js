export const mix = (a, b, t) => a + (b - a) * t
export const ease = (a, b, x) => {
  const t = Math.min(1, Math.max(0, (x - a) / (b - a)))
  return t * t * (3 - 2 * t)
}
export const smooth = (a, b, x) => {
  const t = Math.min(1, Math.max(0, (x - a) / (b - a)))
  return t * t * t * (t * (6 * t - 15) + 10)
}

export const spline = (knots) => {
  const t = knots.map((k) => k[0])
  const y = knots.map((k) => [].concat(k[1]))
  const n = t.length
  const d = y[0].length

  const one = (c) => {
    const v = y.map((p) => p[c])
    const h = t.slice(1).map((x, i) => x - t[i])
    const m = Array(n).fill(0)
    const u = Array(n).fill(0)
    const z = Array(n).fill(0)

    for (let i = 1; i < n - 1; i++) {
      const l = 2 * (t[i + 1] - t[i - 1]) - h[i - 1] * u[i - 1]
      u[i] = h[i] / l
      z[i] = (3 * ((v[i + 1] - v[i]) / h[i] - (v[i] - v[i - 1]) / h[i - 1]) - h[i - 1] * z[i - 1]) / l
    }
    for (let i = n - 2; i >= 0; i--) m[i] = z[i] - u[i] * m[i + 1]
    return (x) => {
      if (x <= t[0]) return v[0] + (x - t[0]) * ((v[1] - v[0]) / h[0] - (h[0] * (2 * m[0] + m[1])) / 3)
      const i = x >= t[n - 1] ? n - 2 : Math.max(0, t.findIndex((q) => q > x) - 1)
      const q = x >= t[n - 1] ? h[i] : x - t[i]

      const b = (v[i + 1] - v[i]) / h[i] - (h[i] * (2 * m[i] + m[i + 1])) / 3
      const e = v[i] + q * (b + q * (m[i] + (q * (m[i + 1] - m[i])) / (3 * h[i])))
      return x > t[n - 1] ? e + (x - t[n - 1]) * (b + h[i] * (2 * m[i] + (m[i + 1] - m[i]))) : e
    }
  }
  const f = Array.from({ length: d }, (_, c) => one(c))
  return d === 1 ? f[0] : (x) => f.map((g) => g(x))
}

export const fair = (knots, lam) => {
  const n = knots.length
  const t = knots.map((k) => k[0])
  const y = knots.map((k) => k[1])
  const h = t.slice(1).map((x, i) => x - t[i])
  const m = n - 2

  if (m < 1 || !lam) return knots
  const Q = Array.from({ length: n }, () => Array(m).fill(0))
  const R = Array.from({ length: m }, () => Array(m).fill(0))

  for (let j = 0; j < m; j++) {
    Q[j][j] = 1 / h[j]
    Q[j + 1][j] = -1 / h[j] - 1 / h[j + 1]
    Q[j + 2][j] = 1 / h[j + 1]
    R[j][j] = (h[j] + h[j + 1]) / 3
    if (j + 1 < m) R[j][j + 1] = R[j + 1][j] = h[j + 1] / 6
  }
  const A = R.map((r, i) => r.map((v, j) => v + lam * Q.reduce((s, q) => s + q[i] * q[j], 0)))
  const b = Array.from({ length: m }, (_, j) => Q.reduce((s, q, i) => s + q[j] * y[i], 0))

  for (let i = 0; i < m; i++)
    for (let k = i + 1; k < m; k++) {
      const f = A[k][i] / A[i][i]
      for (let j = i; j < m; j++) A[k][j] -= f * A[i][j]
      b[k] -= f * b[i]
    }
  const g = Array(m).fill(0)
  for (let i = m - 1; i >= 0; i--) g[i] = (b[i] - A[i].reduce((s, v, j) => (j > i ? s + v * g[j] : s), 0)) / A[i][i]
  return knots.map(([x, v], i) => [x, v - lam * g.reduce((s, q, j) => s + Q[i][j] * q, 0)])
}

export const arcCurve = (pts) => {
  const chord = [0]
  for (let i = 1; i < pts.length; i++) chord.push(chord[i - 1] + Math.hypot(...pts[i].map((v, k) => v - pts[i - 1][k])))
  const f = spline(pts.map((p, i) => [chord[i], p]))
  const N = 1200
  const T = chord.at(-1)
  const len = [0]

  let last = f(0)
  for (let i = 1; i <= N; i++) {
    const p = f((T * i) / N)
    len.push(len[i - 1] + Math.hypot(...p.map((v, k) => v - last[k])))
    last = p
  }
  const at = (s) => {
    const q = Math.min(len[N], Math.max(0, s))
    let lo = 0
    let hi = N

    while (hi - lo > 1) {
      const m = (lo + hi) >> 1
      if (len[m] <= q) lo = m
      else hi = m
    }
    return f((T * (lo + (q - len[lo]) / (len[hi] - len[lo] || 1))) / N)
  }
  return { length: len[N], at }
}
