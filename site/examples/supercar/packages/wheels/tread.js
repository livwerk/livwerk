import { rand } from "livwerk"
import { arcCurve, ease, mix } from "@livwerk/bodywork/shape/math"

const steps = (a, b, n) => Array.from({ length: n + 1 }, (_, i) => a + ((b - a) * i) / n)
const PATTERNS = [
  { half: 114.3, ribs: [
    { span: [-999, -50], cuts: [{ at: 0, lean: 0.35, bow: -5, wide: 4.6, thin: 1, from: 0.75, to: 0.1 }, { at: 0.52, lean: 0.35, bow: -5, wide: 2.2, thin: 0.7, from: 0.5, to: 0 }] },
    { span: [-40, 12], cuts: [{ at: 0.2, lean: 0.75, bow: 4, wide: 5, thin: 0.8, from: 0.55, to: 0 }] },
    { span: [22, 999], cuts: [{ at: 0.45, lean: 0.55, bow: 9, wide: 5.6, thin: 0.9, from: 0.45, to: 0.05 }] },
  ] },
  { half: 152.4, ribs: [
    { span: [-999, -86], cuts: [{ at: 0, lean: 0.35, bow: -5, wide: 4.8, thin: 1, from: 0.75, to: 0.1 }, { at: 0.52, lean: 0.35, bow: -5, wide: 2.2, thin: 0.7, from: 0.5, to: 0 }] },
    { span: [-75, -21], cuts: [{ at: 0.2, lean: 0.7, bow: 4, wide: 5.2, thin: 0.8, from: 0.55, to: 0 }] },
    { span: [-10, 44], cuts: [{ at: 0.7, lean: 0.7, bow: 4, wide: 5.2, thin: 0.8, from: 0.5, to: 0 }] },
    { span: [55, 999], cuts: [{ at: 0.45, lean: 0.5, bow: 10, wide: 6, thin: 0.9, from: 0.42, to: 0.05 }] },
  ] },
]
export const specOf = ({ width, aspect, rim, rimWidth }) => {
  const half = rimWidth * 12.7, seat = rim * 12.7, { half: drawn, ribs } = PATTERNS[+(half > 130)], k = half / drawn
  return {
    size: width + "/" + aspect + " ZR" + rim, R: Math.floor((seat + (width * aspect) / 100) * 10 + 1e-6) / 10, seat, flange: seat + 17.5, half, deep: 5.6, pitches: 44,
    ribs: ribs.map(({ span, cuts }) => ({ span: span.map((s) => s * k), cuts })),
  }
}
export const sizes = {
  width: { value: 255, min: 165, max: 355, step: 5, note: "Tire width in mm, the first number on a sidewall" },
  rim: { value: 20, min: 15, max: 23, step: 1, note: "Rim diameter in inches" },
  rimWidth: { value: 9, min: 6, max: 13, step: 0.5, note: "Rim width in inches" },
}

export const sidewall = ({ R, flange, half }) => {
  const k = (t) => flange + (R - flange) * t
  const w = half + 4
  const crown = (y) => R - (y * y) / 2600

  return arcCurve([
    [crown(0), 0], [crown(w * 0.3), w * 0.3], [crown(w * 0.6), w * 0.6], [crown(w * 0.86), w * 0.86], [crown(w) - 1.6, w + 0.5],
    [k(0.845), half + 13.2], [k(0.7), half + 17], [k(0.52), half + 17.9], [k(0.36), half + 17.2], [k(0.24), half + 16.6],
  ])
}

