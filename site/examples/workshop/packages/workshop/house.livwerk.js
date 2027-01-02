import { assemble, box, cosd, group, look, mm, rand, sind, tand } from "livwerk"
import Door from "./door.livwerk.js"
import Lantern from "./lantern.livwerk.js"
import { boxes } from "./merge.js"
import { paint } from "./skins.js"
import Window from "./window.livwerk.js"

export const part = {
  name: "Seaside house",
  provide: "building.house",
  note: "Stone base, boarded walls, shingle roof, a door between two windows. Origin in the middle of the ground floor, the door faces forward",
  params: {
    width: { value: 6.2, min: 4.6, max: 10, unit: "m" },
    depth: { value: 4.4, min: 3.4, max: 7, unit: "m" },
    eaves: { value: 2.6, min: 2.4, max: 3.6, unit: "m", note: "Height of the walls" },
    pitch: { value: 42, min: 25, max: 55, unit: "deg" },
    base: { value: 0.35, min: 0.15, max: 1.2, unit: "m", note: "Stone base, deeper on a slope" },
    chimney: { value: true },
    lit: { value: 0, min: 0, max: 6, note: "Light behind the windows" },
    walls: { value: "#b9c4bd", role: "paint" },
    roof: { value: "#6b5a4a", role: "roof" },
    trim: { value: "#f0eadb", role: "trim" },
  },
  slots: { window: { type: "opening.window" }, door: { type: "opening.door" }, lantern: { type: "lighting.lantern" } },
  goals: { ridge: { by: "pitch", note: "Height of the ridge above the ground" } },
  physics: { density: 900 },
}

