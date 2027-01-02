import { plate } from "livwerk"

export const flat = (name, line, y, { holes, key, ...o }) => {
  const turn = (l) => l.map(([x, z]) => [x, -z])
  return plate(name, { key, outline: turn(line), ...(holes && { holes: holes.map(turn) }), ...o, float: true, through: true }).frame({ at: [0, y - o.depth / 2, 0], up: [0, 0, -1], front: [0, 1, 0] })
}
