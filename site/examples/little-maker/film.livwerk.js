import { film, params, shot } from "livwerk"
import { SHOTS } from "./shots/index.js"

const { take, width, fps, spp } = params({
  take: { value: 1, min: 1, max: SHOTS.length, step: 1, note: "Which shot of the film to make" },
  width: { value: 960, min: 320, max: 3840, step: 320, unit: "px" },
  fps: { value: 24, min: 12, max: 60, step: 12 },
  spp: { value: 24, min: 1, max: 512, step: 1, note: "Light samples per pixel" },
})
const { secs, lead = 0, tail = 0, shutter = 0.5, play } = SHOTS[take - 1]
film({ size: [width, (width * 9) / 16], fps, spp, shutter })
const view = play(lead)
if (lead) shot(lead, { ...view, to: undefined, skip: true })
shot(secs, view)
if (tail > 0.01) shot(tail, { ...view, to: undefined, skip: true })
