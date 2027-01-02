import { sheet } from "livwerk"
import { body, crestPlan, tailPlan } from "../shape/profile.js"
import { corr0, C, cabinY, beltX, bodyY, topY, rootS } from "../shape/section.js"
import { spline } from "../shape/math.js"

export const Z = (s) => 1.35 - s
export const steps = (a, b, n) => Array.from({ length: n + 1 }, (_, i) => a + ((b - a) * i) / n)
const root = (f, lo, hi) => {
  for (let i = 0; i < 40; i++) {
    const m = (lo + hi) / 2
    if (f(m) > 0) lo = m
    else hi = m
  }
  return (lo + hi) / 2
}
const noseAt = (l) => root((s) => crestPlan(Math.min(0.99, l.x(s))) - s, -1.1, -0.2)
const tailAt = (x) => root((s) => tailPlan(Math.min(1, x(s))) - s, 2.8, 3.55)

const fold = (a, b, from, to, round) => ({ from: Math.max(0, (from - a) / (b - a)), to: Math.min(1, (to - a) / (b - a)), round })
const pts = (n, a, b, f) =>
  steps(a, b, n).map((s) => {
    const [x, y] = f(s)
    return [x, y, Z(s)]
  })
const ease = (a, b, x) => {
  const t = Math.min(1, Math.max(0, (x - a) / (b - a)))
  return t * t * t * (t * (6 * t - 15) + 10)
}
export const onto = (skin, list, weight) => {
  const w = list.map(weight)
  const at = list.map((_, i) => i).filter((i) => w[i] > 0)
  const got = at.length ? skin.closestPoint(at.map((i) => list[i])) : []
  const out = list.slice()

  at.forEach((i, k) => {
    out[i] = list[i].map((v, q) => v + (got[k].point[q] - v) * w[i])
  })
  return out
}

const BEND = { 0.47: [-1, 0.42, 0.008], 0.75: [-0.56, 0.56, 0.009], 0.945: [0.22, 3, 0.011], 1.285: [0.34, 2.25, 0.01] }
export const makeBody = (fit = 0.004) =>
  sheet("body skin", {
    lines: body.map((l) => {
      const a = noseAt(l) - 0.035
      const b = l.v < 0.9 ? tailAt(l.x) + 0.03 : 3.375
      const k = BEND[l.v]

      return { path: pts(36, a, b, (s) => [l.x(s), l.y(s) + corr0(s, l.x(s))]), fold: k && fold(a, b, ...k) }
    }),
    fit,
    both: true,
  })

export const makeCabin = (fit = 0.002) =>
  sheet("cabin skin", {
    lines: [0, 0.14, 0.28, 0.42, 0.53, 0.605, 0.69, 0.79, 0.9, 1.03].map((v) => pts(26, -0.04, 2.0, (s) => C.point(s, v))),
    fit,
    both: true,
  })

