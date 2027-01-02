<!-- ask; check; finish; is my model right -->
# Checking

```sh
livwerk run model.livwerk.js --out out   # summary, out/sheet.png
livwerk ask model.livwerk.js             # every issue, most with a fix to paste
livwerk inspect model.livwerk.js cup --out cup.png
```

Run after each change, fix, then look at the sheet: the check does not know what the model should look like.

## issues: what each kind means, how to fix it
<!-- floating; intersection; overlap; pieces go through each other; hovering -->

```json
[{"n":1,"kind":"Floating","who":"cup","with":"top","gap":0.03,"line":"table.livwerk.js:4","fix":"shift({ down: 0.03 })"}]
```

| `kind` | Meaning | Fix |
| --- | --- | --- |
| Floating | Touches nothing that reaches the ground | `.on()` or `.against()` instead of coordinates; hovering: `float: true` |
| Intersection | Two separate pieces pass through each other | Move one, `group` or `union`, or `through: true` |
| Hidden | Entirely inside something | Move out or delete |
| Overlapping faces | Share a plane, will flicker | Offset one by 1 mm |
| Detached fragment | Part of a piece is cut off | Check the boolean |
| Unstable | Would tip over | Widen the base or move it |
| Unexpected scale | Far from its siblings' size | Look for a typo |
| Missing material | No look | `.look()`, or `mat` on the group |
| Coarse mesh | Facets show | Raise `segs`, or `curve: true` |
| Inverted faces | `solid` is inside out | Reverse the triangles |

Pieces in one group may intersect unreported. Prefer a real relation over `float` or `through`: those only silence the check.

## inspect: close-ups, sections, picking, history
<!-- inspect; steps; look closer; section; go back to an earlier version; undo -->

```sh
livwerk inspect model.livwerk.js --out check.png                 # numbers match "n"
livwerk inspect model.livwerk.js table.drawer --show persp,wire --out drawer.png
livwerk inspect model.livwerk.js --section y=0.42 --out cut.png  # see inside
livwerk ask model.livwerk.js list                                # names, overall size
livwerk pick out/sheet.png 420 310                               # piece and source line here
livwerk steps model.livwerk.js                                   # every run is recorded
livwerk back model.livwerk.js good                               # restore the last clean source
```

A rail that reaches only one of its two posts passes the check. Look.

## errors: when the script stops
<!-- errors; error; troubleshooting; the script stops -->

| Message | Do |
| --- | --- |
| `box is not defined. Add: import …` | Import it in the named file |
| `does not recognize lft (did you mean left?)` | All mistakes come at once, each with its line; fix them together |
| `mat color must be "#c9a56a"` | No color names such as `"red"` |
| `offset from center is 0.200 m, beyond the edge` | Use a percentage |
| `has no endpoints` | `.tip .root .along` need a long piece; use `.top` or `.front.slide(…)` |
| `already belongs to` | One group per piece |
| `already anchors another part; cannot reposition` | It was measured; move the placement earlier |
| `circular placement dependency` | Give one piece an `.at()` |
| `is nondeterministic` | Use `rand(n)` |
| `0 objects` | A function was never called, or `export default` returned something else |

Exit code: 0 success, even with issues; 1 error; 3 a check called by the script failed.
