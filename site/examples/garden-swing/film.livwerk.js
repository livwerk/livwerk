import { film, go, shot, wind } from "livwerk"
import { lamp, swinging } from "./main.livwerk.js"

wind({ right: 1.2, back: 0.6 }, 0.6)
go(swinging, { at: 0.4, fall: true, push: { front: 3.1 } })
go(lamp, { at: 0.2, fall: true, push: { front: 0.5, left: 0.25 }, spin: 25 })
film({ size: [1280, 720], fps: 24, spp: 48 })
const sky = { pitch: 21, yaw: -62, intensity: 3.1, color: [1, 0.78, 0.52], sky: [0.34, 0.46, 0.66], horizon: [0.78, 0.64, 0.5], ground: [0.16, 0.18, 0.1] }
shot(4.6, { look: [-0.05, 1.02, 0], eye: [1.9, 1.5, 3.9], lens: 40, f: 8, sky, to: { look: [0, 1.05, 0], eye: [-0.9, 1.25, 4.1] } })
shot(3, { look: [0.55, 1.62, 0], eye: [1.45, 1.5, 1.35], lens: 52, f: 2.8, sky, to: { eye: [1.05, 1.62, 1.55] } })