export default ({ width, depth, eaves, pitch, base, chimney, lit, walls, roof, trim }, { window: Win = Window, door: Entry = Door, lantern: Lamp = Lantern }) => {
  const t = 0.2, stone = look({ name: "base stone", color: "#8d877c", rough: 0.92, on: { grid: [430, 190], shift: 0.5, gap: 16, color: "#6d685f", bump: 7 } }), clad = paint(walls, 0), white = paint(trim, 0)
  const plinth = box("base", { size: [width + 0.12, base, depth + 0.12], round: mm(15), mat: stone }).at([0, 0, 0])
  const shell = box("walls", { size: [width, eaves, depth], round: 0, mat: clad }).on(plinth), front = depth / 2
  const win = [1.1, 1.2], entry = [1, 2.08], bay = (width / 2 + 0.5) / 2 + 0.05, sill = 0.95
  const hole = (name, [w, h], x, y, z, across) => box(name, { size: across ? [t * 4, h, w] : [w, h, t * 4], round: 0 }).center([x, base + y + h / 2, z])
  const ends = [1, -1]
  shell.subtract(
    box("room", { size: [width - 2 * t, eaves - 0.1, depth - 2 * t], round: 0 }).at([0, base + 0.02, 0]), hole("doorway", entry, 0, 0.02, front),
    ...ends.map((s) => hole("window hole", win, s * bay, sill, front)), ...ends.map((s) => hole("rear hole", win, s * bay, sill, -front)), ...ends.map((s) => hole("side hole", win, (s * width) / 2, sill, 0, true)),
  )
  const step = 0.145, lap = [], wall = (s, side) => (side ? [s * (width / 2 + mm(7)), 90] : [s * (front + mm(7)), 0]), cuts = { front: [[0, entry[0], 0, entry[1] + 0.02], [bay, win[0], sill, sill + win[1]], [-bay, win[0], sill, sill + win[1]]], back: [[bay, win[0], sill, sill + win[1]], [-bay, win[0], sill, sill + win[1]]], side: [[0, win[0], sill, sill + win[1]]] }
  const rows = Math.floor(eaves / step)
  for (const side of [false, true]) for (const s of ends) {
    const [off] = wall(s, side), long = (side ? depth : width) + mm(28), holes = side ? cuts.side : s > 0 ? cuts.front : cuts.back
    for (let i = 0; i < rows; i++) {
      const y = i * (eaves / rows), hit = holes.filter(([, , a, b]) => y + eaves / rows > a + mm(5) && y < b - mm(5)).sort((a, b) => a[0] - b[0]), joint = long * (i % 2 ? 0.17 : -0.21), stops = [-long / 2, ...(hit.length ? hit.flatMap(([x, w]) => [x - w / 2, x + w / 2]) : [joint, joint]), long / 2]
      for (let k = 0; k < stops.length; k += 2) {
        const [a, b] = [stops[k], stops[k + 1]], size = [b - a, eaves / rows, mm(18)], n = side ? [s, 0, 0] : [0, 0, s], up = [-n[0] * sind(4), cosd(4), -n[2] * sind(4)], out = [n[0] * cosd(4), sind(4), n[2] * cosd(4)], along = [up[1] * out[2] - up[2] * out[1], up[2] * out[0] - up[0] * out[2], up[0] * out[1] - up[1] * out[0]], mid = (a + b) / 2, high = base + y + eaves / rows / 2
        lap.push({ at: side ? [off, high, mid] : [mid, high, off], size, axes: [along, up, out] })
      }
    }
  }
  const posts = ends.flatMap((x) => ends.map((z) => box("corner", { size: [mm(110), eaves, mm(110)], round: mm(6), mat: white }).at([x * (width / 2 - mm(20)), base, z * (front - mm(20))])))
  const casing = (x, z, w, h, y, spin) => group("casing", [...ends.map((s) => box("upright", { size: [mm(95), h + mm(95), mm(34)], round: mm(5), mat: white }).center([s * (w / 2 + mm(40)), h / 2 + mm(48), 0])), box("lintel", { size: [w + mm(230), mm(110), mm(44)], round: mm(5), mat: white }).center([0, h + mm(52), mm(4)])]).pin([x, base + y, z], { by: [0, 0, 0], spin })
  const out = mm(30), glow = (x, z, across) => (lit ? [box("lamplight", { size: across ? [mm(10), win[1], win[0]] : [win[0], win[1], mm(10)], round: 0, mat: { color: "#ffdca8", rough: 1, glow: { color: "#ffc27a", power: lit } } }).center([x, base + sill + win[1] / 2, z])] : [])
  const places = [...ends.map((s) => [s * bay, front, 0]), ...ends.map((s) => [s * bay, -front, 180]), ...ends.map((s) => [(s * width) / 2, 0, s * 90])]
  const wins = places.flatMap(([x, z, spin], i) => {
    const [dx, dz] = [Math.round(sind(spin)), Math.round(cosd(spin))], n = (d) => [x + dx * d, z + dz * d], [px, pz] = n(-mm(40)), [cx, cz] = n(out), [gx, gz] = n(-t - mm(3))
    return [Win({ width: win[0], height: win[1], color: trim }).named("window " + (i + 1)).pin([px, base + sill, pz], { by: [0, 0, 0], spin }), casing(cx, cz, ...win, sill, spin), ...glow(gx, gz, Math.abs(dx) > 0)]
  })
  const door = Entry({ width: entry[0], height: entry[1] }).named("door").pin([0, base + 0.02, front - mm(50)], { by: [0, 0, 0] })
  const lamp = Lamp({}).named("lantern").pin([-entry[0] / 2 - 0.27, base + 1.95, front + mm(22)], { by: [0, 0, 0] })
  const flight = Math.max(1, Math.round(base / 0.17)), stairs = Array.from({ length: flight }, (_, i) => box("step", { key: i + 1, size: [1.5, (base * (i + 1)) / flight - mm(10), 0.3], round: mm(12), mat: stone }).at([0, 0, front + 0.06 + 0.3 * (flight - i - 0.5)]))

  const over = 0.38, verge = 0.28, thick = mm(60), slope = (front + over) / cosd(pitch), ridge = base + eaves + tand(pitch) * front, long = width + 2 * verge
  const deck = assemble("roofing", [shell], [{ roof: shell, pitch, eave: over, verge, thick, along: "left", mat: white, gable: clad, wall: t }])
  const shingle = [1, 2, 3].map((k) => look({ name: "shingle " + k, color: roof, rough: 0.9, on: [{ noise: [14, 160], color: k === 2 ? "#8b7763" : "#4d4137", mix: 0.3 + 0.12 * k, bump: 1 }] }))
  const course = 0.19, count = Math.ceil(slope / course), across = Math.floor(long / 0.17), lay = []
  for (const z of ends) for (let i = 0; i < count; i++) for (let k = 0; k < across + (i % 2); k++) {
    const x = Math.max(-long / 2 + 0.085, Math.min(long / 2 - 0.085, (k - (across + (i % 2) - 1) / 2) * (long / across))), down = Math.min(slope + mm(20), (i + 1) * course + mm(14) * (rand(i * 57 + k * 3 + z) - 0.5)) - 0.135, lift = thick + mm(13)
    lay.push({ at: [x, ridge - sind(pitch) * down + cosd(pitch) * lift, z * (cosd(pitch) * down + sind(pitch) * lift)], size: [0.166, mm(16), 0.27], axes: [[1, 0, 0], [0, cosd(pitch - 3.4), z * sind(pitch - 3.4)], [0, -z * sind(pitch - 3.4), cosd(pitch - 3.4)]], kind: Math.floor(3 * rand(i * 37 + k * 11 + z * 5)) })
  }
  const cover = shingle.map((skin, k) => boxes("shingles " + (k + 1), lay.filter((s) => s.kind === k), skin)), cap = ends.map((z) => box("ridge board", { size: [long + mm(20), mm(22), 0.15], round: mm(4), mat: white }).pin([0, ridge + (thick + mm(34)) / cosd(pitch), 0], { by: [0, 0, z * mm(-66)], lean: { [z > 0 ? "front" : "back"]: pitch } }))
  const stack = chimney ? [box("chimney", { size: [0.56, 1.5, 0.5], round: mm(10), mat: stone }).at([-width * 0.3, ridge - 0.85, -0.3], { float: true }), box("chimney cap", { size: [0.68, mm(70), 0.62], round: mm(12), mat: stone }).at([-width * 0.3, ridge + 0.64, -0.3], { float: true })] : []
  return group("house", [plinth, deck, boxes("cladding", lap, clad), ...posts, ...wins, door, lamp, ...stairs, ...cover, ...cap, ...stack]).measure("ridge", ridge)
}
