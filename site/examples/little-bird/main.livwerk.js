import { attach, ball, box, face, fur, go, group, keys, lathe, limb, livwerk, plate, pose, rig, splash, union, wet } from "livwerk"

const loose = { float: true, through: true }
const { sin, cos, PI, hypot, sqrt } = Math
const cream = "#ffe39a", skin = { color: cream, rough: 0.9 }, horn = { color: "#f58f2a", rough: 0.45, coat: 0.2 }
const sides = [1, -1], rad = PI / 180

const R = 0.026, OUT = 23
const spot = (s) => [s * 0.0258, 0.0985, 0.0436], seat = (s) => { const p = spot(s); return [p[0] - s * R * sin(OUT * rad), p[1], p[2] - R * cos(OUT * rad)] }
const facing = (s, p, out = s * OUT, up = 0) => p.pin(seat(s), { by: [0, 0, 0], lean: { left: out, front: 90 - up }, ...loose })
const shell = (name, out, inner, from, to, mat) => {
  const n = 14, arc = (r, a, b) => Array.from({ length: n + 1 }, (_, i) => { const q = (a + (b - a) * i / n) * rad; return [R * r * sin(q), R * r * cos(q)] })
  return lathe(name, [...arc(out, from, to), ...arc(inner, to, from)], { segs: 72, mat })
}
const oval = (s) => { const t = -s * 9 * rad; return Array.from({ length: 48 }, (_, i) => { const a = i * PI / 24, x = 0.0127 * cos(a), y = 0.0143 * sin(a); return [x * cos(t) - y * sin(t), x * sin(t) + y * cos(t)] }) }
const hole = (s) => plate("socket", { outline: oval(s), depth: 0.03, mat: skin }).center([spot(s)[0], spot(s)[1], spot(s)[2] + 0.0075], { spin: s * OUT, ...loose })
const head = union("head",
  ball("skull", { radius: [0.0525, 0.0435, 0.0465] }).center([0, 0.1055, 0], loose),
  ball("cheeks", { radius: [0.0545, 0.0355, 0.0452] }).center([0, 0.0985, 0.0005], loose),
  ...sides.map((s) => ball("orbit", { radius: R * 1.05 }).center(seat(s), loose)),
  { blend: 0.009, mat: skin, ...loose }).subtract(sides.map(hole))
const trunk = union("trunk",
  ball("belly", { radius: [0.0382, 0.031, 0.0352] }).center([0, 0.0465, -0.001], loose),
  ball("shoulders", { radius: [0.0335, 0.022, 0.031] }).center([0, 0.0635, -0.001], loose),
  { blend: 0.016, mat: skin, ...loose })

