import { ball, draw, go, keys, limb, pose } from "livwerk"
import { Arm, Bird, Glass } from "../cast.js"
import { Drape, MORNING, PLACE, Props, Room, WET, Works } from "../set.js"
import { Gear } from "../cast.js"
import { run } from "../../astronomical-clock/packages/clockwork/run.js"

const stand = PLACE.show

export function Scene({ secs = 12, glass = true, drape = true, crate = true } = {}) {
  Room()
  Props({ box: crate })
  if (drape) Drape()
  const clock = Works({ complete: true })
  run(clock, { at: 0, secs, winding: 1.2, hours: 1 })
  return { clock, arm: Arm(), glass: glass && Glass({ at: PLACE.glass }) }
}
const swing = (arm, rows) => keys(arm.sweep, { spin: rows.map(([t, a]) => [t, -a]) }, { about: arm.hub, ease: "inout" })

export const proud = {
  name: "proud", secs: 2.5,
  play() {
    const { arm } = Scene(), bird = Bird({ at: stand, spin: 4 })
    swing(arm, [[0, -62], [0.55, -30], [1, -60], [1.55, -14], [2.05, -56], [2.6, 8]])
    bird.chirp(0.1, 2)
    pose(bird, { chest: { back: 12 }, head: { back: 10 } }, { at: 0, for: 0.25, hold: 0.5 })
    bird.flap(0.55, 2, 54)
    pose(bird, { chest: { front: 42 }, head: { front: 18 } }, { at: 1, for: 0.3, hold: 0.35 })
    bird.tilt({ at: 1.95, to: "left", hold: 0.6 })
    bird.blink({ at: 2.05 })
    return { look: [0.27, 0.13, 0.13], eye: [0.13, 0.19, 0.92], lens: 48, f: 5.6, to: { look: [0.285, 0.135, 0.13], eye: [0.16, 0.185, 0.84] }, sky: MORNING }
  },
}

const tip = (glass, t, far = 84) => keys(glass, { lean: [[t, { front: 0 }], [t + 0.16, { front: 20, right: 18 }], [t + 0.42, { front: 13, right: 12 }], [t + 0.72, { front: far * 0.72, right: far * 0.7 }]] }, { about: [PLACE.glass[0] - 0.018, PLACE.glass[1], PLACE.glass[2] + 0.018] })

export const clink = {
  name: "clink", secs: 1.2,
  play() {
    const { arm, glass } = Scene(), bird = Bird({ at: stand, spin: 20 })
    swing(arm, [[0, -40], [0.34, 12], [0.55, 14], [0.95, 5]])
    tip(glass, 0.3)
    bird.lookAt(glass, { at: 0.45, for: 0.14, most: 80 })
    return { look: [0.325, 0.175, 0.15], eye: [0.14, 0.13, 0.6], lens: 58, f: 5.6, sky: MORNING }
  },
}

const pour = (t) => Array.from({ length: 26 }, (_, i) => {
  const a = i * 2.399, r = 0.012 + 0.016 * ((i * 7) % 5) / 5, from = [0.262 + 1.4 * r * Math.cos(a), 0.185 + 0.02 * ((i * 3) % 4) / 4, 0.205 + 1.4 * r * Math.sin(a)]
  const drop = ball("drop", { radius: 0.006 + 0.008 * ((i * 11) % 7) / 7, mat: { color: "#9fd0e6", rough: 0.02, clear: 0.85, ior: 1.33 } }).center(from, { float: true, through: true }), late = 0.014 * i
  keys(drop, { hide: [[0, 1], [t + late - 0.001, 1], [t + late, 0]] }, { ease: "step" })
  go(drop, { at: t + late, fall: true, push: { left: 1.1 * Math.cos(a), front: 1.1 * Math.sin(a), up: 0.5 + 0.5 * ((i * 7) % 5) / 5 }, bounce: 0.2 })
  return drop
})

export const splash = {
  name: "splash", secs: 1,
  play() {
    const { glass } = Scene(), bird = Bird({ at: stand, spin: 24 })
    tip(glass, -0.55, 92)
    const tongue = limb("water tongue", { path: [[0.335, 0.215, 0.13], [0.3, 0.232, 0.165], [0.272, 0.205, 0.195], [0.256, 0.17, 0.212]], radius: [0.014, 0.019, 0.021, 0.026], mat: { color: "#9fd0e6", rough: 0.02, clear: 0.85, ior: 1.33 }, float: true, through: true })
    draw(tongue, { at: 0, for: 0.2, ease: "in" })
    keys(tongue, { hide: [[0, 0], [0.42, 0], [0.5, 1]] })
    pour(0.14)
    bird.lookAt([0.32, 0.26, 0.15], { at: 0, for: 0.05, hold: 0.2 })
    keys(bird, { stretch: [[0.18, 1], [0.27, 0.72], [0.5, 0.86], [0.8, 0.82]] })
    pose(bird, { wingL: { left: 75 }, wingR: { right: 75 } }, { at: 0.1, for: 0.08, hold: 0.2 })
    return { look: [0.265, 0.125, 0.2], eye: [0.1, 0.13, 0.72], lens: 54, shake: 1.5, sky: MORNING }
  },
}

export const soaked = {
  name: "soaked", secs: 2.3,
  play() {
    const { glass } = Scene(), bird = Bird({ at: stand, spin: 2, wet: 1 })
    tip(glass, -3, 92)
    WET(stand)
    keys(bird, { stretch: [[0, 0.86], [1.15, 0.84], [1.3, 1]] })
    pose(bird, { head: { front: 16 }, chest: { front: 8 } }, { at: 0, for: 0.05, hold: 1 })
    bird.blink({ at: 0.45 }).blink({ at: 0.85 })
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
