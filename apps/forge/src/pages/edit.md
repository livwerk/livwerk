<!-- join clips; fade; crossfade; finish a film -->
# Edit: join clips, sound, titles, color

These calls work in any film with shot, and in a file that only joins finished clips.

```js
import { box, caption, film, grade, melody, shot, sound, title } from "livwerk"

const cube = box("cube", { size: 0.2, mat: { color: "#c8553d", rough: 0.4 } })
film({ size: [640, 360], fps: 24 })
shot(3, { look: cube, from: { left: 30, up: 15 }, frame: "medium" })
title("Hello", { at: 0.4, for: 2, size: 0.12, place: "left", spacing: 0.04 })
caption("One cube, four notes", { at: 1, for: 1.5 })
melody("bell", "C5 E5 G5 C6:2", { at: 0.4, beat: 0.3 })
sound("whoosh", { at: 0.2, gain: 0.6 })
grade({ contrast: 1.15, warmth: 0.15, vignette: 0.3 })
```

clip("takes/01.mp4", { from: 0.5, to: 3, fade: 0.4 }) puts a finished video in place of a shot. Paths start at the working folder. fade is the crossfade from the one before.
A stopped run goes on where it was: start the same command again. Shots that did not change are not rendered again.

## sound: effects, melodies, music
<!-- sound; music; melody; noise -->

Everything is synthesized, nothing is recorded, so films carry no one else's rights.

```
sound(kind, { at, for, gain: 1, pan: -1 to 1, pitch: 1, times, every })
  tick clunk clink ring      small mechanics, glass, metal
  splash drip whoosh rustle flap cloth-like and watery noises
  boing thud chirp lamp hum  spring, landing, bird, light switched on, room tone
melody(instrument, "C4 E4 . G4:2 [C4 E4 G4]", { at, beat: 0.4, gain, pan, hold: 0.95, shift: 12 })
  bell pluck mallet pad bass pipe; . is a pause, :2 lasts two beats, [ ] is a chord, shift in semitones
  returns the second at which it ends
film({ sound: "music.mp3" })   a file of your own, mixed with the rest
```

Inside event(2, () => { … }) at counts from 2 s, as for motion.

## titles: text on screen, color
<!-- title; subtitles; grade; text on screen; color grading -->

```
title(text, { at, for, size: 0.06, place: "center" | "left" | "right" | "top" | "bottom" | [0.1, 0.4], align, color, fade, bold, spacing, leading, shadow,
  font: "fonts/YoungSerif-Regular.ttf" })   any TrueType file, path from the working folder
caption(text, { at, for })     at the bottom with a soft shadow
grade({ exposure, contrast: 1, saturation: 1, warmth: 0, tint: 0, shadows: [0, 0.01, 0.03], highlights, lift, gamma, gain, vignette, grain })
```

Sizes and places are shares of the picture. \n starts a new line. exposure is in stops; warmth and tint run from -1 to 1.
Sound, titles and color need the desktop program. The browser exports the plain picture.
