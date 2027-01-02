import { air, budget, crowd, group, land, params, rand, render } from "livwerk"
import Birch from "@livwerk/trees/birch"
import Oak from "@livwerk/trees/oak"
import { butterfly, flight, resting } from "./life.js"
import { shell } from "./frame.js"
import { corner, floor, plants, pond } from "./garden.js"

const { mood } = params({ mood: { value: "day", of: ["day", "dusk", "rain"], note: "Morning sun, lantern light or a downpour" } })
const sky = air({ inside: { at: [0, 0, 0], size: [8.3, 6, 13.3] }, ...{
  day: { hour: 9.5, clouds: 0.3, haze: 1.8, fog: { density: 0.018, height: 8 }, wind: { right: 2 } },
  dusk: { hour: 18.5, clouds: 0.42, haze: 2, fog: { density: 0.011, height: 7 }, wind: { right: 1 } },
  rain: { hour: 14, rain: 0.8, haze: 1.6, fog: { density: 0.008, height: 12 }, wind: { right: 4 } },
}[mood] })
const meadow = land("meadow", { shape: "hills", size: 130, cells: 200, height: 5, seed: 6, erode: 0.2, grass: "#5d7537", hold: [{ at: [0, 0], radius: 13, y: -0.06, blend: 16 }] })
const { pieces, doors } = shell({ open: mood === "rain" ? 0 : 0.35 })
group("greenhouse", [...pieces, ...doors, ...floor(), ...pond(), ...plants(), ...corner({ day: 0, dusk: 7, rain: 2.5 }[mood])])
const SECS = 12, blue = ["#3f7fc4", "#7fb2dd", "#1d2433"], orange = ["#d9792b", "#eab65c", "#2b1a14"], white = ["#f1efdf", "#dfe3bd", "#6b6a5a"]
for (const [i, [colors, home, wide, tall]] of [[blue, [0.2, 1.9, -0.6], [1.5, 2.1], 0.45], [orange, [-1.8, 1.5, 2.4], [0.9, 1.3], 0.35], [white, [1.9, 1.7, 0.6], [0.8, 1.9], 0.4], [blue, [-1.2, 2.5, -3], [1.3, 1.1], 0.5]].entries()) flight(butterfly("butterfly " + (i + 1), colors, 0.055 - 0.004 * i), { home, wide, tall, secs: SECS, seed: i + 2 })
resting(butterfly("resting butterfly", orange, 0.05), [0.07, 0.752, -5.06], 200, SECS)
const wood = [Oak({ seed: 2, detail: 0.2, height: 10 }), Birch({ seed: 5, detail: 0.2, height: 9 }), Oak({ seed: 7, detail: 0.2, height: 8 })]
crowd("wood", wood, Array.from({ length: 26 }, (_, i) => { const a = 2 * Math.PI * (i + 0.6 * rand(i)) / 26, far = 21 + 24 * rand(i + 50), [x, z] = [far * Math.sin(a), far * Math.cos(a)]; return { at: [x, meadow.level(x, z) - 0.1, z], spin: 360 * rand(i + 90), scale: 0.8 + 0.5 * rand(i + 130), kind: i % 3 } }).filter(({ at }) => Math.abs(at[0]) > 9 || at[2] < 0))
budget({ file: "30MB" })
const see = (name, eye, at, lens) => render("architecture", { sky, name, size: [960, 600], spp: 48, exposure: { day: 1, dusk: 2.6, rain: 1.8 }[mood], eye, look: at, lens })
see("outside", [9, 1.9, 13.5], [0, 2.4, 0], 26)
see("inside", [0.35, 1.6, 5.9], [0, 1.9, -2], 18)
see("table", [-1.5, 1.45, -3.1], [0.5, 0.75, -5.6], 28)
