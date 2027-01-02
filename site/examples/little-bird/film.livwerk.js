import { box, film, shot } from "livwerk"
import "./main.livwerk.js"

box("table", { size: [1.6, 0.02, 1.1], mat: { color: "#a5714a", rough: 0.5, on: { noise: [3, 90], color: "#7e5233", mix: 0.45 } } }).center([0, -0.01, -0.2])
film({ size: [960, 540], fps: 24, spp: 32 })
shot(4, { look: [0, 0.092, 0], eye: [0.2, 0.125, 0.56], lens: 58, to: { eye: [0.1, 0.12, 0.57] }, sky: { pitch: 30, yaw: 48, color: [1, 0.82, 0.62], intensity: 3 } })
