import { cyl, group } from 'livwerk'
import { pi, tau, seq, polar, blank, cast, skin, turn, band, rolled, stud, strip, offset, point } from './turning.js'

const FRONT = -9, REAR = -18
export const GREAT = { teeth: 38, module: 2, spokes: 6 }, MIDDLE = { teeth: 22, module: 2, spokes: 5 }
export const LEAVES = { teeth: 11, module: 1.55 }
export const THIRD = { teeth: 28, module: 1.55, spokes: 5 }, FOURTH = { teeth: 26, module: 1.55, spokes: 5 }, SECONDS = { teeth: 27, module: 1.55, spokes: 5 }

const radius = (o) => o.teeth * o.module / 2
const reach = (a, b) => radius(a) + radius(b)
const toward = (a, b) => Math.atan2(b[1] - a[1], b[0] - a[0])
const mesh = (a, b, way, angle) => way + pi + ((way - angle) * a.teeth + pi) / b.teeth
const mirror = ([x, y]) => [-x, y]
function between(a, near, b, far) {
  const [dx, dy] = [b[0] - a[0], b[1] - a[1]], d = Math.hypot(dx, dy)
  const along = (near ** 2 - far ** 2 + d ** 2) / (2 * d), out = Math.sqrt(near ** 2 - along ** 2)
  return [a[0] + (along * dx + out * dy) / d, a[1] + (along * dy - out * dx) / d]
}

function rim(m, { teeth, module }, angle, local, solid) {
  const pitch = teeth * module / 2, a = tau / teeth, h = module * 1.7
  const shape = [[-0.34, -1.12], [-0.21, 0.34], [-0.12, 0.92], [0.12, 0.92], [0.21, 0.34], [0.34, -1.12]]
  const layout = seq(teeth, i => shape.map(([t, r]) => [angle + (i+t)*a, pitch+r*module])).flat()
  const inside = solid ? 1.5 : pitch - module*2.9
  const edge = (inset, z, inner) => layout.map(([t, r]) => local(...polar((inner ? inside : r) + inset, t), z))
  skin(m, [edge(0, 0, true), edge(0, 0), edge(0, h-0.46), edge(-0.32, h), edge(0.3, h, true), edge(0, h-0.4, true)])
}

function wheel(p, name, o, [x, y], z, angle, mat, pinion) {
  const local = offset(x, y, z), m = blank(), r = radius(o), h = o.module * 1.7
  rim(m, o, angle, local)
  band(m, r-o.module*2.85, -0.15, o.module*0.8, h+0.55, o.teeth*2, local)
  const hub = r*0.24
  stud(m, x, y, z-0.35, hub, h+1, 32)
  const ribs = blank(), rivets = blank(), trim = blank(), ruby = blank()
  for (let i = 0;i < o.spokes;i++) {
    const a = angle + i*tau/o.spokes
    const at = (d, t=0) => polar(d, a+t, x, y)
    const end = r - o.module*2.7, k = r/10
    strip(m, at(hub*0.6), at(end), z, k*1.6, h, k*0.94)
    for (const s of [-1, 1]) strip(m, at(end*0.68), at(end, s*0.185), z+0.07, k*0.84, h*0.95, k*0.42)
    if (o.teeth>30) {
      strip(ribs, at(hub+1), at(end-1.6), z+h-0.15, 1.35, 0.55, 0.72)
      stud(rivets, ...at(r-o.module*1.91), z+h-0.15, 0.95, 0.7, 10)
    }
  }
  turn(trim, rolled(hub*0.76, z+h+0.76, 0.92, 6), 28, offset(x, y))
  stud(trim, x, y, z+h, hub*0.62, 1.85, 24)
  stud(ruby, x, y, z+h+1.7, hub*0.45, 0.81, 18, 1.15)
  const long = z + 34 + h + 1
  const arbor = cyl('arbor', { radius: hub*0.61/1000, height: long/1000, mat: p.reed, float: true, through: true }).lay('front').center(point([x, y, long/2 - 34]))
  const parts = [arbor, cast('wheel', m, mat, 32), cast('edging', trim, p.polish, 48), cast('jewel', ruby, p.ruby, 48)]
  if (ribs.pos.length) parts.push(cast('ribs', ribs, p.polish), cast('rivets', rivets, p.reed))
  if (pinion) {
    const leaves = blank()
    rim(leaves, LEAVES, pinion.angle, offset(x, y, pinion.z), true)
    parts.push(cast('leaves', leaves, p.reed, 32))
  }
  return group(name, parts, { spots: { axis: arbor.axis } }).hinge('axis')
}

export function movement(p, minute) {
  const at = { great: [0, -54], seconds: [0, 0] }
  at.middle = polar(reach(GREAT, MIDDLE), 0.25, ...at.great)
  at.third = polar(reach(LEAVES, THIRD), -2.29, ...at.middle)
  at.fourth = between(at.third, reach(THIRD, FOURTH), at.seconds, reach(FOURTH, SECONDS))
  const turned = { great: 0.11 - tau*minute/60 }
  const next = (from, a, to, b, angle) => mesh(a, b, toward(from, to), angle)
  turned.middle = next(at.great, GREAT, at.middle, MIDDLE, turned.great)
  turned.third = next(at.middle, LEAVES, at.third, THIRD, turned.middle)
  turned.fourth = next(at.third, THIRD, at.fourth, FOURTH, turned.third)
  turned.seconds = next(at.fourth, FOURTH, at.seconds, SECONDS, turned.fourth)
  const left = { winding: mirror(at.middle), ratchet: mirror(at.third), reverser: mirror(at.fourth) }
  turned.winding = next(at.great, GREAT, left.winding, MIDDLE, turned.great)
  turned.reverser = next(at.seconds, SECONDS, left.reverser, FOURTH, turned.seconds)
  turned.ratchet = next(left.reverser, FOURTH, left.ratchet, THIRD, turned.reverser)

  const coil = blank()
  skin(coil, seq(309, i => {
    const a = i*tau/44, r = 6 + 0.48*a
    return [[0, -21], [1, -21], [1, -18], [0, -18]].reverse().map(([d, z]) => [...polar(r+d, a, ...at.great), z])
  }), true, false)
  cast('Mainspring', coil, p.light)
  return {
    great: wheel(p, 'Great wheel', GREAT, at.great, FRONT, turned.great, p.brass),
    middle: wheel(p, 'Middle wheel', MIDDLE, at.middle, FRONT, turned.middle, p.polish, { angle: turned.middle, z: REAR }),
    third: wheel(p, 'Third wheel', THIRD, at.third, REAR, turned.third, p.copper),
    fourth: wheel(p, 'Fourth wheel', FOURTH, at.fourth, REAR, turned.fourth, p.brass),
    seconds: wheel(p, 'Seconds wheel', SECONDS, at.seconds, REAR, turned.seconds, p.polish),
    winding: wheel(p, 'Winding wheel', MIDDLE, left.winding, FRONT, turned.winding, p.polish),
    reverser: wheel(p, 'Reverser', FOURTH, left.reverser, REAR, turned.reverser, p.brass),
    ratchet: wheel(p, 'Ratchet', THIRD, left.ratchet, REAR, turned.ratchet, p.copper),
  }
}
