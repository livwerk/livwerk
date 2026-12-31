import { box, group, look } from "livwerk"

export default ({ width, height }) => {
  const frame = look({ color: "#f4efe4", rough: 0.5 })
  const bar = (name, size, at) => box(name, { size, round: 0.004, mat: frame }).center(at)
  const t = 0.06
  return group("window", [
    ...[-1, 1].map((s) => bar("stile", [t, height, 0.08], [s * (width - t) / 2, 0, 0])),
    ...[-1, 1].map((s) => bar("rail", [width - 2 * t, t, 0.08], [0, s * (height - t) / 2, 0])),
    bar("mullion", [0.035, height - 2 * t, 0.05], [0, 0, 0]),
    bar("transom", [width - 2 * t, 0.035, 0.05], [0, 0, 0]),
    box("glass", { size: [width - 2 * t, height - 2 * t, 0.01], round: 0 }).look({ color: "#ffdc9f", rough: 0.1, glow: { color: "#ffc877", power: 0.9 } }).center([0, 0, -0.01]),
  ])
}
