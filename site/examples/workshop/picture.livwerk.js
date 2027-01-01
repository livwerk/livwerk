import { render } from "livwerk"
import "./studio.livwerk.js"

const o = { spp: 48, size: [960, 540], fog: 0 }
render("architecture", { ...o, name: "room", eye: [-1.5, 1.7, 4.4], look: [0.45, 1.25, -1], lens: 28 })
render("architecture", { ...o, name: "bench", eye: [0.35, 1.5, 0.75], look: [1.15, 1.2, -1.5], lens: 32 })