const wetlook = { rough: 0.5, "spec.strength": 0.4 }
const rand01 = (i) => { const x = sin(i * 127.1 + 11.7) * 43758.5453; return x - Math.floor(x) }
const IRIS = 26, PUPIL = 14.4, DEEP = 0.976
const eye = (s) => {
  const out = s * (OUT - 2.5), up = 2
  const aim = (q, turn, r) => { const a = q * rad, v = [sin(a) * cos(turn), sin(a) * sin(turn), cos(a)], u = up * rad, o = out * rad, y = v[1] * cos(u) + v[2] * sin(u), z = v[2] * cos(u) - v[1] * sin(u), c = seat(s); return [c[0] + R * r * (v[0] * cos(o) + z * sin(o)), c[1] + R * r * y, c[2] + R * r * (z * cos(o) - v[0] * sin(o))] }
  const fibers = (name, n, from, to, r, wide, colors, seed) => colors.map((color, k) => group(name, Array.from({ length: n }, (_, i) => i).filter((i) => i % colors.length === k).map((i) => {
    const turn = (i + 0.7 * rand01(seed + i)) * 2 * PI / n, a = from + 2.2 * rand01(seed + i * 3), b = to - 3.5 * rand01(seed + i * 5), bend = 0.05 * (rand01(seed + i * 7) - 0.5)
    return limb("fiber", { path: [0, 0.35, 0.7, 1].map((t) => aim(a + (b - a) * t, turn + bend * sin(t * 6), DEEP + r)), radius: [wide * 0.5, wide, wide * 0.8, wide * 0.2], flat: 0.35, mat: { color, rough: 0.6, "spec.strength": 0.3 }, ...loose })
  }), loose))
  const pane = (x, y) => box("glint", { size: [0.00112, 0.0013, 0.00014], round: 0.00007, mat: { color: "#ffffff", glow: { color: "#fff3e0", power: 0.85 } } }).center(aim(hypot(x, y), Math.atan2(y, x), 1.0025), { lean: { front: -up }, spin: out, ...loose })
  return {
    turn: [
      facing(s, shell("white", 0.99, 0.93, IRIS + 0.6, 60, { color: "#fffaf4", rough: 0.4, glow: { color: "#fff1e0", power: 0.1 } }), out, up),
      facing(s, shell("iris", DEEP, 0.92, 0, IRIS + 1.5, { color: "#4a210c", rough: 0.7, "spec.strength": 0.2 }), out, up),
      ...fibers("fibers", 84, PUPIL - 1, IRIS - 1.6, 0.0006, 0.00032, ["#6e3814", "#52260b", "#8a4e1e", "#5e2e0f"], 3),
      ...fibers("sparks", 42, PUPIL, 20.5, 0.0016, 0.0002, ["#a86a30", "#8c5422"], 91),
      facing(s, shell("limbus", DEEP + 0.0045, 0.93, IRIS - 1.5, IRIS + 1.4, { color: "#241006", rough: 0.8 }), out, up),
      facing(s, shell("pupil", DEEP + 0.0035, 0.93, 0, PUPIL, { color: "#040201", rough: 0.7, "spec.strength": 0 }), out, up),
      ...fibers("edge", 60, PUPIL - 1.5, PUPIL + 4.4, 0.0026, 0.00018, ["#0a0402"], 57),
    ],
    still: [pane(6.4, 10.6), pane(9.6, 10.2), pane(6.6, 6.9), pane(9.8, 6.5), facing(s, shell("spark", 1.002, 0.99, 0, 1.5, { color: "#ffffff", glow: { color: "#ffe9cc", power: 0.7 } }), out - 7, -6)],
  }
}
const eyes = sides.map(eye)
const LIFT = 67, TUCK = 98
const lifted = ([x, y, z], c, a = -LIFT * rad) => [x, c[1] + (y - c[1]) * cos(a) - (z - c[2]) * sin(a), c[2] + (y - c[1]) * sin(a) + (z - c[2]) * cos(a)]
const onEye = (s, x, y, r) => { const c = seat(s), p = spot(s), t = -s * 9 * rad, u = x * cos(t) - y * sin(t), w = x * sin(t) + y * cos(t), v = [p[0] + u * cos(OUT * rad) - c[0], w, p[2] - s * u * sin(OUT * rad) - c[2]], k = R * r / hypot(...v); return c.map((q, i) => q + v[i] * k) }
const lid = (s) => {
  const c = seat(s), p = spot(s), turn = { back: LIFT }, at = lifted([p[0], p[1], p[2] + 0.0075], c)
  return ball("lid", { radius: R * 1.05, mat: skin }).center(c, loose).intersect(plate("cut", { outline: oval(s), depth: 0.03, mat: skin }).center(at, { spin: s * OUT, lean: turn, ...loose }))
}
const lashes = (bend, drop) => sides.map((s) => limb("lash", { path: [-1, -0.75, -0.5, -0.25, 0, 0.25, 0.5, 0.75, 1].map((k) => lifted(onEye(s, k * 0.0118, drop - bend * (1 - k * k), 1.118), seat(s), -TUCK * rad)), radius: [0.0001, 0.0003, 0.00045, 0.00052, 0.00055, 0.00052, 0.00045, 0.0003, 0.0001], mat: { color: "#5a3216", rough: 0.9 }, ...loose }))
const lids = sides.map(lid), rests = lashes(0.006, -0.0045), smiles = lashes(-0.0062, -0.0035)

const upper = limb("upper beak", { path: [[0, 0.089, 0.038], [0, 0.0892, 0.0458], [0, 0.0882, 0.0504], [0, 0.0872, 0.0522]], radius: [0.0066, 0.006, 0.0036, 0.0013], flat: 0.6, mat: horn, ...loose })
const mouth = ball("mouth", { radius: [0.0042, 0.0026, 0.006], mat: { color: "#96291b", rough: 0.6 } }).center([0, 0.0858, 0.0402], loose)
const lower = limb("lower beak", { path: [[0, 0.0853, 0.038], [0, 0.0852, 0.0448], [0, 0.0859, 0.0488]], radius: [0.0046, 0.0038, 0.0011], flat: 0.42, mat: { ...horn, color: "#ee8122" }, ...loose })
const grin = limb("grin", { path: [-3, -2, -1, 0, 1, 2, 3].map((i) => [i * 0.0023, 0.0866 + 0.00042 * i * i, 0.05 - 0.00098 * i * i]), radius: [0.0002, 0.0004, 0.0004, 0.0003, 0.0004, 0.0004, 0.0002], mat: { color: "#8a3a12", rough: 0.8 }, ...loose })
const brows = sides.map((s) => limb("brow", { path: [-2, -1, 0, 1, 2].map((i) => [s * (0.0245 + i * 0.0036), 0.1222 - 0.0007 * i * i, 0.0405 - 0.0019 * i - 0.0003 * i * i]), radius: [0.0004, 0.0009, 0.0011, 0.0009, 0.0004], mat: { color: "#edc062", rough: 0.9 }, ...loose }))

