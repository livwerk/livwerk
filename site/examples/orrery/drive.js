import { livwerk } from 'livwerk'
import { point, seq } from './turning.js'

export function drive(speed) {
  const rig = 'Clockwork', duration = 12 * 3600 / speed
  const bones = [], shafts = [], keys = {}
  function shaft(name, x, y, turns, ...parts) {
    bones.push({ name, head: point([x, y, 0]) })
    shafts.push({ name, parts })
    const steps = 4 * Math.abs(turns)
    keys[name] = { rot: seq(steps + 1, i => [
      duration * i / steps, [0, 0, (i % 8) * 90 * Math.sign(turns)],
    ]) }
  }
  function run() {
    livwerk.rig.make({ id: rig, bones })
    for (const { name, parts } of shafts) {
      for (const part of parts) livwerk.rig.attach({ rig, bone: name, id: part.build() })
    }
    livwerk.clip.make({ id: 'Time', rig, keys, ease: 'linear' })
  }
  return { shaft, run }
}
