import { spline, smooth, mix } from "./math.js"
import { body, crestPlan, tailPlan, cabin } from "./profile.js"
import { planLine } from "./outline.js"

const solver = (v) => {
  const n = v.length
  const h = v.slice(1).map((x, i) => x - v[i])
  const M = []

  for (let c = 0; c < n; c++) {
    const u = Array(n).fill(0)
    const z = Array(n).fill(0)
    const m = Array(n).fill(0)

    for (let i = 1; i < n - 1; i++) {
      const l = 2 * (v[i + 1] - v[i - 1]) - h[i - 1] * u[i - 1]
      u[i] = h[i] / l
      z[i] = ((i === c ? 3 : 0) - h[i - 1] * z[i - 1]) / l
    }
    for (let i = n - 2; i >= 0; i--) m[i] = z[i] - u[i] * m[i + 1]
    M.push(m)
  }
  return M
}
const cube = (k, q) => k[0] + q * (k[1] + q * (k[2] + q * k[3]))
const rate = (k, q) => k[1] + q * (2 * k[2] + 3 * q * k[3])

class Section {
  constructor(lines, mirror, folds = []) {
    this.lines = lines
    this.mirror = mirror
    this.v = [
      ...lines
        .slice(1, mirror + 1)
        .map((l) => -l.v)
        .reverse(),
      ...lines.map((l) => l.v),
    ]
    this.h = this.v.slice(1).map((x, i) => x - this.v[i])
    this.M = solver(this.v)
    this.memo = new Map()
    this.folds = folds
      .flatMap((f) =>
        f.i <= mirror
          ? [{ ...f, at: mirror + f.i }, { ...f, at: mirror - f.i }]
          : [{ ...f, at: mirror + f.i }],
      )
      .filter((f) => f.at > 0)
    const cut = new Map(this.folds.map((f) => [f.at, f.d]))
    this.segs = []
    for (let i = 0; i + 1 < this.v.length; i++) {
      this.segs.push({ i, base: this.v[i], lo: this.v[i] + (cut.get(i) ?? 0), hi: this.v[i + 1] - (cut.get(i + 1) ?? 0) })
      if (cut.has(i + 1))
        this.segs.push({ fold: i + 1, base: this.v[i + 1] - cut.get(i + 1), lo: this.v[i + 1] - cut.get(i + 1), hi: this.v[i + 1] + cut.get(i + 1) })
    }
    this.zero = this.segs.findIndex((g) => g.hi > 1e-9)
  }
  at(s) {
    let r = this.memo.get(s)
    if (r) return r
    const k = this.mirror
    const one = (raw, sign) => {
      const Y = [...raw .slice(1, k + 1) .map((q) => q * sign) .reverse(), ...raw]
      const n = Y.length
      const m = Array(n).fill(0)
      const w = Array(n).fill(1)

      for (const f of this.folds) w[f.at] = 1 - f.c(s)
      for (let c = 1; c < n - 1; c++) {
        const d = w[c] * ((Y[c + 1] - Y[c]) / this.h[c] - (Y[c] - Y[c - 1]) / this.h[c - 1])
        for (let i = 0; i < n; i++) m[i] += this.M[c][i] * d
      }
      const out = this.segs.map((g) =>
        g.fold
          ? null
          : (() => {
              const i = g.i
              const h = this.h[i]

              return [Y[i], (Y[i + 1] - Y[i]) / h - (h * (2 * m[i] + m[i + 1])) / 3, m[i], (m[i + 1] - m[i]) / (3 * h)]
            })(),
      )
      this.segs.forEach((g, j) => {
        if (!g.fold) return
        const a = out[j - 1]
        const b = out[j + 1]
        const qa = g.lo - this.segs[j - 1].base
        const qb = g.hi - this.segs[j + 1].base
        const H = g.hi - g.lo

        const p0 = cube(a, qa)
        const p1 = cube(b, qb)
        const t0 = rate(a, qa) * H
        const t1 = rate(b, qb) * H

        out[j] = [p0, t0 / H, (3 * (p1 - p0) - 2 * t0 - t1) / (H * H), (2 * (p0 - p1) + t0 + t1) / (H * H * H)]
      })
      return out
    }

    r = {
      X: one(
        this.lines.map((l) => l.x(s)),
        -1,
      ),
      Y: one(
        this.lines.map((l) => l.y(s)),
        1,
      ),
    }
    if (this.memo.size > 6000) this.memo.clear()
    this.memo.set(s, r)
    return r
  }
  find(v) {
    const g = this.segs
    let i = 0
    while (i < g.length - 1 && v > g[i].hi) i++
    return i
  }
  point(s, v) {
    const r = this.at(s)
    const i = this.find(v)
    const q = v - this.segs[i].base

    return [cube(r.X[i], q), cube(r.Y[i], q)]
  }
  seek(s, x, lo, hi, k = 0, sign = 1) {
    const r = this.at(s)
    const G = this.segs
    const K = k ? r.Y : r.X

    let i = Math.max(this.zero, this.find(lo + 1e-9))
    while (i < G.length - 1 && G[i].hi < hi && cube(K[i], G[i].hi - G[i].base) * sign < x * sign) i++
    const f = K[i]
    const b = G[i].base

    let p = Math.max(lo, G[i].lo) - b
    let q = Math.min(hi, G[i].hi) - b
    let z = (p + q) / 2

    for (let j = 0; j < 16; j++) {
      const e = cube(f, z) - x
      if (Math.abs(e) < 1e-10) break
      if (e * sign < 0) p = z
      else q = z
      const w = z - e / (rate(f, z) || 1e-9)
      z = w > p && w < q ? w : (p + q) / 2
    }
    return b + z
  }
  height(s, x) {
    const v = this.seek(s, Math.abs(x), 0, this.v.at(-1))
    return this.point(s, v)[1]
  }
}

