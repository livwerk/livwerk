import { go, keys, livwerk, pose } from "livwerk"
import { run, unfold } from "../../astronomical-clock/packages/clockwork/run.js"
import { Bird, Pad, Ring } from "../cast.js"
import { DUSK, Flag, MORNING, PLACE, Props, Room, Works } from "../set.js"

const [px, , pz] = PLACE.pad, sun = [0, PLACE.sun, -0.016]

function Top({ lamps = 0, secs = 8, open = 0, hour = 7, minute = 52 } = {}) {
  const { lights } = Room({ lamps })
  Props()
  const clock = Works({ complete: true, unfolded: open, hour, minute })
  return { clock, lights, start: (o) => run(clock, { at: 0, secs, ...o }) }
}

export const launch = {
  name: "launch", secs: 1.3,
  play() {
    Top().start()
    const pad = Pad({ at: PLACE.pad }), bird = Bird({ at: [px - 0.18, 0, pz + 0.03], spin: 90 })
    go(bird, { at: 0.06, for: 0.54, hop: 0.13, to: { left: 0.18, up: 0.062, back: 0.03 }, ease: "linear" })
    go(pad, { jelly: true, stiff: 0.16, pin: "bottom" })
    go(bird, { at: 0.6, for: 0.16, to: { down: 0.034 }, ease: "out" })
    go(bird, { at: 0.76, for: 0.5, to: { up: 0.85, left: 0.1 }, ease: "out" })
    keys(bird, { stretch: [[0, 0.8], [0.1, 1.16], [0.3, 1], [0.58, 1.08], [0.74, 0.74], [0.84, 1.35], [1.3, 1.2]] })
    bird.flap(0.8, 3, 70)
    return { look: [px - 0.03, 0.12, pz], eye: [px + 0.1, 0.1, pz + 0.72], lens: 42, to: [{ look: [px, 0.125, pz] }, { look: [px + 0.03, 0.25, pz], eye: [px + 0.1, 0.07, pz + 0.74] }], sky: MORNING }
  },
}

export const flight = {
  name: "flight", secs: 1.9,
  play() {
    Top().start()
    const bird = Bird({ at: [-0.17, 0.2, 0.17], spin: 30 })
    go(bird, { at: 0, for: 1.3, to: { left: 0.17, up: sun[1] - 0.2, back: 0.17 - sun[2] }, hop: 0.16, ease: "linear" })
    bird.flap(0.05, 7, 78)
    keys(bird, { lean: [[0, { left: -12 }], [0.5, { left: 14 }], [0.95, { left: -10 }], [1.3, { left: 0 }], [1.45, { left: 12 }], [1.62, { left: -8 }], [1.8, { left: 2 }]], stretch: [[1.27, 1.1], [1.37, 0.78], [1.52, 1.05], [1.65, 1]], spin: [[0, 0], [1.3, -30]] })
    bird.flap(1.35, 3, 66)
    return { look: [-0.12, 0.34, 0.1], eye: [-0.16, 0.34, 0.95], lens: 48, to: [{ look: [-0.06, 0.6, 0.05], eye: [-0.12, 0.52, 0.88] }, { look: [0, 0.655, 0], eye: [-0.08, 0.66, 0.72] }, { look: [0, 0.65, 0], eye: [-0.06, 0.68, 0.64] }], sky: MORNING }
  },
}

export const bloom = {
  name: "bloom", secs: 2.5,
  play() {
    const { clock, start } = Top()
    start()
    Flag()
    unfold(clock, { at: 0.3, secs: 1.2, stagger: 0.16, ease: "back" })
    const bird = Bird({ at: sun, spin: 0 })
    keys(bird, { stretch: [[0, 1], [0.12, 0.84], [0.3, 1.06], [0.45, 1]] })
    bird.lookAt([0.16, 0.6, 0.1], { at: 0.45, for: 0.2, hold: 0.45 })
    bird.lookAt([-0.16, 0.62, 0.12], { at: 1.25, for: 0.25, hold: 0.5 })
    bird.blink({ at: 1.2 })
    bird.chirp(1.95, 2)
    return { look: [0, 0.64, -0.01], eye: [0.16, 0.7, 0.5], lens: 44, f: 2, to: { look: [0, 0.63, -0.01], eye: [-0.12, 0.72, 0.52] }, ease: "linear", sky: MORNING }
  },
}

