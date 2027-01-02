<!-- style; anime; illustration; hand drawn; cartoon; comic; cel shading; sketch; painted; outline -->
# Styles: realistic, anime, illustration, or your own

One model, several looks. A style sets light, shading, lines, background and the finish of render() and film().

```js
import { ball, box, mat, render, scene } from "livwerk"

const tray = box("tray", { size: [0.3, 0.02, 0.2], mat: mat.oak() })
ball("cup", { radius: 0.04, mat: mat.ceramic({ color: "#2f6f78" }) }).on(tray)
scene.style("anime", { line: 3 })
render("studio", { from: { left: 20, up: 15 } })
```

```
scene.style("realistic")                         path traced
scene.style("anime", { preset: "dusk" })         presets: dusk, plain
scene.style("illustration", { brush: 1.4 })      presets: sketch, night
scene.style(null)                                back to render presets
scene.styles()                                   every parameter, range and preset
```

Without editing: `livwerk run model.livwerk.js --out out --render illustration`.

## pack: make and share a style
<!-- my own style; share a style -->

```js
import { ball, render, scene, style } from "livwerk"

const Poster = style("poster", {
  api: 1, base: "anime",
  line: { width: 4, color: "#101828" }, back: { top: "#ffcf5c", horizon: "#ffcf5c", floor: "#ffcf5c", clouds: 0 },
  post: [{ pass: "halftone", size: 6, amount: 0.25 }],
  params: { dots: { value: 6, min: 3, max: 20, to: "post.halftone.size" } },
  presets: { bold: { dots: 12, "line.width": 7 } },
})
ball("sun", { radius: 0.1, mat: { color: "#d8412f" } })
scene.style(Poster, { preset: "bold" })
render("studio")
```

A pack is plain data: `export default style(…)` from a package and import it anywhere. `api` is the interface version.

```
base     start from another style
light    lamps (first is the key), sky, floor, back, lens, blur, display
shade    model: trace | cel | paint, and its settings
shadow line back
post     grade bloom vignette grain paper halftone, or { shader: "name" }
params   public knobs; to: one or more setting paths
presets  named sets of knobs or paths
```

Exact fields: `help api StyleSpec StyleShade`.

## shader: WGSL in a pack
<!-- shader; shaders; wgsl; custom effect -->

Write one function; Livwerk adds bindings and entry point.

```js
import { ball, render, scene, style } from "livwerk"

const Hatched = style("hatched", {
  api: 1, base: "anime",
  shaders: { hatch: {
    stage: "surface", fallback: { pass: "halftone", size: 5 },
    params: { pitch: { value: 6, min: 2, max: 30 } },
    code: `fn surface(s: Surface) -> vec3f {
      let d = abs(fract((s.at.x + s.at.y) / params.pitch) - 0.5) * 2.0;
      return s.color * mix(0.25, 1.0, step(0.5 - 0.5 * s.lit * s.facing, d));
    }`,
  } },
  post: [{ shader: "hatch", pitch: 8 }],
})
ball("ball", { radius: 0.1, mat: { color: "#4f8a8b" } })
scene.style(Hatched)
render("studio")
```

```
surface  fn surface(s: Surface) -> vec3f      s.albedo normal position lit facing shade rough metal color
post     fn post(at: vec2f) -> vec3f          read color(at); list others in inputs
compute  fn compute(at: vec2u) -> vec4f       size, steps, before(at), step(); read it as name(uv)
inputs   color albedo normal position depth light shade id, or a compute shader
helpers  size() time() seed() key() luma(c) random(p) noise(p)
```

`fallback` is required: "skip" or a built-in pass. It runs when there is no graphics card, the code does not compile, or it takes over 20 s, and the run says so.

## support: which renderer shows what
<!-- looks different on the web -->

`livwerk ask model.livwerk.js materials` lists each material for cpu, gpu, web and glb:

```
full    as in render()
baked   written into a texture, same look
close   simplified: refraction, depth color, bumpy clear coat
still   no motion
none    left out: glow lighting nearby pieces
```

run prints a note when something looks simpler outside render(). anime and illustration simplify on purpose: textures become a few flat tones, bumps are dropped, glass is not bent. Drawn pictures render on the CPU. The Playground has a Style menu with the same styles live; there, post shaders read only color, normal and id.
