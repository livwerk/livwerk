import { attach, ball, box, cloth, cyl, group, keys, lathe, limb, look, mat, pose, torus, tube, union, wet, wood, words } from "livwerk"
import Wheel from "../astronomical-clock/packages/clockwork/wheel.livwerk.js"
import Tumbler from "../workshop/packages/workshop/glass.livwerk.js"
import { bird, blink, chirp, droop, lidded, shakeOff } from "../little-bird/main.livwerk.js"

const loose = { float: true, through: true }
export const brass = look({ color: "#d8a64c", metal: 1, rough: 0.25 }), velvet = mat.velvet({ color: "#a2233c" }), oak = look({ color: "#7b4e2e", rough: 0.55 })

const own = { blink: bird.blink, shake: bird.shake }
bird.blink = ({ at = 0, times = 1 } = {}) => { blink(at, times); return bird }
bird.shake = (o) => { lidded(o.at, 0.9, (o.for ?? 0.8) - 0.12); return own.shake.call(bird, o) }
bird.chirp = chirp
bird.flap = (at, times = 3, wide = 62) => Array.from({ length: times }, (_, i) => pose(bird, { wingL: { left: wide }, wingR: { right: wide } }, { at: at + i * 0.17, for: 0.07, hold: 0.02 }))
bird.droop = droop
bird.shakeOff = shakeOff

export function Bird({ at = [0, 0, 0], spin = 0, wet: soak } = {}) {
  keys(bird, { to: [[0, { left: at[0], up: at[1], front: at[2] }]], spin: [[0, spin]] }, { about: [0, 0, 0] })
  if (soak) wet(bird, { at: -1, amount: 1, soak: 0.01, dry: 0, ...soak })
  return bird
}
export const NoBird = () => keys(bird, { hide: [[0, 1]] })

const LEATHER = ["#6b2a22", "#274a4d", "#8d6a34", "#43324f", "#6e4630"]
function Book(i, { wide, high, deep }) {
  const cloth = look({ color: LEATHER[i % 5], rough: 0.7, on: { noise: [0.6, 0.6], bump: 0.35 } }), t = 0.0028, gilt = look({ color: "#c79a4b", metal: 1, rough: 0.4 })
  const boards = [-1, 1].map((s) => box("board", { size: [wide, t, deep], round: 0.0011, mat: cloth }).center([0, s * (high - t) / 2, 0]))
  const pages = box("pages", { size: [wide - 0.007, high - 2 * t, deep - 0.008], round: 0.0008, mat: { color: "#e6d8b8", rough: 0.9, on: { noise: [90, 0.35], color: "#c9b68c", mix: 0.5, bump: 0.4 } } }).center([-0.001, 0, 0])
  const spine = limb("spine", { path: [[0, 0, -deep / 2], [0, 0, deep / 2]], radius: high / 2, flat: 0.34, up: [1, 0, 0], mat: cloth }).center([wide / 2 - 0.001, 0, 0], { through: true })
  const bands = [-0.36, -0.14, 0.14, 0.36].map((k) => limb("band", { path: [[0, 0, -0.0016], [0, 0, 0.0016]], radius: high / 2 + 0.0008, flat: 0.38, up: [1, 0, 0], mat: gilt }).center([wide / 2 - 0.001, 0, k * deep], { through: true }))
  return group("book", [...boards, pages, spine, ...bands])
}
export function Books({ at = [0, 0, 0] } = {}) {
  const high = 0.19 / 5
  return group("books", LEATHER.map((_, i) => Book(i, { wide: 0.1 + 0.008 * Math.sin(i * 2.4), high, deep: 0.13 + 0.006 * Math.cos(i * 1.7) }).center([at[0], at[1] + high * (i + 0.5), at[2]], { spin: [184, -7, 176, 99, -4][i] })))
}

