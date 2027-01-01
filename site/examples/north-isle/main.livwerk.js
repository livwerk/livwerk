import { film, params, render, shot, world } from "livwerk"
import { barn, boathouse, church, furniture, house, lighthouse } from "./buildings.js"
import { birch, boulder, bush, fence, spruce, stones } from "./nature.js"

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

const color = (p) => {
  const patch = world.fbm(p.x, p.z, { size: 70, seed: 41, octaves: 4 }), wide = world.fbm(p.x, p.z, { size: 420, seed: 43, octaves: 3 })
  if (p.y < 1.1 + patch * 0.6) return p.y < 0.2 ? "#5d5f55" : patch > 0 ? "#a39a83" : "#8d887a"
  if (p.y > 255 + 60 * patch - p.slope) return "#e6ebf0"
  if (p.slope > 36 + 10 * patch) return patch > 0.1 ? "#6a6a67" : "#7b7a75"
  if (p.near("lane") < 1) return "#7c7157"
  if (p.y > 130 + 50 * wide) return patch > 0.12 ? "#77746a" : patch > -0.1 ? "#6d6a4b" : "#5f6044"
  if (patch > 0.28) return "#8a8350"
  return wide > 0.08 ? "#61763a" : patch > 0 ? "#6c7f3f" : "#56703a"
}

const wooded = (p) => clamp((world.fbm(p.x, p.z, { size: 380, seed: 61, octaves: 3 }) + forest - 0.5) * 6) * clamp((150 - p.y) / 50) * soft(150, 300, Math.hypot(p.x - village[0], p.z - village[1]))
const row = (from, step, count, make) => Array.from({ length: count }, (_, i) => make(from[0] + step[0] * i, from[1] + step[1] * i, i))
const [vx, vz] = village, tints = ["red", "white", "ochre"]

export const isle = world("north-isle", {
  size, cell: 128, step: 2, seed, sea: 0, deep: 30, texture: 512,
  ground: { height, color, look: { color: "#ffffff", rough: 0.97, tile: 3, on: [{ noise: 260, bump: 14, mix: 0.3, color: "#8f8f84" }, { noise: 30, bump: 4, mix: 0.3, color: "#b5b3a4" }] } },
  ways: {
    lane: [
      { path: [[vx - 620, vz - 300], [vx - 330, vz - 160], [vx - 90, vz - 30], [vx + 130, vz + 40], [vx + 330, vz - 90], [vx + 470, vz - 420], [vx + 420, vz - 800]], width: 4.2, look: { color: "#857a66", rough: 0.96 } },
      { path: [[vx + 130, vz + 40], [vx + 60, vz + 220], [vx - 120, vz + 420], [vx - 210, vz + 640]], width: 3.4, look: { color: "#857a66", rough: 0.96 } },
    ],
    stream: { type: "river", path: [[-360, -260], [-500, 120], [-330, 430], [-240, 760], [-90, 1060], [40, 1360], [90, 1760]], width: 7, depth: 1.4, look: { color: "#33504f", rough: 0.12 } },
    wall: [
      { type: "line", path: [[vx - 260, vz - 40], [vx - 130, vz + 70], [vx - 40, vz + 190]], kind: "stones", every: 2.2 },
      { type: "line", path: [[vx + 190, vz - 40], [vx + 330, vz + 60], [vx + 260, vz + 210]], kind: "fence", every: 2.4 },
    ],
  },
  kinds: {
    spruce: spruce(3), tall: spruce(8, 1.25), birch: birch(5), bush, boulder: boulder(4), slab: boulder(9, [3.6, 1.1, 2.6]), pebble: boulder(6, [0.5, 0.28, 0.42]), stones, fence, barn, boathouse, church, lighthouse,
    ...Object.fromEntries(tints.map((t) => [t, { make: () => house(t), inside: () => furniture(t) }])),
  },
  cover: {
    slabs: { kinds: ["slab", ["boulder", 2]], gap: [14, 34], scale: [0.5, 2.4], slope: [8, 55], follow: 0.6, sink: 0.25, where: (p) => 0.25 + clamp((p.y - 90) / 120) },
    spruces: { kinds: ["spruce", ["tall", 0.5]], gap: [4.5, 9], scale: [0.65, 1.35], slope: [0, 34], height: [3, 170], clear: 3, avoid: "slabs", lean: 3, sink: 0.1, where: wooded },
    birches: { kinds: "birch", gap: [7, 14], scale: [0.7, 1.2], slope: [0, 30], height: [2, 120], clear: 3, avoid: ["slabs", "spruces"], lean: 5, sink: 0.05, where: (p) => 0.55 * (1 - wooded(p)) * clamp(world.fbm(p.x, p.z, { size: 160, seed: 71 }) * 5) },
    pebbles: { kinds: "pebble", gap: [2.5, 7], scale: [0.4, 1.8], slope: [0, 50], height: [-1.5, 260], follow: 0.7, sink: 0.05, clear: 0, avoid: "slabs", where: (p) => (p.y < 2.5 ? 0.55 : p.slope > 32 ? 0.3 : 0.06) },
    bushes: { kinds: "bush", gap: [3.5, 9], scale: [0.5, 1.4], slope: [0, 42], height: [1.5, 230], clear: 1.5, avoid: ["slabs", "spruces", "birches"], where: (p) => 0.3 * clamp(0.4 + 4 * world.fbm(p.x, p.z, { size: 60, seed: 73, octaves: 2 })) },
  },
  sites: [
    ...row([vx - 150, vz - 85], [46, 18], 7, (x, z, i) => ({ kind: tints[(i * 2 + 1) % 3], at: [x, z + (i % 2) * 52], spin: i % 2 ? 180 - 20 : 20 - i * 7, pad: 8 })),
    ...row([vx - 20, vz + 170], [-38, 62], 4, (x, z, i) => ({ kind: tints[i % 3], at: [x, z], spin: 70 + i * 25, pad: 8 })),
    { kind: "church", at: [vx + 225, vz - 95], spin: -35, pad: 13 },
    { kind: "barn", at: [vx - 235, vz - 30], spin: 60, pad: 10 },
    { kind: "barn", at: [vx + 380, vz + 40], spin: -20, pad: 10 },
    { kind: "lighthouse", at: [-1130, 1130], pad: 7 },
    ...row([vx - 226, vz + 672], [26, 9], 3, (x, z, i) => ({ kind: "boathouse", at: [x, z], spin: 10 - i * 8, pad: 6, y: 1.1 })),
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
