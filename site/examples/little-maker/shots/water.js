import { fluid, go, keys, pose, wet } from "livwerk"
import { Arm, Bird, Glass } from "../cast.js"
import { Drape, MORNING, PLACE, Props, Room, WET, Works } from "../set.js"
import { run } from "../../astronomical-clock/packages/clockwork/run.js"

const stand = PLACE.show

export function Scene({ secs = 12, glass = true, full = true, drape = true, crate = true, lamps = true } = {}) {
  const { table, lights } = Room()
  if (!lamps) keys(lights, { hide: [[0, 1]] })
  Props({ box: crate })
  if (drape) Drape()
  const clock = Works({ complete: true })
  run(clock, { at: 0, secs, winding: 1.2, hours: 1 })
  return { clock, table, arm: Arm(), glass: glass && Glass({ at: PLACE.glass, full }) }
}
const swing = (arm, rows) => keys(arm.sweep, { spin: rows.map(([t, a]) => [t, -a]) }, { about: arm.hub, ease: "inout" })

export const proud = {
  name: "proud", secs: 2.5,
  play() {
    const { arm } = Scene(), bird = Bird({ at: stand, spin: 4 })
    swing(arm, [[0, -112], [0.55, -52], [1, -108], [1.55, -24], [2.05, -98], [2.6, 4]])
    bird.chirp(0.1, 2)
    pose(bird, { chest: { back: 12 }, head: { back: 10 } }, { at: 0, for: 0.25, hold: 0.5 })
    bird.flap(0.55, 2, 54)
    pose(bird, { chest: { front: 42 }, head: { front: 18 } }, { at: 1, for: 0.3, hold: 0.35 })
    bird.tilt({ at: 1.95, to: "left", hold: 0.6 })
    bird.blink({ at: 2.05 })
    return { look: [0.27, 0.13, 0.13], eye: [0.2, 0.19, 0.98], lens: 48, f: 5.6, to: { look: [0.28, 0.135, 0.13], eye: [0.22, 0.185, 0.88] }, sky: MORNING }
  },
}

// Shots 7, 8 and 9 are one run of the same five seconds, seen by three cameras
const T = 0.4, LONG = 5.1
function Spill() {
  const { arm, glass, table } = Scene({ full: false }), [x, y, z] = PLACE.glass, t = (s) => T + s
  swing(arm, [[0, -40], [T, -40], [t(0.34), 7], [t(0.55), 9], [t(1.3), -6], [t(1.9), 2]])
  fluid(glass, { fill: 0.82, liquid: "water", fine: 0.8 })
  keys(glass, { lean: [[t(0.3), { front: 0 }], [t(0.46), { front: 18, right: 17 }], [t(0.74), { front: 2, right: 2 }], [t(0.9), { front: 4, right: 4 }], [t(1.16), { front: 52, right: 50 }]] }, { about: [x - 0.02, y, z + 0.022] })
  go(glass, { at: t(1.16), fall: true, push: { front: 0.3, left: 0.25 }, turn: { front: 200, right: 190 }, bounce: 0.35, grip: 0.5 })
  wet(table, { dry: 30 })
  const bird = Bird({ at: stand, spin: 20, wet: { at: t(1.34), soak: 0.18, until: t(3.62), dry: 1.6 } })
  bird.lookAt(glass, { at: t(0.45), for: 0.14, hold: 0.85, most: 80 })
  keys(bird, { stretch: [[t(1.3), 1], [t(1.42), 0.66], [t(1.75), 0.86], [t(2.1), 0.82], [t(3.55), 0.86], [t(3.72), 1]] })
  pose(bird, { wingL: { left: 70 }, wingR: { right: 70 } }, { at: t(1.28), for: 0.08, hold: 0.22 })
  bird.droop(t(2.55), 1.05)
  bird.shakeOff(t(3.62), 0.9)
  return MORNING
}
const view = (name, from, secs, shutter, look) => ({ name, secs, shutter, lead: T + from, tail: LONG - T - from - secs, play: () => ({ ...look, sky: Spill() }) })

export const clink = view("clink", 0, 1.4, 0.25, { look: [0.3, 0.165, 0.14], eye: [0.22, 0.17, 0.72], lens: 56, f: 5.6 })
export const splash = view("splash", 1.4, 1, 0.2, { look: [0.265, 0.12, 0.17], eye: [0.15, 0.17, 0.95], lens: 50, shake: 1.5 })
export const soaked = view("soaked", 2.4, 2.3, 0.3, { look: [stand[0], 0.1, stand[2]], eye: [stand[0] + 0.02, 0.1, stand[2] + 0.5], lens: 62, f: 4, to: { eye: [stand[0] + 0.02, 0.095, stand[2] + 0.43] } })
