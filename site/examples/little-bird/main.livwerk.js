import { ball, fur, go, group, lathe, limb, params, pose, rig, splash, union } from "livwerk"

const { root, tip, fluff } = params({
  root: { value: "#c45b12", note: "Down near the skin" },
  tip: { value: "#ff9f48", note: "Down at the tips" },
  fluff: { value: 0.75, min: 0, max: 1.5, note: "How much the down stands out" },
})
const skin = { color: "#a04f16", rough: 0.9 }, horn = { color: "#f2922a", rough: 0.36, coat: 0.35 }
const loose = { float: true, through: true }
const { sin, cos, PI } = Math

const body = union("body",
  ball("belly", { radius: [0.05, 0.047, 0.05] }).center([0, 0.064, 0], loose),
  ball("skull", { radius: [0.0385, 0.0365, 0.0375] }).center([0, 0.111, 0.011], loose),
  { blend: 0.026, mat: skin, ...loose })

const cap = (name, out, inner, from, to, mat) => {
  const n = 14, arc = (r, a, b) => Array.from({ length: n + 1 }, (_, i) => { const q = (a + (b - a) * i / n) * PI / 180; return [r * sin(q), r * cos(q)] })
  return lathe(name, [...arc(out, from, to), ...arc(inner, to, from)], { segs: 48, mat })
}
const R = 0.0088
const eye = (s) => {
  const mid = [s * 0.0195, 0.1162, 0.0392]
  const set = (p) => p.pin(mid, { by: [0, 0, 0], lean: { front: 90 }, spin: s * 9, ...loose })
  const light = (name, size, x, y) => { const z = Math.sqrt(1 - x * x - y * y), k = R * 0.9; return ball(name, { radius: size, mat: { color: "#ffffff", glow: { color: "#fff6e8", power: 2.2 } } }).center([mid[0] + k * x, mid[1] + k * y, mid[2] + k * z], loose) }
  return [
    ball("globe", { radius: R * 0.93, mat: { color: "#1d0c05", rough: 0.6, "spec.strength": 0.3 } }).center(mid, loose),
    set(cap("iris", R * 0.945, R * 0.9, 0, 56, { color: "#6e3410", rough: 0.45, on: { noise: [0.25, 3], color: "#b8722c", mix: 0.5 } })),
    set(cap("pupil", R * 0.955, R * 0.9, 0, 35, { color: "#050302", rough: 0.6, "spec.strength": 0 })),
    ball("cornea", { radius: R, mat: { color: "#ffffff", clear: 1, ior: 1.22, rough: 0 } }).center(mid, loose),
    light("glint", 0.0011, 0.3, 0.46), light("spark", 0.0006, -0.36, -0.3),
  ]
}
const eyes = [eye(1), eye(-1)]
const lid = (name, out, back) => [1, -1].map((s) => cap(name, R * out, R * 1.005, 0, 90, { color: "#b0501c", rough: 0.9 }).pin([s * 0.0195, 0.1162, 0.0392], { by: [0, 0, 0], lean: { back }, ...loose }))
const lids = lid("lid", 1.06, 58), unders = lid("under lid", 1.03, 140)

