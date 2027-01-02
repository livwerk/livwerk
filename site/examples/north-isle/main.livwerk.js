import { cosd, film, params, render, shot, sind, world } from "livwerk"
import Birch from "@livwerk/trees/birch"
import Oak from "@livwerk/trees/oak"
import Pine from "@livwerk/trees/pine"
import { barn, boathouse, church, furniture, house, lighthouse } from "./buildings.js"
import { boulder, bush, fence, stones } from "./nature.js"
import { flowers, gravel, litter, pier, rowboat, washing, woodpile } from "./yard.js"

const { seed, forest, view } = params({
  seed: { value: 12, min: 1, max: 99, step: 1, note: "Another island" },
  forest: { value: 0.6, min: 0, max: 1, note: "How much of the lowland is wooded" },
  view: { value: "none", of: ["none", "stills", "flight"], note: "Picture or film made with --out" },
})
const size = 4096, half = size / 2
const clamp = (x) => Math.min(1, Math.max(0, x)), soft = (a, b, x) => { const t = clamp((x - a) / (b - a)); return t * t * (3 - 2 * t) }
const village = [-560, 760]

const height = (x, z) => {
  const bend = 260 * world.fbm(x, z, { size: 1100, seed, octaves: 3 })
  const shore = 1690 + 420 * world.fbm(x, z, { size: 900, seed: seed + 1, octaves: 4 })
  const inland = shore - Math.hypot(x * 1.04, z)
  const fjord = Math.abs(x - 420 + bend - z * 0.25) - 40 - 130 * soft(200, 1700, z)
  const bay = soft(-500, 500, z) > 0 ? Math.min(inland, fjord + (1 - soft(-350, 250, z)) * 900) : inland
  if (bay < 0) return Math.max(-38, bay * 0.11 - 0.4)
  const rise = soft(0, 620, bay), peaks = soft(250, 1150, bay) * soft(500, -600, z + x * 0.25)
  const rough = world.fbm(x, z, { size: 320, seed: seed + 3, octaves: 6 })
  const crest = world.ridge(x, z, { size: 950, seed: seed + 5, octaves: 6 })
  const calm = soft(420, 170, Math.hypot(x - village[0], z - village[1]))
  const land = 0.35 + Math.min(4, bay * 0.05) + rise * (24 + 62 * rough * (1 - calm * 0.85)) + peaks * (40 + 430 * crest * crest)
  return land * (1 - calm * 0.25)
}

const wooded = (p) => clamp((world.fbm(p.x, p.z, { size: 380, seed: 61, octaves: 3 }) + forest - 0.5) * 6) * clamp((150 - p.y) / 50) * soft(150, 300, Math.hypot(p.x - village[0], p.z - village[1]))
const ink = (hex) => [1, 3, 5].map((i) => (parseInt(hex.slice(i, i + 2), 16) / 255) ** 2.2), blend = (a, b, t) => a.map((v, i) => v + (b[i] - v) * t)
const tone = Object.fromEntries(Object.entries({ wet: "#4f5046", sand: "#a39a83", shingle: "#8d887a", meadow: "#61763a", light: "#6c7f3f", deep: "#56703a", straw: "#8a8350", moss: "#6d6a4b", heath: "#5f6044", gravel: "#77746a", rock: "#7b7a75", dark: "#62625f", snow: "#e9eef3", dirt: "#7c6b50", floor: "#5f5233", mud: "#584c38" }).map(([k, v]) => [k, ink(v)]))
const color = (p) => {
  const patch = world.fbm(p.x, p.z, { size: 70, seed: 41, octaves: 4 }), wide = world.fbm(p.x, p.z, { size: 420, seed: 43, octaves: 3 }), crumb = world.noise(p.x / 5, p.z / 5, 47)
  let c = blend(blend(tone.deep, tone.light, soft(-0.15, 0.2, patch)), tone.meadow, soft(0, 0.2, wide))
  c = blend(c, tone.straw, soft(0.18, 0.36, patch))
  c = blend(c, tone.floor, 0.75 * soft(0.35, 1, wooded(p)) * soft(-0.5, 0.3, crumb))
  c = blend(c, patch > 0 ? tone.moss : tone.heath, soft(105, 165, p.y + 50 * wide + 18 * crumb))
  c = blend(c, tone.gravel, soft(165, 235, p.y + 60 * patch + 18 * crumb))
  c = blend(c, blend(tone.rock, tone.dark, soft(0, 0.25, patch)), soft(29, 41, p.slope + 14 * patch + 4 * crumb))
  c = blend(c, tone.snow, soft(232, 282, p.y + 50 * patch + 14 * crumb - p.slope * 0.9))
  const shore = p.y + 0.5 * patch + 0.35 * crumb
  c = blend(c, patch > 0.05 ? tone.sand : tone.shingle, soft(2.3, 1.2, shore))
  c = blend(c, tone.wet, soft(0.55, 0.1, shore))
  c = blend(c, tone.mud, 0.9 * soft(2.6, 0.2, p.near("stream") + crumb))
  c = blend(c, tone.dirt, soft(1.5, 0, p.near("lane") + 0.8 * crumb))
  return blend(c, tone.dirt, soft(0.9, 0.1, p.near("path") + 0.5 * crumb))
}

