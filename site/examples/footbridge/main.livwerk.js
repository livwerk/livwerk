import { box, look, parabola, params, planks as decking, row, tube } from "livwerk"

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
const cableEnd = deck + towers - 0.1

for (const end of [1, -1]) {
  const pier = box("pier", { size: [1.5, deck - 0.06, width + 1.1], round: 0.03, mat: stone }).at([end * (half + 0.45), 0, 0])
  const posts = [1, -1].map((s) =>
    box("tower", { size: [0.2, towers + 0.06, 0.1], round: 0.01, mat: steel }).on(pier, { left: -end * 0.45, front: s * side }))
  tube("portal", { path: [posts[0].back.slide({ up: "72%" }), posts[1].front.slide({ up: "72%" })], radius: 0.055, mat: steel })
  for (const s of [1, -1]) {
    tube("backstay", { path: [[end * half, cableEnd, s * side], [end * (half + 1.1), deck - 0.08, s * side]], radius: 0.022, mat: cable })
  }
}
const deckLine = parabola([half, deck, 0], [-half, deck, 0], { rise: 0.35 })
decking(deckLine, { count: planks, width: side * 2 - 0.1, gap: "14%", thick: 0.05, round: 0.004, mat: timber })
for (const s of [1, -1]) {
  const line = (y, shape) => parabola([half, y, s * side], [-half, y, s * side], shape)
  const mainCable = line(cableEnd, { sag })
  const rail = (dy) => line(deck + dy, { rise: 0.35 })
  tube("cable", { path: mainCable.sample({ count: 17 }), radius: 0.03, mat: cable, through: true })
  tube("girder", { path: rail(-0.1).sample({ count: 17 }), section: [[-0.05, -0.09], [0.05, -0.09], [0.05, 0.09], [-0.05, 0.09]], mat: steel, through: true })
  tube("handrail", { path: rail(1).sample({ count: 17 }), radius: 0.02, mat: steel, through: true })
  row({ between: [mainCable, rail(-0.05)], spacing: 0.7, match: "vertical" },
    (a, i, b) => tube("hanger", { path: [a, b], radius: 0.008, mat: cable, through: true }))
}
