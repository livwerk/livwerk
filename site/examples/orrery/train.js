import { group, livwerk } from 'livwerk'
import { FOURTH, GREAT, LEAVES, MIDDLE, SECONDS, THIRD } from './gears.js'
import { seq } from './turning.js'

const HALF_DAY = 12 * 3600

export function train(bed, { great, middle, third, fourth, seconds, winding, reverser, ratchet }, { second, minute, hour }, speed) {
  for (const hand of [second, minute, hour]) hand.hinge('axis')

  const turns = new Map([[great, 1]])
  const drives = (from, to, ratio) => {
    from.drives(to, ratio)
    turns.set(to, turns.get(from) * ratio)
  }
  drives(great, middle, -GREAT.teeth / MIDDLE.teeth)
  drives(middle, third, -LEAVES.teeth / THIRD.teeth)
  drives(third, fourth, -THIRD.teeth / FOURTH.teeth)
  drives(fourth, seconds, -FOURTH.teeth / SECONDS.teeth)
  drives(seconds, second, 1)
  drives(second, minute, 1 / 60)
  drives(minute, hour, 1 / 12)

  drives(great, winding, -GREAT.teeth / MIDDLE.teeth)
  drives(seconds, reverser, -SECONDS.teeth / FOURTH.teeth)
  drives(reverser, ratchet, -FOURTH.teeth / THIRD.teeth)

  const loose = [
    [great, { front: 0.21, left: 0.06, down: 0.035, lean: { back: 10 } }],
    [middle, { front: 0.25, left: 0.05, down: 0.035, lean: { left: 14 } }],
    [winding, { front: 0.2, left: 0.13, down: 0.02, lean: { right: 14 } }],
  ]
  for (const [wheel, out] of loose) wheel.state('out', out).state('in', {}).onClick(() => wheel.toggle('out', 'in'))

  group('Movement', [bed, ...turns.keys()])
  const pace = 720 / turns.get(seconds), secs = HALF_DAY / speed
  const bones = [], keys = {}, crews = []
  for (const [arbor, ratio] of turns) {
    const name = arbor.name.replaceAll(' ', ''), full = ratio * pace, steps = Math.ceil(4 * Math.abs(full))
    bones.push({ name, head: arbor.kids[0].bounds().center })
    keys[name] = { rot: seq(steps + 1, i => [secs * i / steps, [0, 0, 360 * full * i / steps % 720]]) }
    crews.push([name, arbor])
  }
  livwerk.rig.make({ id: 'Clockwork', bones })
  for (const [bone, arbor] of crews) for (const id of [arbor.build()].flat()) livwerk.rig.attach({ rig: 'Clockwork', bone, id })
  livwerk.clip.make({ id: 'Time', rig: 'Clockwork', keys, ease: 'linear' })
}
