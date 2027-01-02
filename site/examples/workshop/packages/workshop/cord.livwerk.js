import { group } from "livwerk"
import { DETAIL } from "./skins.js"
import { braid, tassel } from "./tassel.js"

export const part = {
  name: "Bell pull",
  provide: "furnishing.pull",
  note: "Braided cord between two points, with a tassel at the lower end. Both are single pieces",
  params: {
    from: { value: [0, 0.9, 0], note: "Upper end" },
    to: { value: [0, 0.05, 0], note: "Lower end, where the tassel begins" },
    radius: { value: 0.0032, min: 0.001, max: 0.02, unit: "m" },
    slack: { value: 0.004, min: 0, max: 0.2, unit: "m", note: "How far the middle hangs aside" },
    colors: { value: ["#b98a3c", "#c79a4a", "#b98a3c", "#6d1626"], note: "Strands of the braid" },
    tassel: { value: 0.045, min: 0.02, max: 0.2, unit: "m", note: "Length of the tassel" },
    detail: DETAIL,
    gold: { value: "#c0903f", role: "thread" },
  },
  physics: { density: 600 },
}

export default ({ from, to, radius, slack, colors, tassel: length, detail, gold }) => {
  const points = Array.from({ length: 25 }, (_, i) => { const t = i / 24; return from.map((x, k) => x + (to[k] - x) * t + (k === 0 ? slack * Math.sin(Math.PI * t) : 0)) })
  const knob = tassel({ length, width: length * 0.49, color: gold, detail })
  return group("pull", [braid(points, { radius, colors, detail }), knob.pin(to, { by: [0, 0, 0] })], { float: true, through: true, spots: { base: [0, 0, 0] } })
}