const START = 1.66
export const crease = spline([...steps(1.6, 2.06, 6).map((s) => [s, beltX(s)]), [2.3, 0.7], [2.7, 0.71], [3.1, 0.7], [3.5, 0.68]])
const rail = (s) => Math.min(C.lines[3].x(s), 0.59 + 0.04 * Math.min(1, (s - 1.6) / 0.6))
export const makeDeck = (car, cabin, fit = 0.003) => {
  const ridge = spline([
    [1.6, cabinY(1.6, 0)], [1.72, cabinY(1.72, 0)], [1.84, cabinY(1.84, 0)], [2.0, 1.086], [2.2, 1.04], [2.4, 0.991], [2.6, 0.947], [2.8, 0.911],
    [3.0, 0.879], [3.165, 0.8515], [3.3, 0.829], [3.43, 0.807], [3.5, 0.795],
  ])
  const back = (s, x) => {
    const w = ease(1.84, 2.95, s)
    const a = cabinY(Math.min(1.84, s), x) - cabinY(Math.min(1.84, s), 0)
    const b = bodyY(Math.max(2.95, s), x) - bodyY(Math.max(2.95, s), 0)

    return ridge(s) + a + (b - a) * w
  }
  const flat = [0, 0.075, 0.15, 0.225, 0.3, 0.36, 0.41, 0.45, 0.52]
  const upper = [...flat.map((x) => () => x), rail, (s) => (rail(s) + crease(s)) / 2, crease]
  const end = upper.length - 1
  const mid = (s, x) => topY(s, x) + (back(s, 0.45) - topY(s, 0.45)) * Math.min(1, Math.max(0, (rail(s) - x) / (rail(s) - 0.45)))

  const top = upper.map((x, i) => {
    const b = tailAt(x) + 0.075
    const l = pts(30, START, b, (s) => [x(s), i < 8 ? back(s, x(s)) : i === 8 ? mid(s, x(s)) : topY(s, x(s))])

    return {
      fit: i < end ? 0.0012 : fit,
      path: onto(cabin, l, (p) => (i < end ? 1 - ease(1.84, 1.98, 1.35 - p[2]) : 0)),
      fold: i === end ? fold(START, b, START, 2.32, [0.003, 0.005, 0.02]) : undefined,
    }
  })
  const [p75, p86, p94] = [0.75, 0.86, 0.945].map((v) => body.find((l) => l.v === v))
  const hold = (f, to) => (s) => {
    const t = ease(2.6, 3.06, s)
    return f(Math.min(3.06, s)) * (1 - t) + to * t
  }

  const down = (x, s) => {
    const h = car.raycast({ origin: [x, 3, Z(s)], direction: [0, -1, 0] })
    if (!h) throw new Error("deck missed at x=" + x + " s=" + s)
    return h.point[1]
  }
  const low = [
    hold(p75.x, 0.79),
    hold((s) => (p75.x(s) + p86.x(s)) / 2, 0.845),
    hold(p86.x, 0.9),
    hold((s) => p86.x(s) * 0.25 + p94.x(s) * 0.75, 0.945),
  ].map((x) => {
    const end = tailAt(x) + 0.07
    return {
      fit: 0.0012,
      path: steps(START, end, 30).map((s) => {
        const q = x(s)
        const lim = tailPlan(q) - 0.035

        if (s <= lim) return [q, down(q, s), Z(s)]
        const y = down(q, lim)
        const g = Math.min(0, Math.max(-0.3, (y - down(q, lim - 0.03)) / 0.03))

        return [q, y + g * (s - lim), Z(s)]
      }),
    }
  })
  return sheet("deck skin", { lines: [...top, ...low], fit, both: true })
}
export const foot = [...steps(0, 0.62, 10).map((x) => [x, rootS(x)])]
export const waist = steps(0.62, 1.98, 24)
  .map((s) => [beltX(s), s])
  .filter(([x]) => x > 0)

export const beltY = (s) => bodyY(s, beltX(s))

const foldLow = body.find((l) => l.v === 1.285)
const foldTop = body.find((l) => l.v === 0.945)

export const lowY = (s) => foldLow.y(s)
export const highY = (s) => foldTop.y(s)

export const doorBack = [[1.38, 0.283], [1.52, 0.372], [1.645, 0.52], [1.73, 0.7], [1.775, 0.83]]
const doorS = spline(doorBack.map(([s, y]) => [y, s]))
export const intakeS = (y) => 1.662 + (y - 0.355) * (0.168 / 0.357)

export const makeBay = (car, fit = 0.0012) => {
  const ray = (s, y) => car.raycast({ origin: [2, y, Z(s)], direction: [-1, 0, 0] })?.point[0] ?? 0.9
  return sheet("intake skin", {
    lines: steps(0, 1, 9).map((h) =>
      steps(0, 1, 16).map((q) => {
        const at = (s) => lowY(s) - 0.012 + (highY(s) + 0.008 - lowY(s)) * h
        const s0 = doorS(at(1.65)) - 0.02
        const s1 = intakeS(at(1.8)) + 0.035
        const s = s0 + (s1 - s0) * q
        const y = at(s)
        const t = Math.max(0, (s - doorS(y)) / (intakeS(y) - doorS(y)))

        return [ray(s, y) - ((0.058 * (1 - Math.cos(Math.min(1.35, t) * 1.45))) / (1 - Math.cos(1.45))) * ease(0, 0.3, h), y, Z(s)]
      }),
    ),
    fit,
    face: "left",
    float: true,
  })
}