export const BOX = { size: [0.26, 0.11, 0.2], wall: 0.009 }
export function GearBox({ at = [0, 0, 0], spin = 0 } = {}) {
  const [w, h, d] = BOX.size, t = BOX.wall, n = 7, each = h / n, pine = wood({ color: "#b98a58", contrast: 0.7 })
  const long = (s) => union("long side", box("plank", { size: [w - 2 * t, h, t] }).center([0, h / 2, s * (d - t) / 2]), ...[1, -1].flatMap((e) => [0, 2, 4, 6].map((k) => box("finger", { size: [t + 0.001, each - 0.0003, t] }).center([e * (w - t) / 2, (k + 0.5) * each, s * (d - t) / 2]))), { mat: pine })
  const short = (s) => union("short side", box("plank", { size: [t, h, d - 2 * t] }).center([s * (w - t) / 2, h / 2, 0]), ...[1, -1].flatMap((e) => [1, 3, 5].map((k) => box("finger", { size: [t, each - 0.0003, t + 0.001] }).center([s * (w - t) / 2, (k + 0.5) * each, e * (d - t) / 2]))), { mat: pine })
  const label = group("label", [
    box("paper", { size: [0.085, 0.046, 0.0006], mat: { color: "#e5d3a8", rough: 0.95, on: { noise: [14, 9], color: "#b8975c", mix: 0.45 } } }).center([0, h * 0.5, d / 2 + 0.0004], { spin: 0 }),
    words("print", { text: "GEARS", size: 0.0135, depth: 0.0004, mat: { color: "#4a2f1d", rough: 0.9 } }).center([0, h * 0.53, d / 2 + 0.0009], { through: true }),
    box("rule", { size: [0.058, 0.0012, 0.0004], mat: { color: "#7a3324", rough: 0.9 } }).center([0, h * 0.4, d / 2 + 0.0009], { through: true }),
  ])
  const gears = Array.from({ length: 15 }, (_, i) => {
    const teeth = [18, 24, 30, 36][(i * 7) % 4], a = i * 2.4, k = 0.03 + 0.055 * ((i * 5) % 7) / 6
    return Wheel({ teeth, module: 0.0015, thick: 0.004, bore: 0.006, spokes: teeth > 24 ? 5 : 0 }).named("loose gear").center([(w / 2 - 0.05) * Math.cos(a) * ((i % 3) + 1) / 3, k, (d / 2 - 0.045) * Math.sin(a) * ((i % 2) + 1) / 2], { lean: { back: 78 + 14 * Math.cos(i * 1.3), left: 18 * Math.sin(i) }, ...loose })
  })
  return group("gear box", [box("bottom", { size: [w - 2 * t, t, d - 2 * t], mat: pine }).center([0, t / 2, 0]), long(1), long(-1), short(1), short(-1), label, ...gears]).center([at[0], at[1] + h / 2, at[2]], { spin })
}

export const Ring = (at) => torus("small gear", { radius: 0.019, tube: 0.0042, mat: brass }).center(at, loose)

export function Glass({ at = [0, 0, 0], full = true } = {}) {
  box("block", { size: [0.075, at[1], 0.075], round: 0.004, mat: oak }).center([at[0], at[1] / 2, at[2]], { spin: 12 })
  return Tumbler({ fill: full ? 0.82 : 0 }).at(at)
}

export function Arm({ at = [0.2, 0, 0.03], reach = 0.178, high = 0.23 } = {}) {
  const post = cyl("arm post", { radius: 0.007, height: high, mat: brass }).center([at[0], high / 2, at[2]])
  const foot = cyl("arm foot", { radius: 0.03, height: 0.012, round: 0.003, mat: brass }).center([at[0], 0.006, at[2]])
  const beam = limb("beam", { path: [[at[0] - 0.05, high, at[2]], [at[0], high, at[2]], [at[0] + reach, high, at[2]]], radius: [0.004, 0.005, 0.0035], mat: brass, ...loose })
  const fist = ball("fist", { radius: 0.013, mat: { color: "#2b4a86", metal: 1, rough: 0.25 } }).center([at[0] + reach, high, at[2]], loose)
  const weight = ball("weight", { radius: 0.018, mat: brass }).center([at[0] - 0.05, high, at[2]], loose)
  const sweep = group("sweep", [beam, fist, weight], loose)
  return { body: group("arm stand", [post, foot]), sweep, hub: [at[0], high, at[2]] }
}

export function Pad({ at = [0, 0, 0] } = {}) {
  const gold = look({ color: "#c9a05a", rough: 0.7 }), half = 0.088
  const pillow = box("pillow", { size: [half * 2 + 0.012, 0.062, half * 2 + 0.012], round: 0.029, mat: velvet }).center([at[0], at[1] + 0.031, at[2]], { spin: 8 })
  const spot = (x, z) => [at[0] + x, at[1] + 0.031, at[2] + z]
  for (const [sx, sz] of [[1, 1], [1, -1], [-1, 1], [-1, -1]]) {
    const tuft = limb("tassel", { path: [spot(sx * half, sz * half), spot(sx * (half + 0.014), sz * (half + 0.014)), spot(sx * (half + 0.026), sz * (half + 0.026))], radius: [0.0045, 0.005, 0.0085], mat: gold, ...loose })
    attach(tuft, pillow)
  }
  attach(ball("button", { radius: [0.008, 0.004, 0.008], mat: gold }).center([at[0], at[1] + 0.0625, at[2]], loose), pillow)
  return pillow
}

export const Sheet = (at, size = 0.42) => cloth("velvet", { size: [size, size], cell: 0.014, mat: velvet }).center(at, loose)

export function Cord({ from, to }) {
  const line = tube("cord", { path: [from, [(from[0] + to[0]) / 2 + 0.004, (from[1] + to[1]) / 2, to[2]], to], radius: 0.0028, mat: { color: "#c9a05a", rough: 0.8 }, ...loose })
  const knob = limb("tassel", { path: [to, [to[0], to[1] - 0.016, to[2]], [to[0], to[1] - 0.045, to[2]]], radius: [0.007, 0.0075, 0.011], mat: { color: "#d9b25f", rough: 0.9 }, ...loose })
  return group("pull", [line, knob], loose)
}

export const Gear = (o) => Wheel({ teeth: 64, module: 0.0014, bore: 0.006, pin: 0.009, ...o }).named("idler wheel")
