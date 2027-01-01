# Pictures, budgets, export, printing

## Files

`livwerk run model.livwerk.js --out out` writes `model.glb`. For a particular use, let `export` prepare it:

```sh
livwerk export model.livwerk.js --target web --out export
```

| Target | Prepares |
| --- | --- |
| `web`, `mobile` | Smaller meshes and textures within a budget |
| `print` | One closed solid, a wall thickness check, STL and 3MF |
| `blender` | Separate objects with names, hierarchy and origins |
| `unity` | Unity axes, collision shapes |

For other formats, save from the script after building everything. The extension decides: `.glb`, `.obj`, `.stl`, `.3mf`.

```js
import { box, livwerk } from "livwerk"

box("block", { size: [0.06, 0.02, 0.04], mat: { color: "#b98a5a" } })
livwerk.file.save({ path: "out/block.stl", units: "mm" })
```

## Budget

`budget("mobile-web")` in the script, or `--budget web`, simplifies meshes and shrinks textures until the model fits.

| Preset | Triangles | Draw calls | Texture memory | File |
| --- | --- | --- | --- | --- |
| `mobile-web` | 100,000 | 80 | 64 MB | 10 MB |
| `web` | 500,000 | 200 | 256 MB | 40 MB |
| `pc` | 3,000,000 | 1,000 | 1 GB | 200 MB |

Your own: `budget({ tris: 50000, draws: 60, tex: "64MB", file: "8MB" })`. `livwerk report model.livwerk.js` shows where the triangles are. Use `crowd` or `.instance()` for repeated pieces before cutting detail.

## Finished picture

```js
import { lathe, render } from "livwerk"

lathe("cup", { profile: [[0, 0], [0.026, 0], [0.04, 0.03], [0.043, 0.07], [0.04, 0.07], [0.036, 0.03], [0.02, 0.006], [0, 0.006]], curve: true })
  .look({ color: "#2f7d7c", rough: 0.2, coat: 0.8 })
render("studio", { from: { left: -25, up: 24 }, frame: 0.8, lens: 70, size: [1280, 960] })
```

The PNG lands next to the GLB. Styles: `studio cinematic architecture clay isometric miniature snownight toon blueprint`. `from` is degrees from the front, `frame` how much of the picture the subject fills, `look` a piece to aim at. Call it again with another `name` for a second picture. `--render none` skips it, `--render clay` tries another style.

## 3D printing

Overlapping pieces look fine on screen but confuse slicers, so join them into one solid:

```js
import { ball, box, union } from "livwerk"

const body = box("body", { size: [0.04, 0.03, 0.04] })
const top = ball("top", { radius: 0.018 }).on(body, { sink: 0.006 })
union("knob", body, top, { mat: { color: "#b98a5a", rough: 0.5 } })
```

`livwerk export knob.livwerk.js --target print --out print` fuses whatever is left, writes STL and 3MF in millimeters at real size, and reports whether the solid is closed and how thin the walls are. Model at the size you want to print and keep walls above 0.0012.
