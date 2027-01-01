import { assemble, ball, cyl, go, group, keys, lathe, livwerk, look, params, rod, torus, tube } from "livwerk"
import petal from "./petal.livwerk.js"

const { open, petals, tone, light } = params({
  open: { value: 1, min: 0, max: 1, note: "How far it is open while still" },
  petals: { value: 8, min: 5, max: 10, step: 1, note: "Outer petals" },
  tone: { value: "#f3c9bd", note: "Petal color" },
  light: { value: "#ffcf8f", note: "Light color" },
})
const brass = look({ color: "#c99a52", metal: 1, rough: 0.28 })
const walnut = look({ color: "#5a3a26", rough: 0.42, coat: 0.35, on: { noise: [2, 40], color: "#3c2416", mix: 0.5 } })
const shell = look({ color: tone, rough: 0.45, soft: 1.7, soft_color: "#ffb08a", coat: 0.2 })

const foot = lathe("foot", { profile: [[0, 0], [0.078, 0], [0.082, 0.004], [0.081, 0.011], [0.066, 0.018], [0.03, 0.022], [0, 0.023]], curve: true, mat: walnut })
const inlay = torus("inlay", { radius: 0.0655, tube: 0.0011, mat: brass }).center([0, 0.0181, 0], { through: true })
const button = cyl("button", { radius: 0.0085, height: 0.006, round: 0.0015, mat: brass }).center([0, 0.0215, 0.045], { through: true })
const stem = tube("stem", { path: [[0, 0.02, -0.012], [-0.012, 0.09, -0.016], [-0.006, 0.17, -0.006], [0, 0.245, 0], [0, 0.262, 0]], radius: [0.0062, 0.0046, 0.0042, 0.005, 0.0055], through: true, mat: brass })

const hub = 0.27
const rings = [
  { name: "outer", many: petals, ring: 0.026, y: hub, height: 0.125, belly: 0.034, far: 74, late: 0 },
  { name: "inner", many: petals - 2, ring: 0.0165, y: hub + 0.007, height: 0.1, belly: 0.026, far: 38, late: 0.35 },
]
const cup = lathe("cup", { profile: [[0, hub - 0.014], [0.008, hub - 0.014], [0.0225, hub - 0.004], [0.0225, hub + 0.0005], [0.0135, hub + 0.0045], [0.0125, hub + 0.008], [0, hub + 0.009]], curve: false, mat: brass })
const globe = ball("globe", { radius: 0.0115, mat: { color: "#fff4e2", rough: 0.5, glow: { color: light, power: 7 } } }).center([0, hub + 0.033, 0], { through: true })
const wick = rod("wick", { radius: 0.0035, height: 0.02, mat: brass }).center([0, hub + 0.015, 0], { through: true })
const body = [foot, inlay, button, stem, cup, globe, wick], leaves = [], rules = []

for (const { name, many, ring, y, height, belly, far } of rings) for (let i = 0; i < many; i++) {
  const turn = (i + (name === "inner" ? 0.5 : 0)) * 360 / many, a = turn * Math.PI / 180, side = 0.007
  const lug = cyl(name + " lug", { radius: 0.0022, height: 0.006, mat: brass }).lay("left").center([ring * Math.sin(a) + side * Math.cos(a), y, ring * Math.cos(a) - side * Math.sin(a)], { spin: turn, through: true })
  const leaf = petal(name + " petal", { height, ring, belly, share: Math.PI / many, mat: shell, pin: brass })
  body.push(lug)
  leaves.push(leaf)
  rules.push({ hinge: [leaf.inner("knuckle").axis, lug.axis], seat: [leaf.inner("knuckle").tip, lug.root], name: name + (i + 1), range: [0, 90], value: far * open })
}

const lamp = assemble("lamp", [group("stand", body), ...leaves], rules)

const bloom = { press: 0.5, open: 0.8, opened: 2.9, close: 5.2, closed: 7.2, end: 7.8 }
for (const { name, many, far, late } of rings) for (let i = 0; i < many; i++) {
  const wait = late + (i * 3 % many) * 0.07
  keys(lamp, { joint: { [name + (i + 1)]: [[0, 0], [bloom.open + wait, 0], [bloom.opened - 0.7 + wait, far * 1.04], [bloom.opened - 0.3 + wait, far], [bloom.close + wait * 0.5, far], [bloom.closed - 0.5 + wait * 0.5, 0], [bloom.end, 0]] } })
}
for (const at of [bloom.press, bloom.close - 0.35]) keys(button, { to: [[at, { down: 0 }], [at + 0.1, { down: 0.0028 }], [at + 0.3, { down: 0 }]] })
keys(globe, { glow: [[0, { color: light, power: 0.25 }], [bloom.open, { color: light, power: 0.25 }], [bloom.opened - 0.4, { color: light, power: 7 }], [bloom.close + 0.3, { color: light, power: 7 }], [bloom.closed - 0.3, { color: light, power: 0.25 }]] })
livwerk.light.set({ name: "bulb", position: [0, hub + 0.033, 0], radius: 0.0125, range: 1, color: [1, 0.6, 0.34], intensity: 0.008 })
keys("bulb", { power: [[0, 0.04], [bloom.open, 0.04], [bloom.opened - 0.4, 1], [bloom.close + 0.3, 1], [bloom.closed - 0.3, 0.04]] })
