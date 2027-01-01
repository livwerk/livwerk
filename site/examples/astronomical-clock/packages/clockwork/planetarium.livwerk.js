import { ball, cosd, cyl, group, lathe, mm, rod, sind, tube } from "livwerk"
import { pitch } from "./teeth.js"
import Wheel from "./wheel.livwerk.js"

export const PLANETS = [
  { name: "mercury", days: 87.97, reach: 0.042, size: 0.0042, color: "#b9a48c", driver: 95, wheel: 23 },
  { name: "venus", days: 224.7, reach: 0.058, size: 0.0062, color: "#e5c07a", driver: 73, wheel: 45 },
  { name: "earth", days: 365.25, reach: 0.076, size: 0.0068, color: "#2f6fa8", driver: 59, wheel: 59 },
  { name: "mars", days: 686.98, reach: 0.1, size: 0.0054, color: "#b6492c", driver: 41, wheel: 77 },
]

export const part = {
  name: "Planetarium",
  provide: "mechanism.planetarium",
  note: "Mercury, Venus, Earth and Mars on folding arms. One wheel pair per planet sets its year within 1 %",
  params: {
    scale: { value: 1, min: 0.3, max: 6, note: "1 is 0.2 m across" },
    unfolded: { value: 1, min: 0, max: 1, note: "0 folds the arms up around the sun" },
    start: { value: 20, min: 0, max: 360, unit: "deg", note: "Where the planets stand" },
    brass: { value: { color: "#d8a64c", metal: 1, rough: 0.22 }, role: "wheel" },
    steel: { value: { color: "#2b4a86", metal: 1, rough: 0.24 }, role: "blued" },
    sun: { value: { color: "#ffcf70", metal: 1, rough: 0.12 }, role: "sun" },
  },
  physics: { density: 8000 },
}

const FOLDED = 38

export const ratios = PLANETS.map((p) => ({ ...p, ratio: p.driver / p.wheel, error: p.driver / p.wheel / (365.25 / p.days) - 1 }))

export default ({ scale, unfolded, start, brass, steel, sun }) => {
  const flat = { up: [0, 0, -1], front: [0, 1, 0] }, m = 0.0005, gap = mm(5.2), low = mm(9), side = pitch(118, m)
  const base = lathe("gallery", { profile: [[0, 0], [mm(30), 0], [mm(33), mm(2)], [mm(33), mm(4)], [mm(29), mm(6)], [0, mm(6)]], mat: brass })
  const drive = group("sky drive", [
    rod("drive arbor", { radius: mm(1.8), height: low + gap * 4 + mm(4), mat: steel }).at([0, 0, 0]),
    ...PLANETS.map((p, i) => Wheel({ teeth: p.driver, module: m, thick: mm(1.8), bore: mm(3.6), spokes: p.driver > 50 ? 5 : 0, finish: brass })
      .named(p.name + " driver").frame({ at: [0, low + gap * i, 0], ...flat })),
  ], { spots: { axis: [0, 0, 0] } }).at([side, mm(4), 0], { by: "origin" }).hinge("axis")
  const top = low + gap * 4 + mm(8)
  const column = rod("column", { radius: mm(2), height: top + mm(44), mat: steel }).at([0, mm(4), 0])
  const star = ball("sun", { radius: mm(13), mat: sun }).center([0, top + mm(46), 0])
  const arms = PLANETS.map((p, i) => {
    const turned = start + i * 97, tier = top + mm(20) - i * mm(5.4), post = top + mm(46) - tier
    const [inner, outer, tall] = [mm(2.3 + i * 0.9), mm(2.95 + i * 0.9), tier - low - gap * i - mm(1)]
    const pipe = lathe("sleeve", { profile: [[inner, 0], [outer, 0], [outer, tall], [inner, tall], [inner, 0]], mat: i % 2 ? steel : brass }).at([0, low + gap * i + mm(4), 0], { by: "origin" })
    const wheel = Wheel({ teeth: p.wheel, module: m, thick: mm(1.8), bore: outer * 2, spokes: p.wheel > 50 ? 5 : 0, finish: brass }).named("wheel").frame({ at: [0, mm(4) + low + gap * i, 0], ...flat })
    const wide = mm(6.4 + i * 2.6), hub = lathe("hub", { profile: [[inner, 0], [wide, 0], [wide, mm(4.4)], [inner, mm(4.4)], [inner, 0]], mat: brass }).at([0, tier - mm(2.2), 0], { by: "origin" })
    const pivot = cyl("pivot", { radius: mm(1.1), height: mm(9), mat: steel }).lay("left").center([0, 0, 0])
    const beam = tube("beam", { radius: mm(1.25), path: [[0, 0, 0], [0, p.reach - mm(9), 0], [0, p.reach - mm(2.4), -mm(2.4)], [0, p.reach, -mm(9)], [0, p.reach, -post + p.size]], mat: brass })
    const globe = ball("globe", { radius: p.size, mat: { color: p.color, rough: 0.28, coat: 0.9, coat_rough: 0.08 } }).center([0, p.reach, -post])
    const rest = p.name === "earth" ? [ball("moon", { radius: mm(1.9), mat: { color: "#dcd8cc", rough: 0.5 } }).center([0, p.reach + mm(13), -post]), tube("moon wire", { radius: mm(0.4), path: [[0, p.reach, -post], [0, p.reach + mm(13), -post]], mat: steel })] : []
    const arm = group("arm", [pivot, beam, globe, ...rest], { spots: { axis: pivot.axis } })
      .pin([0, tier, mm(6.7 + i * 2.6)], { by: [0, 0, 0] }).hinge("axis", [FOLDED, 90], { value: FOLDED + (90 - FOLDED) * unfolded })
    return group(p.name, [pipe, wheel, hub, arm], { spots: { axis: [0, 0, 0] } }).pin([0, 0, 0], { by: [0, 0, 0], spin: turned }).hinge("axis")
  })
  arms.forEach((arm, i) => drive.drives(arm, -PLANETS[i].driver / PLANETS[i].wheel))
  return group("planetarium", [base, drive, column, star, ...arms]).grow(scale)
}
