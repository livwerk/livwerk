---
title: Use the command line
description: Run models on your own machine, keep outputs, compare variations.
section: start
order: 4
---

The standalone desktop CLI is a single executable, `livwerk`. It runs the same files as the Playground, uses all your cores, and renders on the GPU when there is one.

The npm package `@livwerk/cli` also supplies a `livwerk` command for trusted projects. In either case, model files import names such as `box` from the built-in module `"livwerk"`, not from `@livwerk/cli`. The commands below use the standalone CLI.

```sh
livwerk run lamp.livwerk.js --out out
```

```text
23570 triangles, 48 objects, 0.24 × 0.31 × 0.24 m, 1.3 s
Inspection out/sheet.png; Model out/model.glb
No issues
```

The first line gives the triangle count, the number of pieces, the size in meters and the time taken. Then come the paths of the check sheet and the model. The last line is the result of the automatic check.

`--out` creates three files:

| File | What it is |
| --- | --- |
| `model.glb` | The model |
| `sheet.png` | The model from several angles, for a quick look |
| `report.json` | Size, triangle count, pieces, problems, timings |

Without `--out` Livwerk builds the model and saves nothing.

## Change parameters

```sh
livwerk run lamp.livwerk.js --var wave=0.2 --var peaks=5 --out calm
```

To see several values side by side, use `vary`:

```sh
livwerk vary lamp.livwerk.js wave=0,0.4,0.8 peaks=2,5 --out variants
```

This writes `variants/vary.png`, a grid with one row per `peaks` value and one column per `wave` value, all at the same scale. `vary.json` holds the numbers.

## Work quickly

`--draft` lowers mesh and texture quality while you are still shaping things. `--render none` skips the finished image if the script asks for one. Take both off for the final run.

`--live` keeps a Livwerk process in memory so the next run starts warm. `livwerk stop` ends it.

## Ask instead of looking

```sh
livwerk ask lamp.livwerk.js
livwerk ask lamp.livwerk.js distance fin#3 core
livwerk inspect lamp.livwerk.js cap --out cap.png
```

`ask` without a question lists every problem. With one, it runs a scene query and prints JSON. `inspect` draws a check image of the whole model or one piece.

## Go back

Each run with `--out`, and each `ask` or `inspect`, records a step. `livwerk steps lamp.livwerk.js` lists them, and `livwerk back lamp.livwerk.js 3` restores the source files as they were at step 3. `back … good` returns to the last step without problems.

## Use a coding agent

Any agent that can run shell commands can use Livwerk. Add one line to the project's `AGENTS.md` or `CLAUDE.md`:

```text
For 3D models, use the livwerk CLI. Start with: livwerk help
```

## Exit codes

`0` is success, `1` is an error, and `3` means the model was built but a check in the script failed. That makes `livwerk run` usable in CI.

The [command reference](/docs/cli) lists every command and flag.
