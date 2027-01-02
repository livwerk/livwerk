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
    swing(arm, [[0, -62], [0.55, -30], [1, -60], [1.55, -20], [2.05, -56], [2.6, 4]])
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
  name: "clink", secs: 1.4,
  play() {
    const { arm, glass } = Scene(), bird = Bird({ at: stand, spin: 20 })
    swing(arm, [[0, -40], [0.34, 7], [0.55, 9], [0.95, 0]])
    tip(glass, 0.3)
    bird.lookAt(glass, { at: 0.45, for: 0.14, most: 80 })
    return { look: [0.3, 0.165, 0.14], eye: [0.22, 0.17, 0.72], lens: 56, f: 5.6, sky: MORNING }
  },
}

const pour = (t) => Array.from({ length: 26 }, (_, i) => {
  const a = i * 2.399, r = 0.012 + 0.016 * ((i * 7) % 5) / 5, from = [stand[0] + 2.4 * r * Math.cos(a), 0.16 + 0.02 * ((i * 3) % 4) / 4, stand[2] + 2.4 * r * Math.sin(a)]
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
    const tongue = limb("water tongue", { path: [[0.342, 0.205, 0.09], [0.3, 0.255, 0.14], [0.245, 0.24, 0.2], [0.2, 0.165, 0.245]], radius: [0.016, 0.026, 0.036, 0.05], mat: { color: "#9fd0e6", rough: 0.02, clear: 0.85, ior: 1.33 }, float: true, through: true })
    draw(tongue, { at: 0, for: 0.24, ease: "in" })
    keys(tongue, { hide: [[0, 0], [0.4, 0], [0.52, 1]] })
    const dome = ball("water dome", { radius: [0.075, 0.07, 0.075], mat: { color: "#9fd0e6", rough: 0.02, clear: 0.85, ior: 1.33 } }).center([stand[0], 0.09, stand[2]], { float: true, through: true })
    keys(dome, { grow: [[0, 0.01], [0.2, 0.01], [0.3, [1, 1.1, 1]], [0.46, [1.5, 0.62, 1.5]], [0.62, [2.1, 0.12, 2.1]], [0.7, 0.01]] })
    pour(0.24)
    bird.lookAt([0.32, 0.26, 0.15], { at: 0, for: 0.05, hold: 0.2 })
    keys(bird, { stretch: [[0.2, 1], [0.3, 0.62], [0.55, 0.84], [0.85, 0.8]] })
    pose(bird, { wingL: { left: 75 }, wingR: { right: 75 } }, { at: 0.1, for: 0.08, hold: 0.2 })
    return { look: [0.255, 0.14, 0.18], eye: [0.17, 0.17, 0.9], lens: 54, shake: 1.5, sky: MORNING }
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
    bird.lids([[0, 0.5], [0.5, 0.48], [0.58, 0.1], [0.68, 0.46], [1.12, 0.46], [1.25, 1]])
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
