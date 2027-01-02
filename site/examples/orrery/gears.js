import { pi, tau, seq, polar, blank, skin, turn, band, rolled, stud, strip, offset } from './turning.js'

export const GREAT = { teeth: 38, module: 2, spokes: 6 }
export const MIDDLE = { teeth: 22, module: 2, spokes: 5 }
export const LEAVES = { teeth: 11, module: 1.55 }
export const THIRD = { teeth: 28, module: 1.55, spokes: 5 }
export const FOURTH = { teeth: 26, module: 1.55, spokes: 5 }
export const SECONDS = { teeth: 27, module: 1.55, spokes: 5 }

const radius = (o) => o.teeth * o.module / 2
const reach = (a, b) => radius(a) + radius(b)
const toward = (a, b) => Math.atan2(b[1] - a[1], b[0] - a[0])
const mirror = ([x, y]) => [-x, y]
function between(a, near, b, far) {
  const [dx, dy] = [b[0] - a[0], b[1] - a[1]], d = Math.hypot(dx, dy)
  const along = (near ** 2 - far ** 2 + d ** 2) / (2 * d), out = Math.sqrt(near ** 2 - along ** 2)
  return [a[0] + (along * dx + out * dy) / d, a[1] + (along * dy - out * dx) / d]
}
function mesh(from, a, to, b, angle) {
  const way = toward(from, to)
  return way + pi + ((way - angle) * a.teeth + pi) / b.teeth
}

export function layout(minute) {
  const at = { great: [0, -54], seconds: [0, 0] }, turned = { great: 0.11 - tau * minute / 60 }
  at.middle = polar(reach(GREAT, MIDDLE), 0.25, ...at.great)
  at.third = polar(reach(LEAVES, THIRD), -2.29, ...at.middle)
  at.fourth = between(at.third, reach(THIRD, FOURTH), at.seconds, reach(FOURTH, SECONDS))
  at.winding = mirror(at.middle)
  at.ratchet = mirror(at.third)
  at.reverser = mirror(at.fourth)
  turned.middle = mesh(at.great, GREAT, at.middle, MIDDLE, turned.great)
  turned.third = mesh(at.middle, LEAVES, at.third, THIRD, turned.middle)
  turned.fourth = mesh(at.third, THIRD, at.fourth, FOURTH, turned.third)
  turned.seconds = mesh(at.fourth, FOURTH, at.seconds, SECONDS, turned.fourth)
  turned.winding = mesh(at.great, GREAT, at.winding, MIDDLE, turned.great)
  turned.reverser = mesh(at.seconds, SECONDS, at.reverser, FOURTH, turned.seconds)
  turned.ratchet = mesh(at.reverser, FOURTH, at.ratchet, THIRD, turned.reverser)
  return { at, turned }
}

function rim(m, { teeth, module }, angle, local, solid) {
  const pitch = teeth * module / 2, a = tau / teeth, h = module * 1.7
  const shape = [[-0.34, -1.12], [-0.21, 0.34], [-0.12, 0.92], [0.12, 0.92], [0.21, 0.34], [0.34, -1.12]]
  const outline = seq(teeth, i => shape.map(([t, r]) => [angle + (i+t)*a, pitch+r*module])).flat()
  const inside = solid ? 1.5 : pitch - module*2.9
  const edge = (inset, z, inner) => outline.map(([t, r]) => local(...polar((inner ? inside : r) + inset, t), z))
  skin(m, [edge(0, 0, true), edge(0, 0), edge(0, h-0.46), edge(-0.32, h), edge(0.3, h, true), edge(0, h-0.4, true)])
}

export function leaves(angle, place) {
  const m = blank()
  rim(m, LEAVES, angle, place, true)
  return m
}

export function wheel(o, angle, [x, y], z) {
  const local = offset(x, y, z), body = blank(), r = radius(o), h = o.module * 1.7
  rim(body, o, angle, local)
  band(body, r-o.module*2.85, -0.15, o.module*0.8, h+0.55, o.teeth*2, local)
  const hub = r*0.24
  stud(body, x, y, z-0.35, hub, h+1, 32)
  const ribs = blank(), rivets = blank(), edging = blank(), jewel = blank()
  for (let i = 0;i < o.spokes;i++) {
    const a = angle + i*tau/o.spokes
    const at = (d, t=0) => polar(d, a+t, x, y)
    const end = r - o.module*2.7, k = r/10
    strip(body, at(hub*0.6), at(end), z, k*1.6, h, k*0.94)
    for (const s of [-1, 1]) strip(body, at(end*0.68), at(end, s*0.185), z+0.07, k*0.84, h*0.95, k*0.42)
    if (o.teeth>30) {
      strip(ribs, at(hub+1), at(end-1.6), z+h-0.15, 1.35, 0.55, 0.72)
      stud(rivets, ...at(r-o.module*1.91), z+h-0.15, 0.95, 0.7, 10)
    }
  }
  turn(edging, rolled(hub*0.76, z+h+0.76, 0.92, 6), 28, offset(x, y))
  stud(edging, x, y, z+h, hub*0.62, 1.85, 24)
  stud(jewel, x, y, z+h+1.7, hub*0.45, 0.81, 18, 1.15)
  return { body, ribs, rivets, edging, jewel, bore: hub*0.61, long: z + 35 + h }
}
