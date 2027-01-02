import { box, go, keys, lathe, pose, torus } from "livwerk"
import { Bird, Cord, Sheet, velvet } from "../cast.js"
import { MORNING, PLACE, WET } from "../set.js"
import { Scene } from "./water.js"

const [cx, cy, cz] = PLACE.cord, top = [cx, 1.05, cz - 0.05]

export const towel = {
  name: "towel", secs: 1.7,
  play() {
    Scene({ glass: false, crate: false })
    WET([cx - 0.09, 0, cz + 0.02])
    const bird = Bird({ at: [cx - 0.085, 0, cz + 0.005], spin: 74, wet: 1 }), cord = Cord({ from: top, to: PLACE.cord })
    keys(bird, { lean: Array.from({ length: 14 }, (_, i) => [i * 0.05, { left: i % 2 ? 1.6 : -1.6 }]) }, { ease: "linear" })
    bird.lookAt([cx, 0.5, cz - 0.05], { at: 0.25, for: 0.2, hold: 0.3 })
    bird.jump({ at: 0.72, height: 0.05, squash: 0.2 })
    pose(bird, { chest: { back: 26 } }, { at: 1.12, for: 0.12, hold: true })
    keys(cord, { to: [[0, { up: 0 }], [1.14, { up: 0 }], [1.3, { down: 0.035 }], [1.42, { down: 0.02 }], [1.62, { down: 0.075 }]] })
    return { look: [cx - 0.02, 0.13, cz], eye: [cx - 0.05, 0.16, cz + 0.68], lens: 48, to: { look: [cx, 0.16, cz], eye: [cx - 0.08, 0.14, cz + 0.66] }, sky: MORNING }
  },
}

export const reveal = {
  name: "reveal", secs: 2.1, lead: 1.3,
  play(t) {
    Scene({ glass: false, secs: 6, drape: false, crate: false })
    const bird = Bird({ at: [cx - 0.085, 0, cz + 0.005], spin: 74, wet: 1 }), cord = Cord({ from: top, to: PLACE.cord })
    lathe("slip", { profile: [[0, 0.668], [0.05, 0.655], [0.105, 0.6], [0.11, 0.48], [0.07, 0.47], [0, 0.47]], curve: true, mat: { color: "#ffffff", rough: 0, clear: 1, ior: 1 } }).at([0, 0.47, -0.02], { float: true, through: true })
    const sheet = Sheet([0, 0.7, -0.02], 0.5), hand = box("runner", { size: 0.004, mat: velvet }).center([-0.2, 0.7, 0.18], { float: true, through: true })
    go(sheet, { cloth: true, pin: { spot: [-0.2, 0.7, 0.18], by: hand, from: t + 0.3, until: t + 1.2 } })
    keys(hand, { to: [[0, { up: 0 }], [t, { down: 0.16, left: 0.03, back: 0.03 }], [t + 0.3, { down: 0.16, left: 0.03, back: 0.03 }], [t + 0.55, { up: 0.1, right: 0.04, front: 0.04 }], [t + 0.9, { up: 0.1, right: 0.26, front: 0.06 }], [t + 1.18, { down: 0.3, right: 0.36, front: 0.1 }]] })
    keys(cord, { to: [[t, { down: 0.02 }], [t + 0.25, { down: 0.01 }], [t + 0.45, { down: 0.1 }], [t + 0.8, { down: 0.09 }]] })
    pose(bird, { chest: { back: 30 } }, { at: t + 0.2, for: 0.2, hold: 0.3 })
    bird.lookAt([-0.25, 0.7, 0.2], { at: t + 0.6, for: 0.15 })
    return { look: [-0.16, 0.38, 0], eye: [-0.5, 0.2, 0.98], lens: 34, to: { look: [-0.24, 0.32, 0.05], eye: [-0.5, 0.2, 0.9] }, sky: MORNING }
  },
}

export const cocoon = {
  name: "cocoon", secs: 1.9,
  play() {
    Scene({ glass: false, drape: false, crate: false })
    const at = [cx - 0.06, 0, cz + 0.02], bird = Bird({ at, spin: 6 })
    const heap = lathe("heap", { profile: [[0, 0.15], [0.03, 0.146], [0.062, 0.118], [0.078, 0.07], [0.11, 0.024], [0.17, 0.003], [0, 0]], curve: true, mat: velvet }).at(at, { through: true })
    const hood = torus("hood", { radius: 0.05, tube: 0.022, mat: velvet }).center([at[0], 0.088, at[2]], { float: true, through: true })
    keys(heap, { grow: [[0, [1, 1.1, 1]], [0.15, [1.12, 1, 1]], [0.3, [0.95, 1.14, 1]], [0.48, [1.1, 1.02, 1]], [0.66, [0.98, 1.18, 1]], [0.78, [1.1, 0.56, 1.1]], [1.9, [1.1, 0.54, 1.1]]], spin: [[0, 0], [0.2, 16], [0.4, -14], [0.62, 10]] })
    keys(hood, { hide: [[0, 1], [0.74, 1], [0.78, 0]] })
    keys(bird, { hide: [[0, 1], [0.68, 1], [0.7, 0]], stretch: [[0.7, 0.7], [0.84, 1.14], [1, 1]] })
    bird.shake({ at: 0.86, for: 0.4, deg: 18 })
    bird.blink({ at: 1.3 })
    bird.lookAt([0, 0.62, 0], { at: 1.4, for: 0.22, most: 80 })
    return { look: [at[0], 0.1, at[2]], eye: [at[0] + 0.06, 0.12, at[2] + 0.56], lens: 56, to: { look: [at[0], 0.115, at[2]], eye: [at[0] + 0.05, 0.1, at[2] + 0.5] }, sky: MORNING }
  },
}

export const idea = {
  name: "idea", secs: 1.2,
  play() {
    Scene({ glass: false, drape: false })
    return { look: [0, 0.42, 0], eye: [-0.2, 0.2, 0.66], lens: 46, to: { look: [0, 0.57, 0], eye: [-0.2, 0.3, 0.6] }, ease: "inout", sky: MORNING }
  },
}
