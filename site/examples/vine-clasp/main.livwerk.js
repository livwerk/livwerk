import { clamp, crowd, group, loft, look, params, solid } from "livwerk"
import { clasp } from "./clasp.js"
import { CURB, SNAKE, curbLink, snakeSegment } from "./chains.js"
import { flip, oval } from "./form.js"

const { metal, stone, stoneSize, accent, leaves, curl, diamonds, chains, fine: detail } = params({
  metal: { value: "yellow", of: ["yellow", "rose", "white"], note: "Gold alloy" },
  stone: { value: "#f6c98a", note: "Center stone" },
  stoneSize: { value: 3.2, min: 2.4, max: 3.8, unit: "mm", note: "Center stone radius" },
  accent: { value: "#2f56ad", note: "Side stones" },
  leaves: { value: 16, min: 4, max: 16, step: 1, note: "Number of leaves" },
  curl: { value: 1, min: 0, max: 1.6, note: "How much the leaves curl" },
  diamonds: { value: true, note: "Pavé on the vine and leaves" },
  chains: { value: true, note: "Belt chains" },
  fine: { value: 1, min: 1, max: 3, step: 1, note: "Mesh detail" },
})
const fine = clamp(Math.round(detail), 1, 3)
const alloys = { yellow: ["#fdc561", "#fdc66d"], rose: ["#f3ab8b", "#f3b096"], white: ["#dfdedb", "#d8d7d4"] }
const polish = look({ color: alloys[metal][0], metal: 1, rough: 0.1 })
const satin = look({ color: alloys[metal][1], metal: 1, rough: 0.28 })
const gem = (color) => look({ color, clear: 1, ior: 2.42, rough: 0 })
const diamond = gem("#fffaf2")

const waist = oval(48, 30, 0.03)
const piece = (name, m, mat, crease, place) => solid(name, flip(m, place), { mat, crease, float: true, through: true })

loft("display", { sections: [[0, 1], [0.001, 0], [0.059, 0], [0.06, 1]].map(([y, inset]) =>
  ({ at: [0, y, 0], facing: [0, 1, 0], section: waist.section(inset) })), up: [0, 0, -1], caps: true, curve: false })
  .look({ color: "#151417", metal: 1, rough: 0.55 })

const worn = ([x, y, z]) => waist.at(x, y, z).at
const parts = clasp({ leaves, curl, stoneSize, diamonds, fine })
group("clasp", [
  piece("vine", parts.gold, polish, 80, worn),
  piece("center stone", parts.stone, gem(stone), 3, worn),
  piece("side stones", parts.accents, gem(accent), 3, worn),
  ...(leaves ? [piece("leaves", parts.satin, satin, 60, worn)] : []),
  ...(diamonds ? [piece("diamonds", parts.gems, diamond, 3, worn)] : []),
])

const along = (from, step) => {
  const count = Math.round((waist.half - from) / step), pitch = (waist.half - from) / count
  return [1, -1].flatMap((side) => Array.from({ length: count }, (_, i) => ({ s: side * (from + pitch * (i + 0.5)), i })))
}
if (chains) {
  crowd("curb chain", piece("curb link", curbLink(fine), polish, 60), along(21.4, CURB.pitch).map(({ s }) => waist.at(s, 0, 1.05)))
  const plain = piece("snake segment", snakeSegment(fine, false).gold, polish, 70)
  const { gold, gems } = snakeSegment(fine, true)
  const set = group("station", [piece("snake", gold, polish, 70), piece("diamond", gems, diamond, 3)])
  crowd("snake chains", [plain, set], [5, -5].flatMap((y) =>
    along(21, SNAKE.long).map(({ s, i }) => ({ ...waist.at(s, y, 0.85), kind: i % 3 === 1 ? 1 : 0 }))))
}
