import { box, group, mm, rand } from "livwerk"
import { nicks, timber } from "./skins.js"

export const part = {
  name: "Stacked blocks",
  provide: "goods.blocks",
  note: "Offcuts of old timber used as a stand. Fronts are flush, the top is level at the given height",
  params: {
    width: { value: 0.078, min: 0.04, max: 0.3, unit: "m" },
    depth: { value: 0.078, min: 0.04, max: 0.3, unit: "m" },
    height: { value: 0.155, min: 0.03, max: 0.5, unit: "m" },
    woods: { value: ["oak", "walnut", "teak"], note: "Kind of wood of every block, from below" },
    shares: { value: [1.25, 0.8, 0.95], note: "Relative thickness of every block" },
    spare: { value: [0.014, 0.004, 0], note: "How much wider each block is than the top one, in meters" },
  },
}

export default ({ width, depth, height, woods, shares, spare }) => {
  const sum = shares.reduce((a, b) => a + b, 0), step = height / sum
  let low = 0
  return group("blocks", woods.map((kind, i) => {
    const tall = shares[i] * step, more = spare[i], y = low
    low += tall
    const [x, z] = [(width + more) / 2, depth / 2], worn = Array.from({ length: 5 }, (_, k) => { const r = (n) => rand(i * 71 + k * 13 + n), s = k % 2 ? 1 : -1; return [[s * x + more * 0.3 * (i % 2 ? -1 : 1), y + tall * (0.08 + 0.8 * r(1)), z], [s, 0, 1], mm(4 + 8 * r(2)), mm(1 + 0.8 * r(3))] })
    return box("block", { key: i + 1, size: [width + more, tall, depth + more], round: mm(2.2), of: kind, mat: timber(kind, "raw") }).at([more * 0.3 * (i % 2 ? -1 : 1), y, -more / 2]).subtract(...nicks(worn))
  }))
}
