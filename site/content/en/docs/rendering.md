---
title: Rendering
description: Finished pictures from one line at the end of the script.
section: advanced
order: 9
---

```js livwerk
import { cyl, lathe, render, tube } from "livwerk"

const cup = lathe("cup", { profile: [
  { radius: 0, height: 0 }, { radius: 0.026, height: 0 }, { radius: 0.04, height: 0.03 }, { radius: 0.043, height: 0.07 },
  { radius: 0.04, height: 0.07 }, { radius: 0.036, height: 0.03 }, { radius: 0.02, height: 0.006 }, { radius: 0, height: 0.006 },
], curve: true }).look({ color: "#2f7d7c", rough: 0.2, coat: 0.8 })
cyl("tea", { radius: 0.0375, height: 0.002 }).look({ color: "#a5602a", rough: 0.1, coat: 0.6 }).inside(cup, { up: 0.02 })
tube("handle", { path: [[-0.04, 0.056, 0], [-0.066, 0.052, 0], [-0.064, 0.028, 0], [-0.038, 0.022, 0]], radius: 0.0045 }).look({ color: "#2f7d7c", rough: 0.2, coat: 0.8 })

render("studio", { from: { left: -25, up: 24 }, frame: 0.9, lens: 70 })
```

![A glazed teal cup of tea in a photo studio](/docs/rendering-1.webp)

`render` sets up the lights, the backdrop and the exposure, and writes a PNG next to the other outputs. In the Playground, choose **Export**, then **Render image**.

| Setting | Look |
| --- | --- |
| `studio` | Neutral photo studio |
| `cinematic` | Film lighting |
| `architecture` | Keeps vertical lines vertical |
| `clay` | One matte material |
| `isometric` | No perspective |
| `miniature` | Shallow focus, like a scale model |
| `snownight` | Snow at night |
| `toon` | Outlines and flat shading |
| `blueprint` | Three views with dimensions |

## Camera

Append this second view to the cup example. It reuses `render` and imports `scene` to find the handle.

```js
import { scene } from "livwerk"

render("studio", {
  name: "detail", size: [1600, 1000], spp: 200,
  look: scene.get("handle"), from: { left: 30, up: 12 }, frame: 0.6, lens: 85, f: 2.8,
})
```

`from` is the direction in degrees from the front. `frame` is how much of the picture the subject fills, or one of `"wide"`, `"full"`, `"medium"`, `"close"`, `"detail"`. `lens` is the focal length, and a small `f` blurs the background. `spp` trades time for less noise.

Adjust the light with `light`, `glow`, `fog` and `exposure`, the direction of the main light with `key: { left: 40, up: 30 }`, and the backdrop with `back: "#e9e4da"`. Call `render` more than once for several pictures.

Use `--render studio` to try a setting without editing the file and `--render none` to skip rendering.

## Video

`film`, `shot` and `go` make short clips with camera moves, animated pieces, physics, fire and smoke. See `livwerk help film`.

On the desktop this needs `ffmpeg`. In the Playground, choose **Export**, then **Render video from shots**. It needs a browser with WebCodecs and nothing else to install.

The browser makes SDR video with hard cuts and no sound. If the script uses `hdr`, `sound` or `fade`, the export stops and tells you to remove them. Rendering uses the processor, so start with a small `size` and a low `spp`. Fire and smoke take the longest.
