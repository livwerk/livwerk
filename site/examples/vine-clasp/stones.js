import { clamp, cosd, sind } from "livwerk"
import { add, cross, grid, mix, range, spline, sub, unit } from "./geometry.js"
import { bead, ring, wire } from "./metalwork.js"

const frame = (n, turn) => {
  const y = unit(sub([0, 1, 0], n.map((v) => v * n[1]))), x = cross(y, n)
  return [add(x.map((v) => v * cosd(turn)), y, sind(turn)), add(y.map((v) => v * cosd(turn)), x, -sind(turn))]
}
const placer = (m, center, r, { up = [0, 0, 1], turn = 0, long = 1 }) => {
  const n = unit(up), [x, y] = frame(n, turn)
  const at = (out, a, high) => add(add(add(center, x, out * r * long * cosd(a)), y, out * r * sind(a)), n, high * r)
  return { at, put: (...where) => m.pos.push(at(...where)) - 1 }
}

export const brilliant = (m, center, r, o) => {
  const { put } = placer(m, center, r, o)
  const slope = (0.3205 - 0.025) / (1 - 0.57), eighth = cosd(22.5)
  const table = range(8, (i) => put(0.57, 45 * i, 0.3205))
  const star = range(8, (i) => put(0.8, 45 * i + 22.5, 0.3205 - slope * (0.8 * eighth - 0.57)))
  const lower = range(8, (i) => put(0.24, 45 * i + 22.5, -0.87 + 0.845 * 0.24 * eighth))
  const crown = range(16, (i) => put(1, 22.5 * i, 0.025))
  const girdle = range(16, (i) => put(1, 22.5 * i, -0.025))
  const tip = put(0, 0, -0.87), face = (...t) => m.tris.push(t)
  for (let i = 1; i < 7; i++) face(table[0], table[i], table[i + 1])
  for (let i = 0; i < 8; i++) {
    const next = (i + 1) % 8, prev = (i + 7) % 8, a = 2 * i, b = a + 1, c = (a + 2) % 16
    face(table[i], star[i], table[next])
    face(table[i], star[prev], crown[a])
    face(table[i], crown[a], star[i])
    face(star[i], crown[a], crown[b])
    face(star[i], crown[b], crown[c])
    face(tip, lower[i], girdle[a])
    face(tip, girdle[a], lower[prev])
    face(lower[i], girdle[b], girdle[a])
    face(lower[i], girdle[c], girdle[b])
  }
  for (let i = 0; i < 16; i++) {
    const j = (i + 1) % 16
    face(crown[i], girdle[i], girdle[j])
    face(crown[i], girdle[j], crown[j])
  }
}

export const melee = (m, center, r, o = {}) => {
  const { put } = placer(m, center, r, o)
  const table = range(8, (i) => put(0.57, 45 * i, 0.3)), rim = range(8, (i) => put(1, 45 * i, 0)), tip = put(0, 0, -0.86)
  for (let i = 1; i < 7; i++) m.tris.push([table[0], table[i], table[i + 1]])
  for (let i = 0; i < 8; i++) {
    const j = (i + 1) % 8
    m.tris.push([table[i], rim[i], rim[j]], [table[i], rim[j], table[j]], [tip, rim[j], rim[i]])
  }
}

export const setting = (m, center, r, { claws = 6, fine = 1, ...o }) => {
  const { at } = placer(m, center, r, o), [x, y] = frame([0, 0, 1], o.turn ?? 0)
  const hoop = (out, high, bar) => ring(m, add(center, [0, 0, high]), r * out, bar, { x, y, long: o.long, sides: 8, fine })
  hoop(1.03, -0.1, r * 0.055)
  hoop(0.8, -r * 0.42, r * 0.05)
  for (let i = 0; i < claws; i++) {
    const a = (360 * (i + 0.5)) / claws
    const line = [[0.62, -center[2] / r + 0.05], [0.92, -0.4], [1.1, -0.05 / r], [1.04, 0.16], [0.9, 0.235]]
    wire(m, spline(line.map(([out, high]) => at(out, a, high)), 6), (t) => r * (0.062 - 0.012 * t), { sides: 8, fine })
    bead(m, at(0.89, a, 0.235), r * 0.066, fine)
  }
}

export const dish = (m, center, r, o) => {
  const { at } = placer(m, center, r, o)
  const profile = [[0.01, -0.93], [0.3, -0.92], [0.6, -0.86], [0.8, -0.42], [0.84, -0.42], [0.64, -0.9], [0.3, -0.97], [0.01, -0.97]]
  grid(m, profile.map(([out, high]) => range(40, (i) => at(out, -9 * i, high))), { shut: true })
}

export const pave = (gold, gems, stops, size, { gap = 0.1, rails = false, fine = 1 } = {}) => {
  const far = [0]
  for (let i = 1; i < stops.length; i++) far.push(far[i - 1] + Math.hypot(...sub(stops[i].p, stops[i - 1].p)))
  const whole = far.at(-1)
  const spot = (s) => {
    let i = 1
    while (i < far.length - 1 && far[i] < s) i++
    const t = clamp((s - far[i - 1]) / (far[i] - far[i - 1] || 1), 0, 1)
    return { p: mix(stops[i - 1].p, stops[i].p, t), n: unit(mix(stops[i - 1].n, stops[i].n, t)) }
  }
  const frameAt = (s) => {
    const { p, n } = spot(s), way = unit(sub(spot(Math.min(whole, s + 0.05)).p, spot(Math.max(0, s - 0.05)).p))
    return { p, n, way, side: cross(n, way) }
  }
  for (let s = size(0) + gap; s < whole - size(1);) {
    const r = size(s / whole), { p, n, way, side } = frameAt(s), c = add(p, n, r * (rails ? 0.9 : 0.66))
    melee(gems, c, r * 0.97, { up: n, turn: 22.5 })
    if (fine > 1 && rails) for (const a of [1.02, -1.02]) for (const b of [0.72, -0.72]) {
      bead(gold, add(add(add(c, way, r * a), side, r * b), n, r * 0.06), r * 0.2, fine - 1)
    }
    if (!rails) ring(gold, add(p, n, r * 0.46), r * 1.1, r * 0.2, { x: way, y: side, count: 18, sides: 6, fine: Math.max(1, fine - 1) })
    if (fine > 1 && !rails) for (const a of [0.8, -0.8]) for (const b of [0.8, -0.8]) {
      bead(gold, add(add(add(p, way, r * a), side, r * b), n, r * 0.74), r * 0.19, fine - 1)
    }
    s += r * 2 + gap
  }
  if (rails) for (const e of [1, -1]) wire(gold, range(90, (i) => {
    const { p, n, side } = frameAt((whole * i) / 89), r = size(i / 89)
    return add(add(p, side, e * r * 1.16), n, r * 0.74)
  }), (t) => size(t) * 0.24, { sides: 8, fine })
}
