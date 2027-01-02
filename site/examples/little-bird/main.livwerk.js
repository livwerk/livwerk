import { ball, fur, group, limb, livwerk, params, play, pose, rig } from "livwerk"

const { root, tip, fluff } = params({
  root: { value: "#c45b12", note: "Down near the skin" },
  tip: { value: "#ff9f48", note: "Down at the tips" },
  fluff: { value: 0.75, min: 0, max: 1.5, note: "How much the down stands out" },
})
const skin = { color: "#a04f16", rough: 0.9 }, horn = { color: "#f2922a", rough: 0.36, coat: 0.35 }
const loose = { float: true, through: true }

const body = ball("body", { radius: [0.05, 0.047, 0.05], mat: skin }).center([0, 0.064, 0], loose)
const head = ball("head", { radius: [0.0385, 0.036, 0.0375], mat: skin }).center([0, 0.112, 0.011], loose)
const eyes = [-1, 1].map((s) => ball("eye", { radius: 0.0083, mat: { color: "#0e0704", rough: 0.05, coat: 0.45 } }).center([s * 0.0192, 0.1165, 0.0405], loose))
const upper = limb("upper beak", { path: [[0, 0.1085, 0.042], [0, 0.1086, 0.053], [0, 0.1052, 0.0628]], radius: [0.0082, 0.0062, 0.0012], flat: 0.75, mat: horn, ...loose })
const lower = limb("lower beak", { path: [[0, 0.1032, 0.042], [0, 0.1018, 0.05], [0, 0.1022, 0.0568]], radius: [0.0061, 0.0046, 0.001], flat: 0.6, mat: horn, ...loose })
const wing = (s) => ball("wing", { radius: [0.011, 0.024, 0.031], mat: skin }).center([s * 0.049, 0.066, -0.006], loose)
const wings = [wing(1), wing(-1)]
const tail = ball("tail", { radius: [0.014, 0.01, 0.02], mat: skin }).center([0, 0.05, -0.052], loose)
const toe = (s, a) => limb("toe", { path: [0, 0.016, 0.022].map((r, i) => [s * 0.019 + r * Math.sin(a), [0.0036, 0.0034, 0.0022][i], 0.008 + r * Math.cos(a)]), radius: [0.0027, 0.0024, 0.0013], mat: horn, ...loose })
const foot = (s) => group("foot", [
  limb("shank", { path: [[s * 0.018, 0.032, 0.004], [s * 0.019, 0.004, 0.008]], radius: 0.0027, mat: horn }),
  toe(s, -0.5), toe(s, 0), toe(s, 0.5),
  limb("heel", { path: [[s * 0.019, 0.0036, 0.008], [s * 0.019, 0.0028, -0.005]], radius: [0.0026, 0.0014], mat: horn }),
], loose)
const feet = [foot(1), foot(-1)]

const blend = (a, b, k) => "#" + [1, 3, 5].map((i) => Math.round(parseInt(a.slice(i, i + 2), 16) * (1 - k) + parseInt(b.slice(i, i + 2), 16) * k).toString(16).padStart(2, "0")).join("")
const ramp = (a, b, x) => { const t = Math.min(1, Math.max(0, (x - a) / (b - a))); return t * t * (3 - 2 * t) }
const near = (p, to, r) => 1 - ramp(r * 0.45, r, Math.hypot(Math.abs(p[0]) - to[0], p[1] - to[1], p[2] - to[2]))
const down = fur([body, head], {
  name: "down", length: 0.0125, color: root, tip, fluff, comb: [0, -0.75, -0.55], lean: 0.42, clump: 0.3, frizz: 0.45, vary: 0.4, gap: 0.0002, seed: 4,
  clear: [...eyes, upper, lower, ...feet],
  long: ({ at }) => 1 + 1.3 * near(at, [0, 0.083, 0.002], 0.014) - 0.4 * near(at, [0, 0.047, 0.05], 0.03),
  paint({ at, to }) {
    const belly = ramp(0.15, 0.8, to[2] - 0.3 * Math.abs(to[0]) + 0.2) * (1 - ramp(0, 0.026, at[1])), face = 0.6 * near(at, [0.009, 0.048, 0.05], 0.02)
    const pale = Math.max(belly, face), cheek = near(at, [0.028, 0.041, 0.04], 0.013)
    return [blend(blend(root, "#eebd7c", pale), "#e8603a", cheek * 0.7), blend(blend(tip, "#fff0d2", pale), "#ff8f62", cheek * 0.75)]
  },
})
const quills = { color: blend(root, "#7a3408", 0.35), tip: blend(tip, "#e8832a", 0.5), lean: 0.85, fluff: 0.3 * fluff + 0.1, clump: 0.55, vary: 0.35 }
const plumes = wings.map((w, i) => fur(w, { ...quills, name: "plumes", length: 0.017, comb: [0, -0.35, -1], seed: 7 + i }))
const fan = fur(tail, { ...quills, name: "tail fan", length: 0.022, comb: [0, 0.3, -1], lean: 0.7, seed: 9 })

export const bird = group("bird", [body, head, ...eyes, upper, lower, ...wings, tail, ...feet, down, ...plumes, fan])
const side = (n, s, i) => ({
  ["wing" + n]: { on: "chest", at: [s * 0.045, 0.084, 0.006], to: [s * 0.05, 0.046, -0.024], hold: wings[i] },
  ["leg" + n]: { on: "hips", at: [s * 0.018, 0.036, 0.004] },
  ["foot" + n]: { on: "leg" + n, at: [s * 0.019, 0.005, 0.008], to: [s * 0.019, 0.004, 0.028], hold: feet[i] },
})
rig(bird, {
  hips: { at: [0, 0.046, -0.004] },
  chest: { on: "hips", at: [0, 0.07, 0], to: [0, 0.09, 0.004] },
  head: { on: "chest", at: [0, 0.094, 0.007], to: [0, 0.145, 0.012], hold: [...eyes, upper] },
  jaw: { on: "head", at: [0, 0.1045, 0.04], to: [0, 0.102, 0.057], hold: lower },
  tail1: { on: "hips", at: [0, 0.05, -0.04], to: [0, 0.056, -0.085], hold: tail },
  ...side("L", 1, 0), ...side("R", -1, 1),
})
bird.sway(["tail1"])

livwerk.clip.wave({ id: "shake", rig: "rig.bird", duration: 0.15, bones: { chest: { axis: [0, 1, 0], deg: 17 }, head: { axis: [0, 1, 0], deg: 15, phase: 0.14 }, wingL: { axis: [0, 0, 1], deg: 14, phase: 0.1 }, wingR: { axis: [0, 0, 1], deg: 14, phase: 0.1 } } })
export const shake = (at, long = 0.7) => play(bird, "shake", { at, for: long, loop: true, fade: 0.14, layer: "shake" })
export const chirp = (at, times = 2) => Array.from({ length: times }, (_, i) => pose(bird, { jaw: { down: 24 }, head: { back: 7 } }, { at: at + i * 0.24, for: 0.08, hold: 0.04 }))
export const flap = (at, times = 3) => Array.from({ length: times }, (_, i) => pose(bird, { wingL: { left: 62 }, wingR: { right: 62 } }, { at: at + i * 0.17, for: 0.07, hold: 0.02 }))

bird.blink({ at: 0.35, every: 1.7, until: 4 })
shake(0.9)
chirp(2)
bird.jump({ at: 2.9, height: 0.045 })
flap(3)