export const surfaceOf = ({ half, deep }, curve) => {
  const edge = half + 31
  const run = half + 8

  const fade = (s) => {
    const a = Math.abs(s)
    return a < run ? deep : a < edge ? mix(deep, 1.1, ease(run, edge, a)) : mix(1.1, 0, ease(edge, edge + 2.5, a))
  }
  const memo = new Map()
  const frame = (a) => {
    const key = Math.round(a * 100)
    if (!memo.has(key)) {
      const [r, y] = curve.at(a)
      const [r1, y1] = curve.at(a + 0.05)
      const [r0, y0] = curve.at(Math.max(0, a - 0.05))
      const l = Math.hypot(r1 - r0, y1 - y0)

      memo.set(key, [r, y, ...(a < 0.06 ? [1, 0] : [(y1 - y0) / l, -(r1 - r0) / l])])
    }
    return memo.get(key)
  }

  const at = (u, s, h) => {
    const [r, y, nr, ny] = frame(Math.abs(s))
    const q = r + nr * h

    return [q * Math.cos(u), (y + ny * h) * (s < 0 ? -1 : 1), -q * Math.sin(u)]
  }
  return { edge, fade, at }
}

export const treadBlocks = ({ R, ribs, pitches }, surface) => {
  const pos = []
  const tris = []
  const round = Math.PI * 2 * R
  const bevel = 0.7

  const add = (u, s, h) => pos.push(surface.at(u / R, s, h).map((v) => v / 1000)) - 1
  const quad = (a, b, c, d) => tris.push([a, b, c], [a, c, d])
  const strip = (a, b) => a.forEach((_, i) => quad(a[i], a[(i + 1) % a.length], b[(i + 1) % b.length], b[i]))
  const block = (lo, hi, s0, s1) => {
    const ns = Math.max(3, Math.round((s1 - s0) / 16))
    const nu = 2
    const rows = steps(s0, s1, ns)

    const ring = [
      ...steps(0, nu, nu)
        .slice(0, -1)
        .map((i) => [i, 0]),
      ...rows.slice(0, -1).map((_, j) => [nu, j]),
      ...steps(nu, 0, nu)
        .slice(0, -1)
        .map((i) => [i, ns]),
      ...rows.slice(1).map((_, j) => [0, ns - j]),
    ]
    const spot = (i, j, inset, h) => {
      const s = j === 0 ? s0 + inset : j === ns ? s1 - inset : rows[j]
      return add(mix(lo(s) + inset, hi(s) - inset, i / nu), s, h ?? -surface.fade(s) - 0.7)
    }
    const loop = (inset, h) => ring.map(([i, j]) => spot(i, j, inset, h))
    const top = steps(0, nu, nu).map((i) => rows.map((_, j) => spot(i, j, bevel, 0)))
    for (let i = 0; i < nu; i++) for (let j = 0; j < ns; j++) quad(top[i][j], top[i + 1][j], top[i + 1][j + 1], top[i][j + 1])
    strip(loop(-0.35), loop(0, -bevel))
    strip(
      loop(0, -bevel),
      ring.map(([i, j]) => top[i][j]),
    )
  }
  const kind = Array.from({ length: pitches }, (_, i) => [0.89, 1, 1.12][Math.floor(rand((i % (pitches / 4)) * 7 + 3) * 3)])
  const size = kind.map((k) => (k / kind.reduce((a, b) => a + b)) * round)
  const start = size.reduce((l, x) => [...l, l.at(-1) + x], [0])

  for (const rib of ribs) {
    const [a, b] = rib.span.map((s) => Math.max(-surface.edge, Math.min(surface.edge, s)))
    const mid = (a + b) / 2
    const h = (b - a) / 2

    const lines = start.slice(0, -1).flatMap((u, i) => rib.cuts.map((q) => ({ q, u: u + q.at * size[i] })))
    const mean = (q, s) => q.lean * (s - mid) + q.bow * (1 - ((s - mid) / h) ** 2)
    const gap = (q, s) => mix(q.thin, q.wide, 1 - ease(q.to, q.from, (s - a) / (b - a)))
    lines.forEach((p, i) => {
      const n = lines[(i + 1) % lines.length]
      const far = i + 1 < lines.length ? 0 : round

      block(
        (s) => p.u + mean(p.q, s) + gap(p.q, s) / 2,
        (s) => n.u + far + mean(n.q, s) - gap(n.q, s) / 2,
        a,
        b,
      )
    })
  }
  return { pos, tris }
}