const upper = limb("upper beak", { path: [[0, 0.1085, 0.042], [0, 0.1086, 0.053], [0, 0.1052, 0.0628]], radius: [0.0082, 0.0062, 0.0012], flat: 0.75, mat: horn, ...loose })
const lower = limb("lower beak", { path: [[0, 0.1032, 0.042], [0, 0.1018, 0.05], [0, 0.1022, 0.0568]], radius: [0.0061, 0.0046, 0.001], flat: 0.6, mat: horn, ...loose })
const wing = (s) => ball("wing", { radius: [0.011, 0.024, 0.031], mat: skin }).center([s * 0.049, 0.066, -0.006], loose)
const wings = [wing(1), wing(-1)]
const tail = ball("tail", { radius: [0.014, 0.01, 0.02], mat: skin }).center([0, 0.05, -0.052], loose)
const toe = (s, a) => limb("toe", { path: [0, 0.016, 0.022].map((r, i) => [s * 0.019 + r * sin(a), [0.0036, 0.0034, 0.0022][i], 0.008 + r * cos(a)]), radius: [0.0027, 0.0024, 0.0013], mat: horn, ...loose })
const foot = (s) => group("foot", [
  limb("shank", { path: [[s * 0.018, 0.032, 0.004], [s * 0.019, 0.004, 0.008]], radius: 0.0027, mat: horn }),
  toe(s, -0.5), toe(s, 0), toe(s, 0.5),
  limb("heel", { path: [[s * 0.019, 0.0036, 0.008], [s * 0.019, 0.0028, -0.005]], radius: [0.0026, 0.0014], mat: horn }),
], loose)
const feet = [foot(1), foot(-1)]

const blend = (a, b, k) => "#" + [1, 3, 5].map((i) => Math.round(parseInt(a.slice(i, i + 2), 16) * (1 - k) + parseInt(b.slice(i, i + 2), 16) * k).toString(16).padStart(2, "0")).join("")
const ramp = (a, b, x) => { const t = Math.min(1, Math.max(0, (x - a) / (b - a))); return t * t * (3 - 2 * t) }
const near = (p, to, r) => 1 - ramp(r * 0.4, r, Math.hypot(Math.abs(p[0]) - to[0], p[1] - to[1], p[2] - to[2]))
const down = fur(body, {
  name: "down", length: 0.0135, color: root, tip, fluff, comb: [0, -0.8, -0.35], lean: 0.45, clump: 0.3, frizz: 0.45, vary: 0.4, gap: 0.0004, seed: 4,
  clear: [...eyes.map((e) => e[3]), upper, lower, ...feet],
  long: ({ at }) => 1 + 1.2 * near(at, [0, 0.147, 0.002], 0.014) - 0.45 * near(at, [0, 0.111, 0.05], 0.03),
  paint({ at, to }) {
    const bib = ramp(0.05, 0.75, to[2] - 0.35 * Math.abs(to[0]) + 0.15) * (1 - ramp(0.066, 0.118, at[1])), face = 0.55 * near(at, [0.008, 0.111, 0.05], 0.026)
    const pale = Math.max(bib, face), cheek = near(at, [0.029, 0.1035, 0.037], 0.013)
    return [blend(blend(root, "#eebd7c", pale), "#e8603a", cheek * 0.6), blend(blend(tip, "#fff0d2", pale), "#ff8f62", cheek * 0.65)]
  },
})
const quills = { color: blend(root, "#7a3408", 0.35), tip: blend(tip, "#e8832a", 0.5), lean: 0.85, fluff: 0.3 * fluff + 0.1, clump: 0.55, vary: 0.35 }
const plumes = wings.map((w, i) => fur(w, { ...quills, name: "plumes", length: 0.017, comb: [0, -0.35, -1], seed: 7 + i }))
const fuzz = lids.map((l, i) => fur(l, {
  name: "lid fuzz", length: 0.0055, color: blend(root, "#e8603a", 0.3), tip: blend(tip, "#ff7a3c", 0.5), density: 3600, fluff: 0.5, lean: 0.6, clump: 0.08, frizz: 0.45, vary: 0.4, seed: 11 + i,
  comb: [0, 0.3, 1], mask: ({ at }) => (Math.hypot(...at) > R * 1.02 && at[1] > R * 0.07 ? 1 : 0), long: ({ at }) => 0.5 + 0.5 * ramp(0.1, 0.7, at[1] / R),
}))
const fan = fur(tail, { ...quills, name: "tail fan", length: 0.022, comb: [0, 0.3, -1], lean: 0.7, seed: 9 })

