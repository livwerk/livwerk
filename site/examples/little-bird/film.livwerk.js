import { box, film, shot } from "livwerk"
import { bird, blink, fluffUp } from "./main.livwerk.js"

box("table", { size: [1.6, 0.02, 1.1], mat: { color: "#a5714a", rough: 0.5, on: { noise: [3, 90], color: "#7e5233", mix: 0.45 } } }).center([0, -0.01, -0.2])
bird.tilt({ at: 0.35, to: "left", hold: 1 })
blink(0.95, 2)
fluffUp(1.9)
blink(2.85)
film({ size: [960, 540], fps: 24, spp: 32 })
shot(3.2, { look: [0, 0.086, 0], eye: [0.12, 0.12, 0.5], lens: 62, to: { eye: [0.07, 0.118, 0.47] }, sky: { pitch: 32, yaw: 48, color: [1, 0.84, 0.66], intensity: 2.6 } })