const hump = (a, b, c, d) => (s) => smooth(a, b, s) * (1 - smooth(c, d, s))
const crown = hump(-0.56, -0.28, 0.2, 0.56)
const folds = [
  { i: 2, d: 0.0019, c: (s) => 0.95 * hump(-1.0, -0.8, 0.05, 0.4)(s) },
  { i: 4, d: 0.0023, c: (s) => 0.95 * crown(s) },
  { i: 6, d: 0.004, c: (s) => 0.95 * hump(0.22, 0.55, 2.35, 3.0)(s) },
  { i: 9, d: 0.0035, c: (s) => 0.92 * hump(0.34, 0.65, 1.7, 2.25)(s) },
]

export const B = new Section(body, 3, folds)
export const C = new Section(cabin, 2)

const wide = (s) => (s < -0.2 ? 1.05 : s > 2.9 ? 0.96 : 0.92)

export const blend = (s) => {
  const t = Math.min(1, Math.max(0, (s - 1.94) / 0.5))
  return 0.0001 + 0.08 * t * t * (3 - 2 * t)
}

const smax = (a, b, k) => {
  const h = Math.max(k - Math.abs(a - b), 0) / k
  return Math.max(a, b) + (h * h * h * k) / 6
}
const rawY = (s, x) => {
  const v = B.seek(s, Math.abs(x), 0, wide(s))
  return B.point(s, v)[1]
}
export const front = planLine(crestPlan, 0, 0.995, 1)
const goal = spline([
  [-0.45, 0.465], [-0.3, 0.452], [0, 0.447], [0.3, 0.452], [0.45, 0.464], [0.6, 0.48], [0.74, 0.5], [0.82, 0.526], [0.88, 0.555], [0.94, 0.585],
  [1, 0.612],
])
const goalR = spline([[-0.3, 0.805], [0, 0.806], [0.3, 0.805], [0.55, 0.8], [0.72, 0.793], [0.82, 0.783], [0.9, 0.767], [0.97, 0.742], [1.0, 0.73]])

const fixes = (plan, want, top, n = 12) =>
  spline(
    Array.from({ length: n + 1 }, (_, i) => {
      const x = -0.1 + ((top + 0.1) * i) / n
      return [x, want(Math.abs(x)) - rawY(plan(Math.abs(x)), x)]
    }),
  )
const fall = (t) => {
  const q = Math.min(1, Math.max(0, t))
  return 1 - q * q * q * (q * (6 * q - 15) + 10)
}
let noseFix = null
let tailFix = null

const corr = (s, x) => {
  const a = Math.min(0.985, Math.abs(x))
  if (s < 0) {
    noseFix ??= fixes(crestPlan, goal, 0.9)
    return noseFix(Math.min(a, 0.9)) * fall((s - crestPlan(a)) / 0.5)
  }
  if (s > 2.6) {
    tailFix ??= fixes(tailPlan, goalR, 0.93, 16)
    return tailFix(Math.min(a, 0.93)) * fall((tailPlan(a) - s) / 0.6)
  }
  return 0
}
export const corr0 = (s, x) => corr(s, x)
export const beltX = (s) => {
  let lo = cabin[3].x(s)
  let hi = cabin[5].x(s) - 0.03

  for (let i = 0; i < 40; i++) {
    const m = (lo + hi) / 2
    if (bodyY(s, m) < cabinY(s, m)) lo = m
    else hi = m
  }
  return lo
}
export const rootS = (x) => {
  let a = -0.12
  let b = 0.75

  for (let i = 0; i < 40; i++) {
    const m = (a + b) / 2
    if (bodyY(m, x) > cabinY(m, x)) a = m
    else b = m
  }
  return (a + b) / 2
}

export const bodyY = (s, x) => rawY(s, x) + corr(s, x)
const along = [0.205 / 0.409, 0.354 / 0.409]
const intakeAt = (s, y) => ({ u: -(s - 1.8) * along[1] + (y - 0.358) * along[0], t: ((s - 1.8) * along[0] + (y - 0.358) * along[1]) / 0.409 })
const scoopOut = (s, y) => {
  if (s < 1.35 || s > 2.05 || y < 0.24 || y > 0.76) return 0
  const { u } = intakeAt(s, y)
  if (u <= 0) return 0
  const lid = smooth(0, 0.02, body[6].y(s) - 0.005 - y)
  const foot = smooth(0.27, 0.4, y)
  const wall = u < 0.0865 ? mix(0, 0.062, u / 0.0865) : 0.062 * (1 - smooth(0.0865, 0.31, u))

  return -wall * lid * foot
}

export const cabinY = (s, x) => C.height(s, x)
export const topY = (s, x) => (s < -0.1 || s > 2.95 ? bodyY(s, x) : smax(bodyY(s, x), cabinY(s, x), blend(s)))

export const sideX = (s, y) => {
  if (s >= 0 && s <= 2.6) return B.point(s, B.seek(s, y, body[4].v, body[11].v, 1, -1))[0] + scoopOut(s, y)
  let a = body[3].v
  let b = body[11].v

  for (let i = 0; i < 34; i++) {
    const m = (a + b) / 2
    const [x, h] = B.point(s, m)

    if (h + corr(s, x) > y) a = m
    else b = m
  }
  return B.point(s, (a + b) / 2)[0]
}
