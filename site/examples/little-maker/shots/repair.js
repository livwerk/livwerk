import { attach, keys, livwerk, pose, release } from "livwerk"
import { fit as push, run } from "../../astronomical-clock/packages/clockwork/run.js"
import { Bird, brass, Gear, GearBox, Ring } from "../cast.js"
import { Drape, MORNING, PLACE, Props, Room, Works } from "../set.js"

const [bx, , bz] = PLACE.box

export function carry(bird, { at, spin }, make, bone = "beak") {
  const piece = make((x, y, z) => [x + at[0], y + at[1], z + at[2]])
  keys(piece, { spin: [[0, spin]] }, { about: at })
  attach(piece, bird.bone(bone), { at: 0 })
  return piece
}
const held = (P) => Gear().center(P(0, 0.071, 0.093), { spin: 90, float: true, through: true })

export const peek = {
  name: "peek", secs: 2.9,
  play() {
    Room()
    Props()
    Works()
    Drape()
    const place = { at: [bx, -0.13, bz], spin: 20 }, bird = Bird(place)
    const ring = carry(bird, place, (P) => Ring(P(0.008, 0.158, 0.006)), "head")
    keys(bird, { to: [[0.25, { up: 0 }], [0.5, { up: 0.082 }], [0.95, { up: 0.082 }], [1.1, { up: 0.128 }], [1.62, { up: 0.124 }], [1.78, { up: 0.172 }], [1.95, { up: 0.16 }]] }, { ease: "inout" })
    bird.blink({ at: 1.18 }).blink({ at: 1.5 })
    pose(bird, { head: { spin: 26 } }, { at: 1.16, for: 0.12, hold: 0.1 })
    pose(bird, { head: { spin: -24 } }, { at: 1.4, for: 0.12, hold: 0.1 })
    bird.shake({ at: 2.05, for: 0.7, deg: 26 })
    release(ring, { at: 2.28, grip: 0.2 })
    bird.flap(2.05, 4, 40)
    return { look: [bx, 0.135, bz + 0.02], eye: [bx + 0.16, 0.2, bz + 0.52], lens: 62, f: 4, to: { look: [bx, 0.142, bz + 0.02], eye: [bx + 0.13, 0.185, bz + 0.44] }, sky: MORNING }
  },
}

export const hole = {
  name: "hole", secs: 1.9,
  play() {
    Room()
    Props()
    const clock = Works(), great = Object.keys(clock.joints()).find((n) => n.endsWith("great wheel"))
    Drape()
    keys(clock, { joint: { [great]: [[0, 0], [0.1, 7], [0.24, -1.5], [0.32, 0], [0.62, 0], [0.72, 8], [0.88, -2], [0.97, 0], [1.2, 0], [1.29, 5], [1.42, 0]] } })
    const bird = Bird({ at: [-0.236, 0.105, 0.18], spin: 130 })
    livwerk.light.set({ name: "socket_light", position: [-0.02, 0.5, 0.35], radius: 0.01, range: 1.5, color: [1, 0.86, 0.6], intensity: 9, cone: 2.6, target: [-0.075, 0.257, 0.01] })
    keys("socket_light", { power: [[0, 0.5], [0.35, 0.5], [0.6, 1.3], [1.9, 1]] })
    bird.tilt({ at: 0.4, to: "right", hold: 0.5, deg: 28 })
    bird.lookAt([bx, 0, bz], { at: 1.3, for: 0.22, hold: 1, most: 85 })
    return { look: [-0.1, 0.25, 0], eye: [-0.29, 0.31, 0.66], lens: 62, to: { look: [-0.09, 0.253, 0], eye: [-0.26, 0.3, 0.58] }, ease: "inout", sky: MORNING }
  },
}

export const heave = {
  name: "heave", secs: 1.8,
  play() {
    Room()
    Props()
    Works()
    Drape()
    const place = { at: [bx - 0.03, 0.02, bz], spin: 48 }, bird = Bird(place)
    carry(bird, { at: [bx - 0.03, -0.13, bz], spin: 48 }, held)
    keys(bird, { to: [[0, { up: -0.15 }], [0.42, { up: -0.15 }], [0.62, { up: 0.045 }], [0.78, { up: 0.03 }]], lean: [[0.7, { left: 0 }], [0.95, { left: 9 }], [1.25, { left: -7 }], [1.5, { left: 3 }], [1.7, { left: 0 }]] }, { ease: "inout" })
    bird.flap(0.8, 5, 50)
    bird.blink({ at: 1.5 })
    return { look: [bx + 0.03, 0.13, bz], eye: [bx + 0.14, 0.2, bz + 0.62], lens: 50, to: { look: [bx + 0.04, 0.14, bz], eye: [bx + 0.16, 0.2, bz + 0.58] }, sky: MORNING }
  },
}

export const climb = {
  name: "climb", secs: 2.1,
  play() {
    Room()
    Props()
    Works()
    Drape()
    const [x, , z] = PLACE.books, place = { at: [x - 0.29, 0.05, z + 0.1], spin: 90 }, bird = Bird(place)
    carry(bird, place, held)
    bird.jump({ at: -0.35, height: 0.12, to: { left: 0.155, down: 0.05 }, squash: 0.16 })
    bird.jump({ at: 0.58, height: 0.09, to: { left: 0.135, up: 0.19, back: 0.1 }, squash: 0.24 })
    bird.flap(0.12, 2)
    bird.flap(1, 2)
    bird.flap(1.52, 3, 48)
    keys(bird, { lean: [[1.5, { left: 0 }], [1.66, { left: 10 }], [1.84, { left: -4 }], [2, { left: 1 }]] })
    return { look: [x - 0.1, 0.12, z], eye: [x - 0.22, 0.2, z + 0.86], lens: 44, to: { look: [x + 0.05, 0.245, z], eye: [x - 0.02, 0.27, z + 0.78] }, ease: "inout", sky: MORNING }
  },
}

export const fit = {
  name: "fit", secs: 2.5,
  play() {
    Room()
    Props()
    Drape()
    const clock = Works(), wheel = Gear({ finish: brass }).connect(clock.inner("idler").socket("wheel"))
    const [x, , z] = PLACE.books, bird = Bird({ at: [x, 0.19, z + 0.002], spin: 90 })
    keys(wheel, { to: [[0, { right: 0.03, up: 0.03, front: 0.01 }], [0.4, { right: 0.002, up: 0.002 }], [0.5, { up: 0 }]] }, { ease: "inout" })
    push(clock, wheel, { at: 0.5, secs: 0.55 })
    run(clock, { at: 1.15, secs: 4, winding: 3, hours: 2 })
    bird.reach("here", { at: 0, for: 0.02, hand: ["footL", "footR"], hold: 1.5 })
    bird.reach(wheel.right, { at: -0.3, for: 0.2, hand: "mouth", hold: 1.05, back: 0.25 })
    bird.tilt({ at: 1.5, to: "left" })
    bird.flap(1.75, 2, 40)
    return { look: [-0.085, 0.262, 0.01], eye: [0.05, 0.3, 0.42], lens: 52, to: [{ look: [-0.08, 0.262, 0.01], eye: [0.045, 0.3, 0.4] }, { look: [-0.04, 0.31, 0], eye: [0.1, 0.34, 0.62] }], ease: "in", sky: MORNING }
  },
}