const wings = sides.map((s) => ball("wing", { radius: [0.0072, 0.0175, 0.0125], mat: skin }).center([s * 0.0405, 0.0535, 0.001], { lean: { [s > 0 ? "right" : "left"]: 30 }, ...loose }))
const tail = ball("tail", { radius: [0.011, 0.008, 0.012], mat: skin }).center([0, 0.0395, -0.0355], loose)
const foot = (s) => group("foot", [
  limb("shank", { path: [[s * 0.0126, 0.021, 0], [s * 0.0126, 0.0055, 0.001]], radius: [0.0044, 0.0048], mat: horn }),
  ...[-0.52, 0, 0.52].map((a) => limb("toe", { path: [0, 0.0075, 0.0125].map((r) => [s * 0.0126 + r * sin(a), 0.0043, 0.002 + r * cos(a)]), radius: [0.004, 0.0045, 0.004], mat: horn })),
  ball("heel", { radius: 0.0032, mat: horn }).center([s * 0.0126, 0.0034, -0.0045], loose),
], loose)
const feet = sides.map(foot)
const tuft = [ball("crown", { radius: [0.006, 0.0035, 0.005], mat: skin }).center([0.001, 0.1478, -0.001], loose)]

const mix = (a, b, k) => "#" + [1, 3, 5].map((i) => Math.round(parseInt(a.slice(i, i + 2), 16) * (1 - k) + parseInt(b.slice(i, i + 2), 16) * k).toString(16).padStart(2, "0")).join("")
const ramp = (a, b, x) => { const t = Math.min(1, Math.max(0, (x - a) / (b - a))); return t * t * (3 - 2 * t) }
const near = (p, to, r) => 1 - ramp(r * 0.35, r, hypot(Math.abs(p[0]) - to[0], p[1] - to[1], p[2] - to[2]))
const fluff = { color: "#ffdc8c", tip: "#ffeab4", fluff: 0.9, lean: 0.3, clump: 0.25, frizz: 1, vary: 0.75, taper: 0.4, shade: 0.12, wisps: 0.7, ruffle: 0.7 }
const coats = [
  fur(head, { ...fluff, name: "head down", length: 0.0075, comb: [0, -0.6, -0.8], clear: [upper, lower], seed: 4,
    long: ({ at }) => 0.36 + 0.64 * ramp(0.018, 0.05, hypot(at[0] * 0.8, at[1] - 0.0955, at[2] - 0.044)),
    mask: ({ at }) => sides.some((s) => { const q = spot(s), t = -s * 9 * rad, x = at[0] - q[0], y = at[1] - q[1]; return at[2] > 0.02 && hypot((x * cos(t) + y * sin(t)) / (0.0112 * cos(OUT * rad)), (y * cos(t) - x * sin(t)) / 0.0126) < 1 }) ? 0 : 1,
    paint({ at }) { const c = near(at, [0.0375, 0.0845, 0.03], 0.0155); return [mix(fluff.color, "#ff9c84", c), mix(fluff.tip, "#ffb09a", c)] } }),
  fur(trunk, { ...fluff, name: "body down", length: 0.0095, comb: [0, -1, -0.15], clear: feet, seed: 5, long: ({ at }) => 0.3 + 0.7 * ramp(0.018, 0.036, at[1]),
    paint({ at, to }) { const k = ramp(0.1, 0.8, to[2] - 0.3 * Math.abs(to[0])); return [mix(fluff.color, "#fff0cc", k), mix(fluff.tip, "#fff7e2", k)] } }),
  ...lids.map((lid, i) => fur(lid, { ...fluff, name: "lid down", length: 0.0027, thick: 0.36, comb: [0, -0.97, 0.24], seed: 21 + i, wisps: 0, mask: ({ at }) => (hypot(...at) > R * 1.02 ? 1 : 0) })),
  ...wings.map((w, i) => fur(w, { ...fluff, name: "wing down", length: 0.0065, comb: [0, -1, -0.4], lean: 0.5, wisps: 0.4, seed: 7 + i })),
  fur(tail, { ...fluff, name: "tail down", length: 0.009, comb: [0, 0.2, -1], lean: 0.5, seed: 9 }),
  fur(tuft, { ...fluff, name: "tuft down", length: 0.03, width: 0.00005, density: 2200, comb: [-1, 0.5, 0.1], lean: 0.35, droop: 0.85, clump: 0.06, vary: 0.45, taper: 0.8, fluff: 0.5, frizz: 0.3, wisps: 0, ruffle: 1, seed: 11 }),
]