const [vx, vz] = village, tints = ["red", "white", "ochre"]
const lanes = [
  [[vx - 620, vz - 300], [vx - 330, vz - 160], [vx - 90, vz - 30], [vx + 130, vz + 40], [vx + 330, vz - 90], [vx + 470, vz - 420], [vx + 420, vz - 800]],
  [[vx + 130, vz + 40], [vx + 60, vz + 220], [vx - 120, vz + 420], [vx - 210, vz + 640]],
]
const homes = [
  ...Array.from({ length: 7 }, (_, i) => ({ kind: tints[(i * 2 + 1) % 3], at: [vx - 150 + i * 46, vz - 85 + i * 18 + (i % 2) * 52], spin: i % 2 ? 160 : 20 - i * 7 })),
  ...Array.from({ length: 4 }, (_, i) => ({ kind: tints[i % 3], at: [vx - 20 - i * 38, vz + 170 + i * 62], spin: 70 + i * 25 })),
]
const off = ({ at, spin }, x, z) => [at[0] + x * cosd(spin) + z * sind(spin), at[1] - x * sind(spin) + z * cosd(spin)]
const nearest = ([x, z]) => lanes.flatMap((l) => l.slice(1).map((b, i) => {
  const a = l[i], [u, v] = [b[0] - a[0], b[1] - a[1]], t = clamp(((x - a[0]) * u + (z - a[1]) * v) / (u * u + v * v)), q = [a[0] + u * t, a[1] + v * t]
  return { q, far: Math.hypot(q[0] - x, q[1] - z) }
})).sort((a, b) => a.far - b.far)[0].q
const paths = homes.map((h) => { const gate = off(h, 0, 8.5), to = nearest(gate); return { path: [off(h, 0, 3.9), gate, [(gate[0] + to[0]) / 2 + 1.5, (gate[1] + to[1]) / 2 - 1.5], to], width: 1.1, shoulder: 0.8, look: { color: "#82725a", rough: 0.97 } } })
const garden = homes.filter((_, i) => i % 3 !== 1).map((h) => ({ type: "line", path: [[-3.5, 9.5], [-11, 9], [-12, -8], [0, -9.5], [12, -8], [11, 9], [3, 9.5]].map(([x, z]) => off(h, x, z)), kind: "fence", every: 2.4 }))
const yards = homes.flatMap((h, i) => [
  { kind: "woodpile", at: off(h, 5, -0.4), spin: h.spin + 90 },
  ...(i % 2 ? [] : [{ kind: "washing", at: off(h, -7.6, -3), spin: h.spin + 65 }]),
])
const sheds = Array.from({ length: 3 }, (_, i) => ({ kind: "boathouse", at: [vx - 226 + i * 26, vz + 672 + i * 9], spin: 10 - i * 8, pad: 6, y: 1.1 }))
const quay = (() => {
  const [x, z] = [vx - 252, vz + 668]
  let best = null
  for (let a = 0; a < 360; a += 10) for (let d = 4; d < (best?.d ?? 160); d += 2) if (height(x + sind(a) * d, z + cosd(a) * d) < -0.7) { best = { a, d }; break }
  if (!best) return []
  const from = { at: [x + sind(best.a) * (best.d - 9), z + cosd(best.a) * (best.d - 9)], spin: best.a }, boat = (kind, u, v, turn) => ({ kind, at: off(from, u, v), spin: best.a + turn, y: -0.16 })
  return [{ kind: "pier", ...from, y: 1 }, boat("dinghy", 2.2, 17, 4), boat("skiff", -2.3, 21, 176), boat("dinghy", 8, 31, 70), { kind: "skiff", at: off(from, 6, 3), spin: best.a + 100 }]
})()

