# Checking and fixing

`livwerk run … --out out` prints a summary of problems. `livwerk ask model.livwerk.js` prints them as JSON; each has `kind`, `who`, `with`, the source `line`, a distance and often a `fix` to paste onto that piece:

```json
[{"n":1,"kind":"Floating","who":"cup","with":"top","gap":0.03,"line":"table.livwerk.js:4","fix":"shift({ down: 0.03 })"}]
```

| `kind` | Meaning | Fix |
| --- | --- | --- |
| Floating | Touches nothing that reaches the ground | Use `.on()` or `.against()` instead of coordinates; `float: true` if it should hover |
| Intersection | Two separate pieces pass through each other | Move one, `group` or `union` them, or `through: true` |
| Hidden | Entirely inside something else | Move it out or delete it |
| Overlapping faces | Two faces share a plane and will flicker | Offset one by a millimeter |
| Detached fragment | Part of a piece is cut off | Check the boolean that made it |
| Unstable | It would tip over | Widen the base or move it |
| Unexpected scale | Much larger or smaller than its siblings | Look for a typo in a size |
| Missing material | No look | `.look()`, or `mat` on the group |
| Coarse mesh | Facets show | Raise `segs`, or use `curve: true` |
| Inverted faces | A mesh from `solid` is inside out | Reverse the triangle order |

Pieces in one group may intersect without a report. Prefer a real relation over `float` or `through`; those only silence the check.

## Look at it

The check does not know what the model should look like. A rail that reaches only one of its two posts passes. Always view `out/sheet.png`, then look closer:

```sh
livwerk inspect model.livwerk.js --out check.png                       # numbers match "n"
livwerk inspect model.livwerk.js table.drawer --show persp,wire --out drawer.png
livwerk inspect model.livwerk.js --section y=0.42 --out cut.png        # see inside
livwerk ask model.livwerk.js list                                      # piece names and overall size
livwerk pick out/sheet.png 420 310                                     # which piece and source line is here
```

Every run is recorded: `livwerk steps model.livwerk.js` lists the steps, `livwerk back model.livwerk.js good` restores the last clean source.

## When the script stops

| Message | Do |
| --- | --- |
| `box is not defined. Add: import …` | Import it in the file that is named |
| `has no option sise. Did you mean size?` | Use one of the listed options |
| `look color must be "#c9a56a"` | Color names such as `"red"` are not accepted |
| `offset from center is 0.200 m, beyond the edge` | The offset leaves the surface; use a percentage |
| `has no endpoints` | `.tip`, `.root`, `.along` need a long piece; use `.top` or `.front.slide(…)` |
| `already belongs to` | A piece can be in one group only |
| `already anchors another part; cannot reposition` | Something was measured from it; move the placement earlier |
| `circular placement dependency` | Give one of the pieces an `.at()` |
| `is nondeterministic` | Use `rand(n)` |
| `0 objects` | Nothing was built: a function was never called, or `export default` returned something else |

Exit code 1 is an error, 3 means a check called by the script failed, 0 is success even when problems were listed.