function lamp(lights, at, gap) {
  lights.forEach((one, i) => {
    const name = "lamp" + (i + 1), t = at + i * gap
    livwerk.light.set({ name, position: one.spot, radius: 0.03, range: 4, color: [1, 0.66, 0.36], intensity: 0.75 })
    keys(name, { power: [[t - 0.02, 0], [t + 0.05, 1.3], [t + 0.14, 0.5], [t + 0.28, 1]] })
    keys(one.inner("bulb"), { glow: [[t - 0.02, 0], [t + 0.05, { color: "#ffb765", power: 11 }], [t + 0.28, { color: "#ffb765", power: 8 }]] })
  })
}

// One afternoon in six seconds: the hands race, the sun slides down the wall, the lamps come on
export const dusk = {
  name: "dusk", secs: 6,
  play() {
    const { lights, start } = Top({ lamps: 8, open: 1, hour: 1, minute: 9 })
    start({ winding: 3.4, hours: 9, sky: 150, secs: 8 })
    lamp(lights, 3.1, 0.5)
    livwerk.light.set({ name: "front", position: [0.3, 1.1, 1.1], radius: 0.15, range: 4, color: [1, 0.74, 0.48], intensity: 0.55 })
    keys("front", { power: [[3.5, 0], [3.9, 0.7], [4.5, 1]] })
    keys("sun", { yaw: [[0, 46], [3.1, 16]], pitch: [[0, 34], [1.6, 17], [3.1, 2]], color: [[0, "#ffe9c8"], [1.3, "#ffbe74"], [2.3, "#ff7430"], [3, "#d8381e"]], power: [[0, 1], [1.8, 1.15], [2.6, 0.8], [3.15, 0]] })
    keys("sky", { power: [[0, 1], [1.8, 0.8], [2.8, 0.2], [3.6, 0.11]], color: [[0, "#ffffff"], [1.8, "#ffe2c4"], [2.6, "#d9a3b4"], [3.4, "#6f8fd8"]] })
    const bird = Bird({ at: sun, spin: 0 })
    bird.lookAt([0.9, 0.75, 0.3], { at: 1.2, for: 0.4, hold: 1.3 })
    bird.lookAt([0.62, 1, 0.1], { at: 3.16, for: 0.2, hold: 0.25 })
    bird.lookAt([-0.58, 1, 0.1], { at: 4.15, for: 0.25, hold: 0.4 })
    bird.flap(4.9, 3, 66)
    return { look: [0, 0.3, 0], eye: [0.1, 0.32, 0.5], lens: 42, to: [{ look: [0, 0.5, 0], eye: [0.04, 0.5, 0.66] }, { look: [0, 0.6, 0], eye: [0, 0.64, 0.95] }, { look: [0, 0.56, -0.06], eye: [0.05, 0.7, 1.7] }, { look: [0, 0.52, -0.1], eye: [0.12, 0.74, 2.55] }], ease: "inout", sky: MORNING }
  },
}

export const title = {
  name: "title", secs: 4.2, lead: 0.5,
  play(t) {
    const { lights, start } = Top({ lamps: 8, open: 1, hour: 10, minute: 9 })
    start({ winding: 0.1, hours: 0, secs: 9 })
    lamp(lights, 0, 0)
    const face = -84, bird = Bird({ at: sun, spin: face }), ring = Ring([sun[0], sun[1] + 0.158, sun[2]])
    livwerk.light.set({ name: "face", position: [-0.9, 1, 0.55], radius: 0.12, range: 3, color: [1, 0.78, 0.55], intensity: 0.42 })
    pose(bird, { chest: { back: 8 }, head: { back: 6 } }, { at: t - 0.3, for: 0.3, hold: 2.2 })
    bird.lookAt([-0.9, 0.74, 0.5], { at: t + 0.3, for: 0.3, hold: 1.1 })
    keys(ring, { to: [[0, { up: 0.5 }], [t + 2.35, { up: 0.5 }], [t + 2.62, { up: 0 }], [t + 2.7, { up: 0.014 }], [t + 2.78, { up: 0 }]] }, { ease: "in" })
    keys(bird, { stretch: [[t + 2.6, 1], [t + 2.7, 0.84], [t + 2.9, 1.04], [t + 3.05, 1]] })
    bird.tilt({ at: t + 3, to: "left", hold: 1.5 })
    bird.blink({ at: t + 3.45 })
    return { look: [0, 0.61, 0.19], eye: [-0.95, 0.68, 0.28], lens: 44, f: 2.8, to: { eye: [-0.9, 0.67, 0.27] }, ease: "out", sky: DUSK }
  },
}