export const isle = world("north-isle", {
  size, cell: 128, step: 2, seed, sea: 0, deep: 30, texture: 512,
  ground: { height, color, look: { color: "#ffffff", rough: 0.97, tile: 3, on: [{ noise: 260, bump: 14, mix: 0.3, color: "#8f8f84" }, { noise: 30, bump: 4, mix: 0.3, color: "#b5b3a4" }] } },
  ways: {
    lane: lanes.map((path, i) => ({ path, width: [4.2, 3.4][i], rough: 0.14, look: { color: "#857a66", rough: 0.96 } })),
    path: paths.map((p) => ({ ...p, rough: 0.22 })),
    garden,
    stream: { type: "river", path: [[-360, -260], [-500, 120], [-330, 430], [-240, 760], [-90, 1060], [40, 1360], [90, 1760]], width: 7, depth: 1.4, shoulder: 21, rough: 0.2, look: { color: "#33504f", rough: 0.12 } },
    wall: [
      { type: "line", path: [[vx - 260, vz - 40], [vx - 130, vz + 70], [vx - 40, vz + 190]], kind: "stones", every: 2.2 },
      { type: "line", path: [[vx + 190, vz - 40], [vx + 330, vz + 60], [vx + 260, vz + 210]], kind: "fence", every: 2.4 },
    ],
  },
  kinds: {
    pine: () => Pine({ seed: 3, detail: 0.2, height: 12 }), tall: () => Pine({ seed: 8, detail: 0.2, height: 17, windswept: 0.1 }), bent: () => Pine({ seed: 14, detail: 0.2, height: 9, windswept: 0.6 }),
    birch: () => Birch({ seed: 5, detail: 0.2, height: 9 }), twin: () => Birch({ seed: 6, detail: 0.2, height: 11, stems: 3 }), oak: () => Oak({ seed: 2, detail: 0.2, height: 10 }), bush, boulder: boulder(4), slab: boulder(9, [3.6, 1.1, 2.6]), pebble: boulder(6, [0.5, 0.28, 0.42]), stones, fence, woodpile, washing, pier, dinghy: rowboat("#2f5d73"), skiff: rowboat("#d8d2c2"), litter, gravel, daisies: flowers("#f1eee2", 3), bells: flowers("#7a6bb0", 9), barn, boathouse, church, lighthouse,
    ...Object.fromEntries(tints.map((t) => [t, { make: () => house(t), inside: () => furniture(t) }])),
  },
  cover: {
    slabs: { kinds: ["slab", ["boulder", 2]], gap: [14, 34], scale: [0.5, 2.4], slope: [8, 55], follow: 0.6, sink: 0.25, where: (p) => 0.25 + clamp((p.y - 90) / 120) },
    pines: { kinds: ["pine", ["tall", 0.7], ["bent", 0.35]], gap: [5, 10], scale: [0.65, 1.35], slope: [0, 34], height: [3, 170], clear: 3, avoid: "slabs", lean: 3, sink: 0.1, where: wooded },
    birches: { kinds: ["birch", ["twin", 0.5], ["oak", 0.4]], gap: [9, 18], scale: [0.7, 1.2], slope: [0, 30], height: [2, 120], clear: 3, avoid: ["slabs", "pines"], lean: 5, sink: 0.05, where: (p) => 0.55 * (1 - wooded(p)) * clamp(world.fbm(p.x, p.z, { size: 160, seed: 71 }) * 5) },
    pebbles: { kinds: "pebble", gap: [2.5, 7], scale: [0.4, 1.8], slope: [0, 50], height: [-1.5, 260], follow: 0.7, sink: 0.05, clear: 0, avoid: "slabs", where: (p) => (p.y < 2.5 ? 0.55 : p.slope > 32 ? 0.3 : 0.06) },
    bushes: { kinds: "bush", gap: [3.5, 9], scale: [0.5, 1.4], slope: [0, 42], height: [1.5, 230], clear: 1.5, avoid: ["slabs", "pines", "birches"], where: (p) => 0.3 * clamp(0.4 + 4 * world.fbm(p.x, p.z, { size: 60, seed: 73, octaves: 2 })) },
    litter: { kinds: "litter", gap: [1.8, 4], scale: [0.7, 1.3], slope: [0, 32], height: [2.5, 170], follow: 1, clear: 0.4, where: (p) => 0.75 * soft(0.3, 1, wooded(p)) },
    gravel: { kinds: "gravel", gap: [2, 5], scale: [0.7, 1.6], slope: [0, 45], height: [0.2, 400], follow: 1, clear: -1.2, where: (p) => (p.near("lane") < 2 ? 0.7 : p.near("stream") < 3 ? 0.6 : p.y < 2.2 ? 0.6 : p.y > 130 ? 0.25 : 0.02) },
    flowers: { kinds: [["daisies", 2], "bells"], gap: [2.5, 7], scale: [0.7, 1.2], slope: [0, 28], height: [3, 150], follow: 1, clear: 0.6, avoid: ["slabs", "bushes"], where: (p) => 0.7 * (1 - wooded(p)) * soft(0.1, 0.35, world.fbm(p.x, p.z, { size: 45, seed: 79, octaves: 2 })) },
  },
  sites: [
    ...homes.map((h) => ({ ...h, pad: 8 })), ...yards, ...sheds, ...quay,
    { kind: "church", at: [vx + 225, vz - 95], spin: -35, pad: 13 },
    { kind: "barn", at: [vx - 235, vz - 30], spin: 60, pad: 10 },
    { kind: "barn", at: [vx + 380, vz + 40], spin: -20, pad: 10 },
    { kind: "lighthouse", at: [-1130, 1130], pad: 7 },
  ],
  start: { eye: [vx - 330, 78, vz + 470], look: [vx + 60, 30, vz - 120] },
})

const spot = (x, up, z) => [x, isle.height(x, z) + up, z]
if (view === "stills") {
  const still = (name, eye, look, lens = 28, size = [960, 540]) => render("architecture", { name, size, spp: 48, fog: 0, lens, eye, look })
  still("village", spot(vx - 250, 30, vz + 40), spot(vx + 30, 0, vz - 110), 30, [960, 720])
  still("shore", spot(vx - 330, 40, vz + 560), spot(vx + 150, 20, vz - 300))
  still("home", spot(vx - 150, 2.6, vz - 70), spot(vx - 150, 1.9, vz - 84), 20)
}
if (view === "flight") {
  film({ size: [1280, 720], fps: 24, spp: 16 })
  shot(8, isle.tour([[-1250, 1250], [-900, 1080], [vx, vz + 130], [vx + 300, vz - 200], [0, 100]], { above: 22, ahead: 60, lens: 26 }))
}
