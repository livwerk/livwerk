import { atan2d, box, look, params, tube } from "livwerk"

const { span, sag, towers, planks, width, paint } = params({
  span: { value: 14, min: 8, max: 24, unit: "m", note: "Distance between the towers" },
  sag: { value: 1.7, min: 0.8, max: 2.3, unit: "m", note: "How far the cable hangs" },
  towers: { value: 2.9, min: 2.7, max: 4.5, unit: "m", note: "Tower height above the deck" },
  planks: { value: 56, min: 24, max: 90, step: 1, note: "Number of planks" },
  width: { value: 1.5, min: 1.1, max: 2.4, unit: "m", note: "Deck width" },
  paint: { value: "#b5452f", note: "Steel color" },
})
const steel = look({ color: paint, rough: 0.45, coat: 0.2 })
const cable = look({ color: "#3b4145", metal: 0.7, rough: 0.4 })
const timber = look({ color: "#b98d5f", rough: 0.75, each: { color: 0.09 } })
const stone = look({ color: "#a7a196", rough: 0.9, on: { noise: 180, color: "#878177", mix: 0.5 } })

const deck = 1.2, half = span / 2, side = width / 2 + 0.12
const camber = (x) => deck + 0.35 * (1 - (x / half) ** 2)
const hang = (x) => deck + towers - 0.1 - sag * (1 - (x / half) ** 2)
const along = (n, fn) => Array.from({ length: n }, (_, i) => fn(half - (span * (i + 0.5)) / n))

for (const end of [1, -1]) {
  const pier = box("pier", { size: [1.5, deck - 0.06, width + 1.1], round: 0.03, mat: stone }).at([end * (half + 0.45), 0, 0])
  const posts = [1, -1].map((s) =>
    box("tower", { size: [0.2, towers + 0.06, 0.1], round: 0.01, mat: steel }).on(pier, { left: -end * 0.45, front: s * side }))
  tube("portal", { path: [posts[0].back.slide({ up: "72%" }), posts[1].front.slide({ up: "72%" })], radius: 0.055, mat: steel })
  for (const s of [1, -1]) {
    tube("backstay", { path: [[end * half, hang(half), s * side], [end * (half + 1.1), deck - 0.08, s * side]], radius: 0.022, mat: cable })
  }
}
along(planks, (x) => box("plank", { size: [(span / planks) * 0.86, 0.05, side * 2 - 0.1], round: 0.004, mat: timber })
  .center([x, camber(x) - 0.025, 0], { lean: { left: atan2d(0.7 * x / half, half) } }))
for (const s of [1, -1]) {
  const curve = (f) => Array.from({ length: 17 }, (_, i) => half - (span * i) / 16).map((x) => [x, f(x), s * side])
  tube("cable", { path: curve(hang), radius: 0.03, mat: cable, through: true })
  tube("girder", { path: curve((x) => camber(x) - 0.1), section: [[-0.05, -0.09], [0.05, -0.09], [0.05, 0.09], [-0.05, 0.09]], mat: steel, through: true })
  tube("handrail", { path: curve((x) => camber(x) + 1), radius: 0.02, mat: steel, through: true })
  along(Math.round(span / 0.7), (x) => tube("hanger", { path: [[x, hang(x), s * side], [x, camber(x) - 0.05, s * side]], radius: 0.008, mat: cable, through: true }))
}
