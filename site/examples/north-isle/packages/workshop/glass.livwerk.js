import { group, lathe, mm } from "livwerk"

export const part = {
  name: "Glass of water",
  provide: "goods.glass",
  params: {
    radius: { value: 0.036, min: 0.025, max: 0.06, unit: "m" },
    height: { value: 0.105, min: 0.07, max: 0.18, unit: "m" },
    fill: { value: 0.66, min: 0, max: 0.9, note: "How full it is" },
  },
  physics: { mass: 0.35 },
}

export default ({ radius: r, height: h, fill }) => {
  const foot = r * 0.82, wall = mm(2), floor = mm(9), wide = (y) => foot + (r - foot) * (y / h)
  const cup = lathe("tumbler", { profile: [[0, 0], [foot - mm(2), 0], [foot, mm(2)], [r, h - mm(1)], [r - wall / 2, h], [r - wall, h - mm(1)], [wide(floor) - wall, floor + mm(3)], [wide(floor) - wall - mm(3), floor], [0, floor]], mat: { name: "tumbler glass", color: "#f6fbfa", clear: 1, rough: 0.01, ior: 1.5 } })
  const top = floor + (h - floor) * fill, water = fill ? [lathe("water", { profile: [[0, floor + mm(0.2)], [wide(floor) - wall - mm(3), floor + mm(0.2)], [wide(floor) - wall - mm(0.2), floor + mm(3)], [wide(top) - wall - mm(0.2), top], [0, top]], mat: { name: "water", color: "#eef8fa", clear: 1, rough: 0, ior: 1.33 } })] : []
  return group("glass", [cup, ...water])
}
