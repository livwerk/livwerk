import { acosd, cosd, mod, sind, tand } from "livwerk"

const inv = (a) => tand(a) - (a * Math.PI) / 180

export const pitch = (teeth, module) => (teeth * module) / 2

export function outline({ teeth, module, pressure = 28, play = 0.08, tip = 0.94, root = 1.25, steps = 6 }) {
  const r = pitch(teeth, module), base = r * cosd(pressure), high = r + tip * module, low = r - root * module
  const half = (at) => {
    const a = at > base ? acosd(base / at) : 0
    return ((90 * (1 - play)) / teeth) + ((inv(pressure) - inv(a)) * 180) / Math.PI
  }
  const from = Math.max(base, low), flank = Array.from({ length: steps + 1 }, (_, i) => from + (high - from) * (i / steps))
  const side = [...(low < from ? [[low, half(from)]] : []), ...flank.map((at) => [at, Math.max(half(at), 0.4 / teeth)])]
  const points = []
  for (let i = 0; i < teeth; i++) {
    const mid = (360 * i) / teeth, put = (at, turn) => points.push([-at * sind(mid + turn), at * cosd(mid + turn)])
    for (const [at, turn] of side) put(at, -turn)
    for (const [at, turn] of [...side].reverse()) put(at, turn)
  }
  return points
}

export function escape({ teeth, radius, depth, lean = 10, width = 0.5 }) {
  const points = [], step = 360 / teeth
  for (let i = 0; i < teeth; i++) {
    const put = (at, turn) => points.push([-at * sind(i * step + turn), at * cosd(i * step + turn)])
    put(radius - depth, -lean)
    put(radius, -width)
    put(radius, 0)
    put(radius - depth, -lean * 0.4)
  }
  return points
}

export const distance = (a, b) => pitch(a.teeth + b.teeth, a.module)

export function mesh(a, b, toward, turned = 0) {
  return mod(toward + 180 + ((toward - turned) * a.teeth - 180) / b.teeth, 360 / b.teeth)
}

export const place = ([x, y], far, toward) => [x - far * sind(toward), y + far * cosd(toward)]

export const clockwise = ([x, y], [u, v]) => (Math.atan2(-(u - x), v - y) * 180) / Math.PI