const fixed = eyes.flatMap((e) => e.still)
export const bird = group("bird", [head, trunk, ...eyes.flatMap((e) => e.turn), ...fixed, ...lids, ...rests, ...smiles, ...brows, upper, mouth, lower, grin, ...wings, tail, ...feet, ...tuft, ...coats])
const side = (n, s, i) => {
  const m = seat(s), ride = (hold, a) => ({ on: "head", at: m, to: lifted([m[0], m[1], m[2] + 0.02], m, -a * rad), hold })
  return {
    ["wing" + n]: { on: "chest", at: [s * 0.029, 0.066, 0], to: [s * 0.0472, 0.0435, 0.0035], hold: wings[i] },
    ["leg" + n]: { on: "hips", at: [s * 0.0126, 0.022, 0] },
    ["foot" + n]: { on: "leg" + n, at: [s * 0.0126, 0.0055, 0.001], to: [s * 0.0126, 0.004, 0.0145], hold: feet[i] },
    ["eye" + n]: { on: "head", at: m, to: [m[0], m[1], m[2] + 0.015], hold: eyes[i].turn },
    ["lid" + n]: ride(lids[i], LIFT),
    ["lash" + n]: ride(rests[i], TUCK),
    ["joy" + n]: ride(smiles[i], TUCK),
    ["brow" + n]: { on: "head", at: [s * 0.0245, 0.1205, 0.028], to: [s * 0.0245, 0.1205, 0.042], hold: brows[i] },
  }
}
rig(bird, {
  hips: { at: [0, 0.034, -0.002] },
  chest: { on: "hips", at: [0, 0.047, -0.002], to: [0, 0.064, 0] },
  head: { on: "chest", at: [0, 0.0695, 0], to: [0, 0.145, 0], hold: [head, ...fixed] },
  beak: { on: "head", at: [0, 0.089, 0.036], to: [0, 0.0877, 0.0518], hold: [upper, mouth, grin] },
  jaw: { on: "head", at: [0, 0.0862, 0.037], to: [0, 0.0859, 0.0488], hold: lower },
  tuft1: { on: "head", at: [-0.002, 0.146, 0], to: [-0.004, 0.17, 0], hold: tuft },
  tail1: { on: "hips", at: [0, 0.041, -0.028], to: [0, 0.039, -0.048], hold: tail },
  ...side("L", 1, 0), ...side("R", -1, 1),
})
const many = (n, gap, at, move) => Array.from({ length: n }, (_, i) => move(at + i * gap))
const both = (bone, swing, o) => pose(bird, { [bone + "L"]: swing, [bone + "R"]: swing }, o)
const shut = (k, line, o) => { both(line, { front: TUCK * k }, o); return both("lid", { front: LIFT * k }, o) }
export const lidded = (at, amount = 1, hold = 0.03, time = 0.07) => shut(Math.min(1, amount), "lash", { at, for: time, hold })
export const blink = (at, times = 1) => many(times, 0.26, at, (t) => lidded(t))
export const gaze = (way, at, hold = true, time = 0.12) => both("eye", way, { at, for: time, hold })
export const smile = (at, hold = 0.6, amount = 1) => {
  const o = { at, for: 0.16, hold }
  if (amount > 1) shut(1, "joy", o)
  both("brow", { up: 12 }, o)
  pose(bird, { jaw: { down: 16 * Math.min(1, amount) } }, o)
}

const slim = (piece, place) => {
  livwerk.mesh.copy({ from: piece, id: "~slim", ...place })
  livwerk.shapekey.make({ id: piece, name: "soaked", target: "~slim" })
  livwerk.mesh.delete({ ids: "~slim" })
}
slim(trunk, { scale: [0.47, 1, 0.52] })
sides.forEach((s, i) => slim(wings[i], { at: [-s * 0.0205, -0.001, 0] }))
slim(tail, { scale: 0.7, at: [0, 0.012, 0.007] })

