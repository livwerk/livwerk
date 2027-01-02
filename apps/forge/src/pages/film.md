<!-- video; movie; camera; shots; clip; close-up; fire; smoke; slow motion -->
# Film: shots, camera moves, fire, smoke

Needs ffmpeg on the desktop. A script with shot writes an mp4 and a storyboard next to the model. Try --draft first.

```js
import { ball, box, film, go, shot } from "livwerk"

const floor = box("floor", { size: [1, 0.02, 1], mat: { color: "#b98a5a", rough: 0.6 } })
const hat = ball("hat", { radius: 0.1, mat: { color: "#c8553d", rough: 0.4 } }).on(floor)
film({ size: [640, 360], fps: 24 })
shot(1, { look: hat, from: { left: 30, up: 12 }, frame: "medium", to: { from: { left: -10, up: 12 } } })
go(hat, { at: 0.2, for: 0.5, to: { up: 0.15 } })
```

shot(seconds, view): shots follow one another.
  look     piece, list of pieces, spot or point
  from     { left: 30, up: 10 } degrees from the front, or "front", "back", "top"
  frame    "wide" "full" "medium" "close" "detail", or the share of the picture height
  to       how the view ends; only what changes; a list passes through several
  lens f focus   focal length in mm, aperture, what is sharp
  side follow shake roll fade ease   framing and motion
  skip: true   time passes unseen, to let cloth or water settle first
  sky      { pitch: 11, color: [1, 0.62, 0.32], intensity: 3 }; help film.sky
Moving things: help motion (go, keys, attach, characters, checks).
Physics options work too (help physics). Film only: fire(spot, { size }), smoke(spot, { size, color }).
With livwerk.render.set({ exposure: 0.18 }) brightness is automatic and every shot keeps close to the first one.
Sound, melodies, titles, color, joining clips: help edit.
film({ size, fps, sound: "music.mp3", hdr }) is optional. Signatures: help api film shot go.
