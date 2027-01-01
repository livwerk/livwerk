import { attach, ball, become, both, box, cyl, group, limb, livwerk, look, params, pose, rig, torus, tube, union } from "livwerk"

const { coat, scarf: wool, jump } = params({
  coat: { value: "#d9a06a", note: "Fur color" },
  scarf: { value: "#b8323a", note: "Scarf color" },
  jump: { value: 0.16, min: 0.05, max: 0.35, unit: "m", note: "How high it jumps for joy" },
})
const fur = look({ color: coat, rough: 0.8 }), pale = look({ color: "#fbeedd", rough: 0.85 }), dark = look({ color: "#2a211d", rough: 0.35 })

const arm = (k) => limb("arm", { path: [[0.07 * k, 0.45, 0], [0.145 * k, 0.385, 0], [0.2 * k, 0.32, 0.01]], radius: [0.03, 0.026, 0.034] })
const leg = (k) => limb("leg", { path: [[0.052 * k, 0.27, 0], [0.06 * k, 0.15, 0.008], [0.06 * k, 0.035, 0]], radius: [0.048, 0.038, 0.034] })
const shoe = (k) => ball("foot", { radius: [0.04, 0.027, 0.064] }).center([0.06 * k, 0.027, 0.02])
const ear = (k) => limb("ear", { path: [[0.05 * k, 0.69, 0], [0.068 * k, 0.78, -0.008], [0.082 * k, 0.88, -0.02]], radius: [0.022, 0.03, 0.014], flat: 0.6 })
const body = union("body", ball("torso", { radius: [0.1, 0.135, 0.09] }).center([0, 0.37, 0]), arm(-1), arm(1), leg(-1), leg(1), shoe(-1), shoe(1), { blend: 0.03, mat: fur })
const head = union("head", ball("skull", { radius: [0.118, 0.108, 0.105] }).center([0, 0.61, 0]), ear(-1), ear(1), { blend: 0.02, mat: fur })
const tail = ball("tail", { radius: 0.036, mat: pale }).center([0, 0.3, -0.105], { through: true })
const muzzle = ball("muzzle", { radius: [0.052, 0.038, 0.034], mat: pale }).center([0, 0.583, 0.086], { through: true })
const nose = ball("nose", { radius: [0.013, 0.009, 0.009], mat: dark }).center([0, 0.603, 0.118], { through: true })
const eyes = both((side) => ball("eye", { radius: [0.014, 0.019, 0.009], mat: { color: "#15100e", rough: 0.06, coat: 1 } }).center([side === "left" ? 0.046 : -0.046, 0.638, 0.092], { through: true }))
const mouth = tube("mouth", { path: [[-0.024, 0.575, 0.1135], [-0.012, 0.5735, 0.1175], [0, 0.573, 0.119], [0.012, 0.5735, 0.1175], [0.024, 0.575, 0.1135]], radius: 0.003, through: true, mat: dark })
const scarf = torus("scarf", { radius: 0.066, tube: 0.021, mat: { color: wool, rough: 0.95, on: { noise: [2, 6], bump: 0.6 } } }).center([0, 0.497, 0.002], { through: true })
const buttons = [0.42, 0.37, 0.32].map((y) => cyl("button", { radius: 0.011, height: 0.006, round: 0.002, mat: { color: "#3d6f9e", rough: 0.3 } }).on(body.front.slide({ up: y - 0.262 })))
const rabbit = group("rabbit", [body, head, tail, muzzle, nose, eyes, mouth, scarf, buttons])

livwerk.shapekey.make({ id: mouth, name: "smile", brush: [-1, 1].map((k) => ({ kind: "grab", at: [0.025 * k, 0.575, 0.1135], radius: 0.026, offset: [0.005 * k, 0.012, -0.004] })) })
const side = (n, k) => ({
  ["ear" + n]: { on: "head", at: [0.05 * k, 0.695, 0] }, ["earTip" + n]: { on: "ear" + n, at: [0.068 * k, 0.78, -0.008], to: [0.084 * k, 0.89, -0.02] },
  ["arm" + n]: { on: "chest", at: [0.075 * k, 0.445, 0] }, ["hand" + n]: { on: "arm" + n, at: [0.145 * k, 0.385, 0], to: [0.212 * k, 0.305, 0.01] },
  ["leg" + n]: { on: "hips", at: [0.052 * k, 0.27, 0] }, ["knee" + n]: { on: "leg" + n, at: [0.06 * k, 0.15, 0.008] }, ["foot" + n]: { on: "knee" + n, at: [0.06 * k, 0.035, 0], to: [0.06 * k, 0.02, 0.07] },
})
rig(rabbit, {
  hips: { at: [0, 0.3, 0], hold: tail }, chest: { on: "hips", at: [0, 0.4, 0], to: [0, 0.48, 0] },
  head: { on: "chest", at: [0, 0.51, 0], to: [0, 0.72, 0], hold: [muzzle, nose, eyes, mouth] },
  ...side("R", 1), ...side("L", -1),
}, { wear: scarf })
for (const b of buttons) attach(b, body)

const stump = cyl("stump", { radius: 0.06, height: 0.24, round: 0.008, mat: { color: "#8a6344", rough: 0.85, on: { noise: [3, 60], color: "#5f4230", mix: 0.5 } } }).center([0.27, 0.12, 0.1])
const fruit = ball("fruit", { radius: [0.04, 0.036, 0.04], mat: { color: "#c8352e", rough: 0.25, coat: 0.6 } }).center([0.27, 0.276, 0.1])
const stalk = limb("stalk", { path: [[0.27, 0.306, 0.1], [0.272, 0.326, 0.1]], radius: [0.0035, 0.0045], through: true, mat: { color: "#5a3d28", rough: 0.8 } })
const leaf = limb("leaf", { path: [[0.271, 0.315, 0.1], [0.287, 0.326, 0.1], [0.306, 0.322, 0.1]], radius: [0.003, 0.011, 0.002], flat: 0.25, through: true, mat: { color: "#5d9a45", rough: 0.6 } })
const apple = group("apple", [fruit, stalk, leaf])
const lump = box("lump", { size: [0.07, 0.05, 0.065], round: 0.018, mat: { color: "#a99c8c", rough: 0.9 } }).center([0.27, 0.265, 0.1], { spin: 20 })

rabbit.sway(["earR", "earL"]).blink({ at: 0.5, every: 1.9, until: 6.5 })
rabbit.lookAt(fruit, { at: 0.3, for: 0.4, hold: 2.9 })
become(lump, apple, { at: 1.1, for: 0.9 })
rabbit.smile({ at: 1.8 })
rabbit.grab(apple, { at: 2.5, for: 0.5 })
pose(rabbit, { armR: { up: 55 } }, { at: 3.1, for: 0.5, hold: true })
rabbit.jump({ at: 3.8, height: jump, to: { right: 0.22 } })
rabbit.wave({ at: 5, hand: "L", times: 3 })