export const fluffUp = (at, long = 0.8) => { bird.shake({ at, for: long, deg: 20 }); lidded(at, 1, long - 0.12) }
export const droop = (at, long = 1.4) => {
  pose(bird, { chest: { front: 7 }, head: { front: 11 }, wingL: { right: 8 }, wingR: { left: 8 }, browL: { up: 9 }, browR: { up: 9 } }, { at, for: 0.35, hold: long - 0.35 })
  lidded(at, 0.3, long - 0.1, 0.2)
  bird.shake({ at: at + 0.4, for: long - 0.4, deg: 2.5 })
}
const sink = (down, at, time) => pose(bird, { hips: { shift: { down } }, legL: { shift: { up: down } }, legR: { shift: { up: down } } }, { at, for: time, hold: true })
const beads = [], BEADS = [[0.03, 0.0735, 0.032, 1], [-0.022, 0.0712, 0.036, 0.8], [0.049, 0.0795, 0.012, 1.15], [-0.0505, 0.0805, 0.008, 1], [0.0405, 0.0765, 0.024, 0.7], [-0.04, 0.0755, 0.026, 1.1], [0.004, 0.0708, 0.0405, 0.75], [0.0225, 0.0395, 0.004, 0.9], [-0.0225, 0.0392, 0.004, 1], [-0.012, 0.128, 0.0425, 0.9], [0.0125, 0.1265, 0.043, 0.7]]
export const shrink = (at, time = 0.5) => {
  face(bird, { soaked: 1 }, { at, for: time, hold: true })
  sink(0.0095, at, time)
  BEADS.forEach(([x, y, z, k], i) => {
    const r = 0.0021 * k, drop = lathe("drop", { profile: [[0, -r], [r * 0.75, -r * 0.7], [r, 0], [r * 0.62, r * 0.9], [r * 0.2, r * 1.9], [0, r * 2.4]], curve: true, mat: { color: "#ffffff", clear: 1, ior: 1.33, rough: 0 } }).center([x, y, z], loose)
    beads.push(attach(drop, i < 7 || i > 8 ? head : wings[i - 7]) ?? drop)
    keys(drop, { grow: [[at + time * (0.5 + 0.08 * i), 0.01], [at + time * (0.5 + 0.08 * i) + 0.5, 1]] })
  })
}
export const soak = (at, o = {}) => wet([head, trunk, tail, ...wings, ...lids, ...tuft], { at, amount: 1, soak: 0.35, ...o })
export const shakeOff = (at, long = 0.9) => {
  fluffUp(at, long)
  const pop = at + long * 0.45
  face(bird, { soaked: -0.16 }, { at: pop, for: 0.1, hold: 0.05 })
  face(bird, { soaked: 0 }, { at: pop + 0.15, for: 0.2, hold: true })
  sink(0, pop, 0.12)
  beads.splice(0).forEach((b) => keys(b, { hide: [[at + 0.08, 1]] }))
  let drops
  many(Math.round(long * 22), 0.033, at + 0.08, (t) => {
    const k = Math.round(t * 1000), a = (rand01(k) - 0.5) * 2.4, b = (rand01(k + 1) - 0.35) * 1.5, s = Math.floor((t - at) / 0.1) % 2 ? 1 : -1, big = rand01(k + 2) ** 2
    drops = splash([s * 0.052 * cos(a), 0.05 + 0.085 * rand01(k + 3), 0.045 * sin(a)], { at: t, volume: 0.0002 + 0.0012 * big, speed: 0.7 + 0.9 * rand01(k + 4), spread: 0.25 + 0.5 * rand01(k + 5), fine: 0.21, dir: { left: s * cos(a), front: sin(a), up: b }, ...(drops ? { into: drops } : { name: "drops" }) }) ?? drops
  })
}
export const chirp = (at, times = 2) => many(times, 0.24, at, (t) => pose(bird, { jaw: { down: 26 }, head: { back: 7 } }, { at: t, for: 0.08, hold: 0.04 }))
export const flap = (at, times = 3) => many(times, 0.17, at, (t) => pose(bird, { wingL: { left: 62 }, wingR: { right: 62 } }, { at: t, for: 0.07, hold: 0.02 }))
export const take = (spot, at, hang = 0) => {
  pose(bird, { jaw: { down: 15 } }, { at, for: 0.3, hold: true })
  bird.grab(spot, { at, hand: "mouth" })
  if (hang) go(spot.piece, { at: at + 0.6, for: 0.6, lean: { front: hang }, about: spot })
}
