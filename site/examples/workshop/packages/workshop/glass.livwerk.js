import { group, lathe, mm } from "livwerk"

export const part = {
  name: "Glass of water",
  provide: "goods.glass",
  params: {
    radius: { value: 0.036, min: 0.025, max: 0.06, unit: "m" },
    height: { value: 0.105, min: 0.07, max: 0.18, unit: "m" },
    base: { value: 0.014, min: 0.004, max: 0.03, unit: "m", note: "Thickness of the bottom" },
    fill: { value: 0.66, min: 0, max: 0.9, note: "How full it is" },
  },
}

export default ({ radius: r, height: h, base, fill }) => {
  const foot = r * 0.82, wall = mm(2), wide = (y) => foot + (r - foot) * (y / h), inner = (y) => wide(y) - wall - mm(1.6) * Math.max(0, 1 - (y - base) / (h * 0.5))
  const bowl = [[0, base], [foot * 0.45, base + mm(0.5)], [inner(base) - mm(4), base + mm(1.6)], [inner(base) - mm(1), base + mm(4)], [inner(base + mm(9)), base + mm(9)]], top = base + (h - base) * fill
  const cup = lathe("tumbler", { segs: 72, of: { like: "glass", breaks: 6 }, profile: [[0, mm(0.8)], [foot * 0.6, mm(0.8)], [foot - mm(4), 0], [foot - mm(1.6), 0], [foot, mm(1.8)], [wide(h * 0.5), h * 0.5], [r, h - mm(1)], [r - wall / 2, h], [r - wall, h - mm(1)], [inner(h * 0.5), h * 0.5], ...bowl.toReversed()], mat: { name: "tumbler glass", color: "#f6fbfa", clear: 1, rough: 0.01, ior: 1.5 } })
  const water = fill ? [lathe("water", { segs: 72, profile: [...bowl.map(([x, y], i) => [Math.max(0, x - (i && mm(0.2))), y + mm(0.2)]), [inner(top) - mm(0.2), top], [0, top]], mat: { name: "water", color: "#eef8fa", clear: 1, rough: 0, ior: 1.33 } })] : []
  return group("glass", [cup, ...water])
}
