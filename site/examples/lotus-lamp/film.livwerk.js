import { box, film, keys, livwerk, look, shot } from "livwerk"
import "./main.livwerk.js"

const table = box("table", { size: [1.6, 0.03, 0.8], round: 0.004, mat: look({ color: "#8a5f3f", rough: 0.5, on: { noise: [3, 90], color: "#6e472c", mix: 0.45 } }) }).center([0, -0.015, 0.1])
const wall = box("wall", { size: [3, 1.8, 0.04], mat: { color: "#5d7f80", rough: 0.95 } }).center([0, 0.6, -0.42])
const book = (name, size, at, spin, color) => box(name, { size, round: 0.002, mat: { color, rough: 0.7 } }).center(at, { spin })
const lower = book("lower book", [0.2, 0.026, 0.145], [0.26, 0.013, -0.04], 12, "#7c2f2a")
const upper = book("upper book", [0.175, 0.02, 0.13], [0.255, 0.036, -0.035], -6, "#c9a05a")

const warm = [1, 0.62, 0.32]
livwerk.light.set({ name: "bulb", position: [0, 0.303, 0], radius: 0.0125, range: 1, color: warm, intensity: 0.008 })
livwerk.light.set({ name: "pool", position: [0, 0.5, 0.02], radius: 0.05, range: 3, color: warm, intensity: 0.42 })
keys("bulb", { power: [[0, 0.04], [0.8, 0.04], [2.5, 1], [5.5, 1], [6.9, 0.04]] })
keys("pool", { power: [[0, 0], [1.1, 0], [2.7, 1], [5.4, 1], [6.6, 0]] })
keys("sky", { power: [[0, 1], [0.8, 1], [2.6, 0.45], [5.4, 0.45], [7, 1]] })
keys("sun", { power: [[0, 1], [0.8, 1], [2.6, 0.2], [5.4, 0.2], [7, 1]] })
film({ size: [1280, 720], fps: 24, spp: 48 })
shot(7.8, {
  look: [0.03, 0.19, 0], eye: [0.34, 0.36, 1.0], lens: 46, f: 5.6,
  to: { look: [0.02, 0.2, 0], eye: [-0.3, 0.44, 0.84] },
  sky: { pitch: 38, yaw: -50, intensity: 1.5, color: [1, 0.9, 0.78], sky: [0.3, 0.36, 0.46], horizon: [0.34, 0.34, 0.36], ground: [0.18, 0.15, 0.13] },
})