export const bird = group("bird", [body, ...eyes.flat(), ...lids, ...unders, upper, lower, ...wings, tail, ...feet, down, ...plumes, ...fuzz, fan])
const side = (n, s, i) => ({
  ["wing" + n]: { on: "chest", at: [s * 0.045, 0.084, 0.006], to: [s * 0.05, 0.046, -0.024], hold: wings[i] },
  ["leg" + n]: { on: "hips", at: [s * 0.018, 0.036, 0.004] },
  ["foot" + n]: { on: "leg" + n, at: [s * 0.019, 0.005, 0.008], to: [s * 0.019, 0.004, 0.028], hold: feet[i] },
  ["lid" + n]: { on: "head", at: [s * 0.0195, 0.1162, 0.0392], to: [s * 0.0195, 0.1162 + 0.01 * cos(1.012), 0.0392 - 0.01 * sin(1.012)], hold: lids[i] },
})
rig(bird, {
  hips: { at: [0, 0.046, -0.004] },
  chest: { on: "hips", at: [0, 0.07, 0], to: [0, 0.09, 0.004] },
  head: { on: "chest", at: [0, 0.094, 0.007], to: [0, 0.145, 0.012], hold: [...eyes.flat(), ...unders] },
  beak: { on: "head", at: [0, 0.1065, 0.038], to: [0, 0.1038, 0.0615], hold: upper },
  jaw: { on: "head", at: [0, 0.1045, 0.04], to: [0, 0.102, 0.057], hold: lower },
  tail1: { on: "hips", at: [0, 0.05, -0.04], to: [0, 0.056, -0.085], hold: tail },
  ...side("L", 1, 0), ...side("R", -1, 1),
})
bird.sway(["tail1", "wingL", "wingR"], { beat: 3.4 })

const many = (n, gap, at, move) => Array.from({ length: n }, (_, i) => move(at + i * gap))
export const lidded = (at, amount = 1, hold = 0.03, time = 0.07) => {
  const front = Math.min(108, 140 * amount)
  return pose(bird, { lidL: { front }, lidR: { front } }, { at, for: time, hold })
}
export const blink = (at, times = 1) => many(times, 0.26, at, (t) => lidded(t))
export const fluffUp = (at, long = 0.8) => { bird.shake({ at, for: long, deg: 22 }); lidded(at, 0.9, long - 0.12) }
export const shakeOff = (at, long = 0.9) => {
  fluffUp(at, long)
  let drops
  many(Math.round(long * 9), 0.08, at + 0.1, (t) => [1, -1].forEach((s) => { drops = splash(s > 0 ? body.left : body.right, { at: t, volume: 0.0015, speed: 1.3, spread: 0.6, fine: 0.21, dir: { left: s, up: 0.5 }, ...(drops ? { into: drops } : { name: "drops" }) }) ?? drops }))
}
export const droop = (at, long = 1.4) => {
  pose(bird, { chest: { front: 9 }, head: { front: 13 }, wingL: { right: 10 }, wingR: { left: 10 } }, { at, for: 0.35, hold: long - 0.35 })
  lidded(at, 0.38, long - 0.1, 0.2)
  bird.shake({ at: at + 0.4, for: long - 0.4, deg: 2.5 })
}
export const chirp = (at, times = 2) => many(times, 0.24, at, (t) => pose(bird, { jaw: { down: 24 }, head: { back: 7 } }, { at: t, for: 0.08, hold: 0.04 }))
export const flap = (at, times = 3) => many(times, 0.17, at, (t) => pose(bird, { wingL: { left: 62 }, wingR: { right: 62 } }, { at: t, for: 0.07, hold: 0.02 }))
export const take = (spot, at, hang = 0) => {
  pose(bird, { jaw: { down: 15 } }, { at, for: 0.3, hold: true })
  bird.grab(spot, { at, hand: "mouth" })
  if (hang) go(spot.piece, { at: at + 0.6, for: 0.6, lean: { front: hang }, about: spot })
}
