import { render } from "livwerk"
import "./house.livwerk.js"

const o = { spp: 48, size: [960, 540], fog: 0 }
render("architecture", { ...o, name: "house", eye: [-5.5, 1.9, 9.5], look: [0, 2.3, 0], lens: 32, key: { left: -40, up: 36 } })
render("architecture", { ...o, name: "entry", eye: [-1.6, 1.7, 5.4], look: [-0.2, 1.7, 2], lens: 32, key: { left: -40, up: 36 } })
