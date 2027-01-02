import { group, livwerk, solid } from "livwerk"
import { stone } from "./skins.js"

export const part = {
  name: "Garden rock",
  provide: "garden.rock",
  note: "Flat for stepping stones, tall for groups. Origin on the ground",
  params: {
    size: { value: 0.6, min: 0.1, max: 4, unit: "m" },
    tall: { value: 0.6, min: 0.08, max: 2, note: "Height divided by size" },
    seed: { value: 1, min: 1, max: 999, step: 1 },
    moss: { value: 0.5, min: 0, max: 1 },
    color: { value: "#85837b", role: "stone" },
  },
  physics: { density: 2600, friction: 0.7 },
}

let count = 0
export default ({ size, tall, seed, moss, color }) => {
  const id = "garden-rock-" + ++count
  livwerk.stone.rock({ id, size: [size, size * tall, size * 0.78], seed, mat: stone(color, moss).mat })
  livwerk.uv.box({ id, into: "uv" })
  return group("rock", [solid("rock", id)])
}
