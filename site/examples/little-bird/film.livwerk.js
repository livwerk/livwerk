import { box, film, livwerk, shot } from "livwerk"
import { bird, blink, gaze, shakeOff, shrink, smile, soak } from "./main.livwerk.js"

box("table", { size: [3, 0.02, 3], mat: { color: "#7a4c2c", rough: 0.55 } }).center([0, -0.01, 0])
livwerk.light.set({ name: "fill", yaw: -25, pitch: 30, color: [1, 0.84, 0.62], intensity: 0.75, size: 30 })
bird.tilt({ at: 0.3, to: "left", for: 0.3, hold: 0.7 })
gaze({ up: 5, right: 5 }, 0.3, 0.9)
blink(1.1)
soak(1.6, { until: 4, dry: 0.5 })
shrink(1.7, 0.45)
gaze({ down: 7, right: 2 }, 2.5, 0.8)
blink(2.9, 2)
shakeOff(3.7, 0.9)
smile(4.9, 0.9, 2)
film({ size: [960, 720], fps: 24, spp: 32 })
shot(6, { look: [0, 0.083, 0], eye: [0.12, 0.1, 0.75], lens: 85, f: 5, sky: { pitch: 24, yaw: 138, color: [1, 0.78, 0.5], intensity: 2.6, size: 4, sky: [0.3, 0.24, 0.19], horizon: [0.36, 0.25, 0.17], ground: [0.2, 0.12, 0.07], back: [[0.05, 0.03, 0.02], [0.16, 0.085, 0.045]] } })
