import { ball, go, keys, pose, pour, splash as burst, wet } from "livwerk"
import { Arm, Bird, Glass } from "../cast.js"
import { Drape, MORNING, PLACE, Props, Room, WET, Works } from "../set.js"
import { run } from "../../astronomical-clock/packages/clockwork/run.js"

const stand = PLACE.show

export function Scene({ secs = 12, glass = true, full = true, drape = true, crate = true } = {}) {
  const { table } = Room()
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

const tip = (glass, t, far = 84) => keys(glass, { lean: [[t, { front: 0 }], [t + 0.16, { front: 20, right: 18 }], [t + 0.44, { front: 3, right: 2 }], [t + 0.62, { front: 4, right: 4 }], [t + 0.98, { front: far * 0.72, right: far * 0.7 }]] }, { about: [PLACE.glass[0] - 0.018, PLACE.glass[1], PLACE.glass[2] + 0.018] })

export const clink = {
  name: "clink", secs: 1.4, lead: 1.5, shutter: 0.25,
  play(t) {
    const { arm, glass } = Scene({ full: false }), bird = Bird({ at: stand, spin: 20 }), [x, y, z] = PLACE.glass
    pour([x, y + 0.13, z], { at: 0, for: 0.9, rate: 0.215, radius: 0.012, liquid: "water", fine: 0.8 })
    swing(arm, [[0, -40], [t, -40], [t + 0.34, 7], [t + 0.55, 9], [t + 0.95, 0]])
    tip(glass, t + 0.3)
    bird.lookAt(glass, { at: t + 0.45, for: 0.14, most: 80 })
    return { look: [0.3, 0.165, 0.14], eye: [0.22, 0.17, 0.72], lens: 56, f: 5.6, sky: MORNING }
  },
}

export const splash = {
  name: "splash", secs: 1, shutter: 0.2,
  play() {
    const { glass, table } = Scene({ full: false }), bird = Bird({ at: stand, spin: 24, wet: { at: 0.2, soak: 0.2 } })
    tip(glass, -0.55, 92)
    wet(table, { dry: 20 })
    burst([0.34, 0.235, 0.095], { at: 0.02, volume: 0.17, speed: 1.75, spread: 0.1, fine: 0.7, dir: { right: 0.72, front: 0.62, up: 0.5 } })
    bird.lookAt([0.32, 0.26, 0.15], { at: 0, for: 0.05, hold: 0.2 })
    keys(bird, { stretch: [[0.2, 1], [0.3, 0.62], [0.55, 0.84], [0.85, 0.8]] })
    pose(bird, { wingL: { left: 75 }, wingR: { right: 75 } }, { at: 0.1, for: 0.08, hold: 0.2 })
    return { look: [0.255, 0.14, 0.18], eye: [0.17, 0.17, 0.9], lens: 54, shake: 1.5, sky: MORNING }
  },
}

export const soaked = {
  name: "soaked", secs: 2.3,
  play() {
    const { glass } = Scene(), bird = Bird({ at: stand, spin: 2, wet: { until: 1.3, dry: 3 } })
    tip(glass, -3, 92)
    WET(stand)
    keys(bird, { stretch: [[0, 0.86], [1.15, 0.84], [1.3, 1]] })
    pose(bird, { head: { front: 16 }, chest: { front: 8 } }, { at: 0, for: 0.05, hold: 1 })
    bird.droop(0, 0.42, 1.14)
    bird.droop(0.52, 0.5, 0.06)
    const bead = ball("drip", { radius: 0.0035, mat: { color: "#b4dcec", rough: 0.02, clear: 0.85, ior: 1.33 } }).center([stand[0] + 0.004, 0.12, stand[2] + 0.052], { float: true, through: true })
    keys(bead, { to: [[0.2, { up: 0 }], [0.7, { down: 0.008, front: 0.004 }], [0.95, { down: 0.01, front: 0.014 }], [1.12, { down: 0.11, front: 0.02 }]], hide: [[0, 0], [1.1, 0], [1.13, 1]] }, { ease: "in" })
    bird.shake({ at: 1.2, for: 0.95, deg: 34, beat: 0.13 })
    bird.flap(1.25, 5, 50)
    for (let i = 0; i < 30; i++) {
      const a = i * 2.399, t = 1.28 + (i % 15) * 0.045, drop = ball("bead", { radius: 0.0022 + 0.0014 * (i % 3), mat: { color: "#b4dcec", rough: 0.02, clear: 0.85, ior: 1.33 } }).center([stand[0] + 0.045 * Math.sin(a), 0.07 + 0.06 * ((i * 5) % 7) / 7, stand[2] + 0.045 * Math.cos(a)], { float: true, through: true })
      keys(drop, { hide: [[0, 1], [t - 0.001, 1], [t, 0]] }, { ease: "step" })
      go(drop, { at: t, fall: true, push: { left: 0.9 * Math.sin(a), front: 0.9 * Math.cos(a), up: 0.5 } })
    }
    return { look: [stand[0], 0.1, stand[2]], eye: [stand[0] + 0.02, 0.115, stand[2] + 0.5], lens: 66, f: 4, to: { eye: [stand[0] + 0.02, 0.112, stand[2] + 0.43] }, sky: MORNING }
  },
}
