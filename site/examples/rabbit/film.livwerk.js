import { box, film, shot } from "livwerk"
import "./main.livwerk.js"

box("floor", { size: [8, 0.02, 5], mat: { color: "#93ab78", rough: 0.95 } }).center([0, -0.01, -0.5])
film({ size: [960, 540], fps: 24 })
shot(6.6, { look: [0.02, 0.48, 0], eye: [0.5, 0.66, 2.5], lens: 46, to: { look: [-0.04, 0.48, 0], eye: [0, 0.62, 2.5] }, sky: { pitch: 40, yaw: 35, intensity: 2.2 } })
