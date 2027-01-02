---
title: Performance and drafts
description: Keep the edit loop short.
section: advanced
order: 7
---

A model of a few dozen pieces should rebuild in well under a second on a desktop. The Playground runs in WebAssembly and is slower. When a model feels heavy, look here.

The Playground uses up to eight threads where the browser allows shared memory, and one thread elsewhere. Threads help most with renders, generated materials and large models, and little with simple ones. After a change it reuses the files, pieces and materials that stayed the same, also between the draft and the full model, so going back to an earlier value is almost immediate.

## What costs time

From most to least expensive, roughly:

1. **Simulation**: `settle`, cloth, soft bodies.
2. **Blended unions** with small `cell` values.
3. **Generated materials**: `wood`, `stone`, `bark`. Each new combination computes a texture. On one core of a 2022 laptop CPU, one wood texture takes about a second.
4. **Leaves and crowds** in the tens of thousands.
5. Ordinary booleans.
6. Plain shapes, which are nearly free.

## What helps

**Use a plain look while shaping.** `look({ color: "#b07c4c" })` costs nothing. Swap in `wood()` when the form is right.

**Share materials.** One `const oak = wood(…)` used ten times is computed once.

**Make repeated things parts.** A file with a `part` card is cached by its source and options. Identical calls reuse the result, and so does the next run on the desktop.

**Draft first.** `--draft` lowers mesh density and texture size. `--render none` and `--no-sheet` skip pictures.

**Keep the process warm.** `--live` avoids start-up and reuses everything that did not change.

## Find the slow part

After a run Livwerk prints which parts were rebuilt, how long each took and which came from the cache. `report.json` has the full timing. If one part dominates, run it alone:

```sh
livwerk run parts/oak-tree.livwerk.js --draft --render none
```

`--no-cache` measures an honest cold run.

## Limits

A script that computes for 60 seconds without yielding is stopped and the message names the line. Set `LIVWERK_JS_SECONDS` if you really need longer.
