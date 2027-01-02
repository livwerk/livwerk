import { cyl, group } from 'livwerk'
import { cast } from './cast.js'
import { FOURTH, GREAT, MIDDLE, SECONDS, THIRD, layout, leaves, wheel } from './gears.js'
import { tau, seq, polar, blank, skin, offset, point } from './turning.js'

const FRONT = -9, REAR = -18

export function movement(p, minute) {
  const { at, turned } = layout(minute)
  const mount = (id, name, o, z, mat, pinion) => {
    const [x, y] = at[id], { body, ribs, rivets, edging, jewel, bore, long } = wheel(o, turned[id], at[id], z)
    const arbor = cyl('arbor', { radius: bore/1000, height: long/1000, mat: p.reed, float: true, through: true }).lay('front').center(point([x, y, long/2 - 34]))
    const parts = [arbor, cast('wheel', body, mat, 32), cast('edging', edging, p.polish, 48), cast('jewel', jewel, p.ruby, 48)]
    if (ribs.pos.length) parts.push(cast('ribs', ribs, p.polish), cast('rivets', rivets, p.reed))
    if (pinion) parts.push(cast('leaves', leaves(turned[id], offset(x, y, REAR)), p.reed, 32))
    return group(name, parts, { spots: { axis: arbor.axis } }).hinge('axis')
  }

  const coil = blank()
  skin(coil, seq(309, i => {
    const a = i*tau/44, r = 6 + 0.48*a
    return [[0, -21], [1, -21], [1, -18], [0, -18]].reverse().map(([d, z]) => [...polar(r+d, a, ...at.great), z])
  }), true, false)
  cast('Mainspring', coil, p.light)
  return {
    great: mount('great', 'Great wheel', GREAT, FRONT, p.brass),
    middle: mount('middle', 'Middle wheel', MIDDLE, FRONT, p.polish, true),
    third: mount('third', 'Third wheel', THIRD, REAR, p.copper),
    fourth: mount('fourth', 'Fourth wheel', FOURTH, REAR, p.brass),
    seconds: mount('seconds', 'Seconds wheel', SECONDS, REAR, p.polish),
    winding: mount('winding', 'Winding wheel', MIDDLE, FRONT, p.polish),
    reverser: mount('reverser', 'Reverser', FOURTH, REAR, p.brass),
    ratchet: mount('ratchet', 'Ratchet', THIRD, REAR, p.copper),
  }
}
