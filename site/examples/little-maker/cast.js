import { ball, box, cloth, cyl, group, keys, lathe, limb, look, pose, torus, tube, wet } from "livwerk"
import Wheel from "../astronomical-clock/packages/clockwork/wheel.livwerk.js"
import { bird, blink, chirp, lidded } from "../little-bird/main.livwerk.js"

const loose = { float: true, through: true }
export const brass = look({ color: "#d8a64c", metal: 1, rough: 0.25 }), velvet = look({ color: "#6d1626", rough: 0.95 }), oak = look({ color: "#7b4e2e", rough: 0.55 })

const own = { blink: bird.blink, shake: bird.shake }
bird.blink = ({ at = 0, times = 1 } = {}) => { blink(at, times); return bird }
bird.shake = (o) => { lidded(o.at, 0.9, (o.for ?? 0.8) - 0.12); return own.shake.call(bird, o) }
bird.chirp = chirp
bird.flap = (at, times = 3, wide = 62) => Array.from({ length: times }, (_, i) => pose(bird, { wingL: { left: wide }, wingR: { right: wide } }, { at: at + i * 0.17, for: 0.07, hold: 0.02 }))
bird.droop = (at, amount, hold) => lidded(at, amount, hold, 0.04)

export function Bird({ at = [0, 0, 0], spin = 0, wet: soak } = {}) {
  keys(bird, { to: [[0, { left: at[0], up: at[1], front: at[2] }]], spin: [[0, spin]] }, { about: [0, 0, 0] })
  if (soak) wet(bird, { at: 0, amount: 1, soak: 0.01, dry: 0, ...soak })
  return bird
}
export const NoBird = () => keys(bird, { hide: [[0, 1]] })

export function Books({ at = [0, 0, 0], tints = ["#7c2f2a", "#2f5d62", "#c9a05a", "#4a3b5c", "#8a5f3f"] } = {}) {
  const high = 0.19 / tints.length
  return group("books", tints.map((color, i) => box("book", { size: [0.1 + 0.008 * Math.sin(i * 2.4), high, 0.13 + 0.006 * Math.cos(i * 1.7)], round: 0.003, mat: { color, rough: 0.75 } }).center([at[0], at[1] + high * (i + 0.5), at[2]], { spin: [4, -7, 3, 9, -4][i] })))
}

export const BOX = { size: [0.26, 0.11, 0.2], wall: 0.008 }
export function GearBox({ at = [0, 0, 0], spin = 0 } = {}) {
  const [w, h, d] = BOX.size, t = BOX.wall, wall = (size, c) => box("side", { size, round: 0.002, mat: oak }).center(c)
  const walls = [wall([w, t, d], [0, t / 2, 0]), ...[1, -1].flatMap((s) => [wall([w, h, t], [0, h / 2, s * (d - t) / 2]), wall([t, h, d - 2 * t], [s * (w - t) / 2, h / 2, 0])])]
  const gears = Array.from({ length: 15 }, (_, i) => {
    const r = 0.018 + 0.013 * ((i * 7) % 4) / 3, a = i * 2.4, k = 0.03 + 0.055 * ((i * 5) % 7) / 6
    return torus("loose gear", { radius: r, tube: r * 0.2, mat: brass }).center([(w / 2 - 0.05) * Math.cos(a) * ((i % 3) + 1) / 3, k, (d / 2 - 0.045) * Math.sin(a) * ((i % 2) + 1) / 2], { lean: { left: 18 * Math.sin(i), front: 22 * Math.cos(i * 1.3) }, ...loose })
  })
  return group("gear box", [...walls, ...gears]).center([at[0], at[1] + h / 2, at[2]], { spin })
}

export const Ring = (at) => torus("small gear", { radius: 0.019, tube: 0.0042, mat: brass }).center(at, loose)

export function Glass({ at = [0, 0, 0], full = true } = {}) {
  const wall = lathe("glass", { profile: [[0, 0], [0.027, 0], [0.033, 0.1], [0.0312, 0.1], [0.0255, 0.006], [0, 0.006]], mat: { color: "#f6fbfc", rough: 0.01, clear: 1, ior: 1.45 } }).at([0, 0, 0])
  const water = full && lathe("water", { profile: [[0, 0.0065], [0.0254, 0.0065], [0.0305, 0.084], [0, 0.084]], mat: { color: "#eef7fa", rough: 0, clear: 1, ior: 1.33 }, through: true }).at([0, 0.0065, 0])
  const block = at[1] > 0 ? [box("block", { size: [0.075, at[1], 0.075], round: 0.004, mat: oak }).center([at[0], at[1] / 2, at[2]], { spin: 12 })] : []
  return Object.assign(group("tumbler", full ? [wall, water] : [wall]).at(at), { block })
}

export function Arm({ at = [0.2, 0, 0.03], reach = 0.178, high = 0.205 } = {}) {
  const post = cyl("arm post", { radius: 0.007, height: high, mat: brass }).center([at[0], high / 2, at[2]])
  const foot = cyl("arm foot", { radius: 0.03, height: 0.012, round: 0.003, mat: brass }).center([at[0], 0.006, at[2]])
  const beam = limb("beam", { path: [[at[0] - 0.05, high, at[2]], [at[0], high, at[2]], [at[0] + reach, high, at[2]]], radius: [0.004, 0.005, 0.0035], mat: brass, ...loose })
  const fist = ball("fist", { radius: 0.013, mat: { color: "#2b4a86", metal: 1, rough: 0.25 } }).center([at[0] + reach, high, at[2]], loose)
  const weight = ball("weight", { radius: 0.018, mat: brass }).center([at[0] - 0.05, high, at[2]], loose)
  const sweep = group("sweep", [beam, fist, weight], loose)
  return { body: group("arm stand", [post, foot]), sweep, hub: [at[0], high, at[2]] }
}

export function Pad({ at = [0, 0, 0] } = {}) {
  const pillow = ball("pillow", { radius: [0.1, 0.034, 0.1], mat: velvet }).center([at[0], at[1] + 0.034, at[2]], loose)
  const seam = torus("piping", { radius: 0.098, tube: 0.0035, mat: { color: "#c9a05a", rough: 0.6 } }).center([at[0], at[1] + 0.034, at[2]], loose)
  const button = ball("button", { radius: [0.008, 0.004, 0.008], mat: { color: "#c9a05a", rough: 0.5 } }).center([at[0], at[1] + 0.067, at[2]], loose)
  return group("cushion", [pillow, seam, button])
}

export const Sheet = (at, size = 0.42) => cloth("velvet", { size: [size, size], cell: 0.014, mat: velvet }).center(at, loose)

export function Cord({ from, to }) {
  const line = tube("cord", { path: [from, [(from[0] + to[0]) / 2 + 0.004, (from[1] + to[1]) / 2, to[2]], to], radius: 0.0028, mat: { color: "#c9a05a", rough: 0.8 }, ...loose })
  const knob = limb("tassel", { path: [to, [to[0], to[1] - 0.016, to[2]], [to[0], to[1] - 0.045, to[2]]], radius: [0.007, 0.0075, 0.011], mat: { color: "#d9b25f", rough: 0.9 }, ...loose })
  return group("pull", [line, knob], loose)
}

export const Gear = (o) => Wheel({ teeth: 64, module: 0.0014, bore: 0.006, pin: 0.009, ...o }).named("idler wheel")
