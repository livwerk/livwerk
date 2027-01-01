import { board, box, frame, lerp, look, mm, params, rand, wood } from "livwerk"

const { width, height, shelves, fill, seed, timber } = params({
  width: { value: 0.8, min: 0.4, max: 1.6, unit: "m", note: "Overall width" },
  height: { value: 1.1, min: 0.6, max: 2.1, unit: "m", note: "Overall height" },
  shelves: { value: 3, min: 2, max: 6, step: 1, note: "Number of bays" },
  fill: { value: 0.8, min: 0, max: 1, note: "How full the shelves are" },
  seed: { value: 4, min: 1, max: 99, step: 1, note: "Another number, other books" },
  timber: { value: "#a87546", note: "Wood color" },
})
const Panel = board.define({ thick: mm(20) })
const covers = [
  look({ color: "#8c2f2b", rough: 0.7 }),
  look({ color: "#23395b", rough: 0.7 }),
  look({ color: "#2f5d50", rough: 0.7 }),
  look({ color: "#e3d5b8", rough: 0.7 }),
  look({ color: "#c9812f", rough: 0.7 }),
  look({ color: "#6b4a5e", rough: 0.7 }),
  look({ color: "#8f9a94", rough: 0.7 }),
]

const cabinet = frame("case", {
  size: [width, height, mm(260)],
  mat: wood({ color: timber }),
  left: Panel, right: Panel,
  top: Panel({ overhang: mm(10) }),
  bottom: Panel({ up: mm(50) }),
  back: Panel.derive({ thick: mm(6) }),
})
const bays = cabinet.inside.split({ along: "up", count: shelves, divider: Panel("shelf") })

let n = seed * 1000
for (const bay of bays) {
  const floor = bay.center[1] - bay.height / 2
  let x = bay.width / 2
  const end = x - bay.width * fill * lerp(0.75, 1, rand(n++))
  while (x > end + 0.05) {
    const thick = lerp(0.016, 0.042, rand(n++))
    const tall = bay.height * lerp(0.6, 0.9, rand(n++))
    const deep = lerp(0.14, 0.19, rand(n++))
    box("book", { size: [thick, tall, deep], round: 0.003 })
      .look(covers[Math.floor(rand(n++) * covers.length)])
      .at([x - thick / 2, floor, 0.02])
    x -= thick + 0.001
  }
}
