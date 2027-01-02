import { air, crowd, land, params, rand, render } from "livwerk"
import Anemone from "@livwerk/reef/anemone"
import Coral from "@livwerk/reef/coral"
import Rock from "@livwerk/reef/rock"
import Starfish from "@livwerk/reef/starfish"
import Urchin from "@livwerk/reef/urchin"
import Weed from "@livwerk/reef/weed"

const P = params({
  deep: { value: 17, min: 8, max: 45, unit: "m", note: "Water above the sand" },
  clear: { value: 24, min: 6, max: 45, unit: "m", note: "How far you can see" },
  fish: { value: 1600, min: 0, max: 4000, step: 100, note: "Fish in the school" },
  glow: { value: 1.5, min: 0, max: 12, note: "Anemones and sea fans shine" },
  hour: { value: 12.5, min: 6, max: 20, step: 0.1, note: "Time of day" },
  seed: { value: 3, min: 1, max: 99, step: 1, note: "Grows another reef" },
})
const { seed, glow } = P

const bed = land("seabed", {
  shape: "valley", size: 130, cells: 220, height: 15, seed: seed + 1, erode: 0.5, rough: 0.5, sea: -50,
  rock: "#6b6257", grass: "#d6c193", sand: "#dcc99c",
})
const sky = air({
  hour: P.hour, clouds: 0.25, wind: { right: 5 },
  sea: { level: P.deep, height: 0.8, clarity: P.clear, tint: "#0a5f7d", fish: P.fish, mantas: 3 },
})

const tall = (x, z) => bed.level(x, z)
const steep = (x, z) => bed.slope(x, z)
function scatter(name, kinds, many, pick) {
  const list = []
  for (let i = 0; list.length < many && i < many * 12; i++) {
    const r = (n) => rand(seed * 131 + i * 7.3 + n * 977 + name.length * 53), made = pick(r, i)
    if (made) list.push({ spin: 360 * r(8), kind: Math.floor(r(9) * kinds.length) + (Math.hypot(made.at[0], made.at[2] - 7) > 10 ? kinds.length : 0), ...made })
  }
  return crowd(name, [...kinds.map((k) => k(0.5)), ...kinds.map((k) => k(0.15))], list)
}
const near = (r, far) => { const a = r(1) * 2 * Math.PI, d = far * Math.sqrt(r(2)); return [Math.sin(a) * d, Math.cos(a) * d] }
const coral = (kind, size, color, tip, more) => (detail) => Coral({ kind, size, color, tip, seed: seed + Math.round(size * 100), detail: kind === "table" ? Math.max(detail, 0.35) : detail, ...more })

const heads = Array.from({ length: 11 }, (_, i) => { const a = i * 2.4 + seed, d = 4 + 2.6 * i; return { x: Math.sin(a) * d * 0.5, z: Math.cos(a) * d, size: 1.6 + 2.6 * rand(seed * 17 + i) } })
const rocks = [0, 1, 2].map((i) => (detail) => Rock({ size: 1, tall: [0.55, 0.8, 1.15][i], seed: seed + i * 4, detail }))
const host = heads.map((h, i) => Rock({ size: h.size, tall: [0.55, 0.8, 1.15][i % 3], seed: seed + i * 3, detail: h.z > -4 ? 1.5 : 0.5 }).at([h.x, tall(h.x, h.z) - 0.1 * h.size, h.z], { float: true, through: true }))
const stones = heads.map((h) => [h.x, h.z, h.size * 0.55])
const clear = (x, z, room = 0) => stones.every(([a, b, r]) => Math.hypot(a - x, b - z) > r + room)
scatter("boulders", rocks, 100, (r) => {
  const [x, z] = near(r, 48), scale = 0.25 + 1.6 * r(3) ** 4, low = Math.min(...[[1, 0], [-1, 0], [0, 1], [0, -1]].map(([a, b]) => tall(x + a * 0.4 * scale, z + b * 0.4 * scale)))
  stones.push([x, z, scale * 0.75])
  return { at: [x, low - 0.1 * scale, z], scale }
})

