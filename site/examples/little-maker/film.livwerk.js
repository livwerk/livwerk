import { film, params, shot } from "livwerk"
import { SHOTS } from "./shots/index.js"

const { take, draft } = params({
  take: { value: 1, min: 1, max: SHOTS.length, step: 1, note: "Which shot of the film to make" },
  draft: { value: true, note: "Small and quick, for timing" },
})
const { secs, lead = 0, play } = SHOTS[take - 1]
film(draft ? { size: [640, 360], fps: 12, spp: 10, shutter: 0.4 } : { size: [1920, 1080], fps: 24, spp: 48 })
const view = play(lead)
if (lead) shot(lead, { ...view, to: undefined, skip: true })
shot(secs, view)
