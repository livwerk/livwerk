import { air, land, params, rand, render } from "livwerk"
import { beam, keepers, lighthouse } from "./buildings.js"
import { brook, rocks, skerries } from "./stone.js"

const P = params({
  storm: { value: 0.75, min: 0, max: 1, step: 0.05, note: "From a clear day to a full storm" },
  hour: { value: 10, min: 0, max: 24, step: 0.1, note: "Time of day" },
  seed: { value: 4, min: 1, max: 99, step: 1, note: "Another headland" },
  tower: { value: 21, min: 12, max: 30, unit: "m", note: "Height of the tower" },
})
const storm = P.storm
const at = [42, 30], home = [at[0] - 2, at[1] - 18]

const isle = land("headland", {
  shape: "cliffs", size: 220, cells: 420, height: 19, seed: P.seed, erode: 0.7, rough: 0.6,
  rock: "#4f4a46", grass: "#56642f", sand: "#8d8069",
  hold: [{ at, radius: 7, blend: 9 }, { at: home, radius: 7, blend: 7 }],
})
const sky = air({
  hour: P.hour, rain: storm > 0.35 ? (storm - 0.35) / 0.65 : 0, thunder: storm > 0.8,
  clouds: storm > 0.35 ? { cover: 0.72 + 0.16 * storm, density: 1.8, base: 650, height: 1500 } : 0.35 + storm,
  haze: 1 + storm, wind: { right: 4 + 12 * storm, back: 2 },
  sea: { height: 0.7 + 3.1 * storm, length: 30 + 70 * storm, foam: 0.5 + 0.6 * storm, clarity: 5, tint: "#123c45" },
})

const floor = isle.level(...at)
lighthouse(P.tower).at([at[0], floor - 0.1, at[1]])
beam().pin([at[0], floor + P.tower - 2.5, at[1]], { by: "origin" })
keepers().at([home[0], isle.level(...home) - 0.1, home[1]], { spin: 40 })
rocks(isle, P.seed)
skerries(isle, P.seed)
brook(isle, 1.3, 2 + 3 * storm)

render("architecture", { sky, name: "lighthouse", look: [at[0] - 6, floor + 3, at[1]], eye: [at[0] + 105, 9, at[1] + 78], lens: 34, size: [1600, 900], spp: 192, exposure: 1.7 })