const around = (r, reach = 1) => {
  const front = heads.filter((h) => h.z > -7 && h.z < 9), from = r(5) < 0.45 ? front : heads, h = from[Math.floor(r(1) * from.length)], a = r(2) * 2 * Math.PI, d = h.size * (0.35 + reach * r(3))
  return [h.x + Math.sin(a) * d, h.z + Math.cos(a) * d]
}
scatter("corals", [
  coral("staghorn", 0.7, "#d9814a", "#fbe7c8"), coral("staghorn", 0.6, "#8d5aa0", "#e6cdf0"), coral("table", 0.9, "#7186ad", "#e3ecf8"), coral("table", 0.8, "#b08a4c", "#f4e3bd"),
  coral("brain", 0.55, "#9a8b3a", "#ded287"), coral("brain", 0.45, "#6f8a5a", "#c6d8a2"), coral("tube", 0.6, "#c9952a", "#f7dd84"), coral("staghorn", 0.65, "#c9637a", "#f9dfe2"),
], 190, (r) => { const [x, z] = around(r, 1.3); return steep(x, z) < 0.9 && { at: [x, tall(x, z) - 0.03, z], scale: 0.6 + 1.1 * r(4) } })
scatter("sea fans", [coral("fan", 1.1, "#a12c52", "#ef9ab0", { glow: glow * 0.08 }), coral("fan", 0.9, "#d4842c", "#f8cf8a", { glow: glow * 0.08 })], 40, (r) => { const [x, z] = around(r, 0.9); return { at: [x, tall(x, z) - 0.04, z], scale: 0.6 + 0.9 * r(4) } })
for (const [detail, hosts, count] of [[0.5, host.filter((_, i) => heads[i].z > -4), 35], [0.15, host.filter((_, i) => heads[i].z <= -4), 40]]) crowd("corals on rock", [coral("staghorn", 0.42, "#d9814a", "#fbe7c8"), coral("brain", 0.4, "#c9952a", "#f7dd84"), coral("brain", 0.34, "#9a8b3a", "#ded287"), coral("fan", 0.7, "#a12c52", "#ef9ab0", { glow: glow * 0.08 }), coral("table", 0.5, "#7186ad", "#e3ecf8")].map((k) => k(detail)), { on: hosts, count, scale: [0.6, 1.4], slope: [0, 40], follow: 0.9, sink: 0.1, turn: "any", seed })
scatter("anemones", [(detail) => Anemone({ size: 0.34, seed, glow, detail }), (detail) => Anemone({ size: 0.28, color: "#7ea06a", tip: "#e8e06a", seed: seed + 4, glow, detail })], 54, (r) => { const [x, z] = around(r, 1.1); return { at: [x, tall(x, z) - 0.02, z], scale: 0.7 + 0.8 * r(4) } })
scatter("kelp", [0, 1, 2].map((i) => (detail) => Weed({ size: 5 + i * 1.6, many: 3, seed: seed + i, detail })), 90, (r) => { const [x, z] = near(r, 56); return Math.hypot(x, z) > 9 && clear(x, z, 0.2) && Math.sin(x * 0.13 + seed) + Math.sin(z * 0.11) > 0.35 && { at: [x, tall(x, z) - 0.05, z], scale: Math.min(0.6 + 0.7 * r(4), (P.deep - tall(x, z)) / 9) } })
scatter("eelgrass", [0, 1].map((i) => (detail) => Weed({ kind: "grass", size: 0.7, many: 5, color: i ? "#6d9440" : "#4f7a3c", seed: seed + 20 + i, detail })), 320, (r) => { const [x, z] = near(r, 30); return Math.sin(x * 0.5 + 2) + Math.sin(z * 0.43 + seed) > 0.5 && steep(x, z) < 0.5 && clear(x, z) && { at: [x, tall(x, z) - 0.05, z], scale: 0.5 + 0.9 * r(4) } })
scatter("starfish", [(detail) => Starfish({ seed, size: 0.26, detail }), (detail) => Starfish({ seed: seed + 3, size: 0.18, color: "#45589a", dots: "#d9def5", detail }), (detail) => Urchin({ seed, size: 0.2, detail })], 60, (r) => { const [x, z] = around(r, 1.8); return steep(x, z) < 0.35 && clear(x, z) && { at: [x, tall(x, z), z], scale: 0.8 + 0.6 * r(4) } })

const floor = tall(0, 13)
render("architecture", { sky, name: "deep-sea", eye: [2, floor + 2.4, 13], look: [-1, floor + 2.6, 0], lens: 24, size: [1600, 900], spp: 192 })
