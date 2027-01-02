<!-- air; weather; sun; clouds; fog; mist; outside light; sunset; night; stars -->
# Sky: sun, clouds, haze, wind and sea from one description

air(options) describes the weather once. Pictures and films light the scene with it, and the exported GLB carries it, so the realtime view in the Playground shows the same sun, clouds, fog, wind and waves.

```js
import { air, box, render } from "livwerk"

const sky = air({ sun: { left: 40, up: 28 }, clouds: 0.45, wind: { right: 5 } })
const hut = box("hut", { size: [3, 2.4, 4], mat: { color: "#e6dfd2", rough: 0.9 } })
render("architecture", { sky, look: hut, from: { left: 30, up: 6 } })
```

Night: air({ night: true }), with moon and stars. Evening: air({ sun: { left: 60, up: 6 } }).
In a film: shot(4, { sky, look: hut }). sky(false) keeps the light and hides the sky behind the scene. Do not combine sky with key: the sun is the key light.

## options: what each one does
<!-- rain; storm; thunder; time of day; snow -->

sun     direction like { left: 40, up: 28 } in degrees, or behind the scene, { back: 50, left: 35, up: 7 }; power, default 5; tint
haze    1 is clean air, 4 is a hazy summer day
clouds  cover from 0 to 1, or { cover, base, height, size, density, fray, veil, seed }; base and height in meters, veil is high thin cloud
fog     thickness per meter at the ground, 0.02 is a light mist, or { density, base, height }; height is how fast it thins upward
wind    { right: 5 } in meters per second. Clouds, grass, smoke and waves follow it; wind() sets the same value
ground  how much light the ground returns, 0 to 1
night   true: moon, stars and few clouds. sun then moves the moon
hour    time of day, 0 to 24: sets the sun for you. day: 240 lets a whole day pass in that many seconds in the realtime view
rain    0 to 1: heavy clouds, haze and a weaker sun; the realtime view adds falling rain and wet surfaces. thunder: true adds lightning
inside  the box of a building, { at: [x, y, z] in the middle of its floor, size: [width, height, depth] }: no rain falls there, and light bounces between its walls in the realtime view
stars, ozone  fine tuning

A low sun turns warm by itself: up: 6 is a sunset.

Pictures and films use sun, haze, clouds, ground and stars. Fog and moving clouds show in the realtime view only.

## sea: an endless water surface with waves
<!-- sea; ocean; deep sea; underwater; waves; coral reef; beach -->

air({ sea: true }) puts water at height 0 and returns waves that fit the wind. Settings: sea: { level: -2, height: 0.8, length: 30, chop, foam, tint, clarity, seed }.
height   from trough to crest in meters, default from the wind
length   longest wave in meters
clarity  how many meters you can see into the water: 0.5 murky, 6 a clear coast, 25 a tropical reef
fish, mantas  how many swim between the seabed and the surface, in the realtime view
The model holds a still surface named "sea". The realtime view replaces it with moving water of the same height, length and direction, with foam, light patterns on the seabed and an underwater view when the camera dives. render() and films do the same, with breakers and spray where rock meets the water; without a graphics card the sea still moves but has no light shafts.
