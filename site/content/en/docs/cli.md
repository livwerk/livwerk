---
title: Command line reference
description: Common commands and flags for Livwerk 0.10.
section: reference
order: 2
---

Where a command takes a `<model>`, you can give a script, a folder with `main.livwerk.js` or a `package.json`, the name of a workspace or installed package, or a `.livwerk.zip`.

This reference covers the standalone CLI. The npm package `@livwerk/cli` provides a `livwerk` command for trusted projects, but some commands and flags, including `fit` and `--live`, require the standalone CLI.

Even a model read from standard input needs explicit imports. The runtime supplies `"livwerk"` without an npm install:

```sh
livwerk run - --out out <<'JS'
import { box } from "livwerk"

box("block", { size: [0.2, 0.1, 0.2] })
JS
```

## Commands

| Command | What it does |
| --- | --- |
| `livwerk run <model>` | Build, check and, with `--out`, save. `-` reads a script from standard input |
| `livwerk ask <model> [question]` | List problems, or run a scene query |
| `livwerk inspect <model> [piece] --out x.png` | Draw a check image |
| `livwerk inspect <part> --describe` | Print a part's parameters and slots |
| `livwerk vary <model> name=a,b,c --out dir` | Compare parameter values in one picture |
| `livwerk fit <script> --ref photo --out dir` | Fit `tune` values to a photo |
| `livwerk steps <model>`, `livwerk back <model> <n>` | List saved steps, return to one. `good` is the last clean one |
| `livwerk pack <model>` | Bundle everything into a `.livwerk.zip` |
| `livwerk lock [package…]` | Accept installed packages into `livwerk.lock` |
| `livwerk types [--out file]` | TypeScript declarations |
| `livwerk call <command> key=value…` | Run one low-level command |
| `livwerk help [topic]` | Help pages. `help all` lists every command |
| `livwerk mcp`, `livwerk serve` | Keep a session open for an AI client or another program |
| `livwerk stop` | End background processes started with `--live` |
| `livwerk version [--json]` | |

## Flags

| Flag | |
| --- | --- |
| `--out dir` | Where to save. For `inspect`, the PNG; for `pack`, the zip |
| `--var name=value` | Set a parameter. Repeat for more. `preset=name` picks a preset |
| `--draft` | Coarser and faster |
| `--render style`, `--render none` | Override or skip the finished picture |
| `--no-sheet` | Skip `sheet.png` |
| `--no-check` | Skip the check |
| `--no-cache` | Rebuild everything |
| `--views iso,front --cell 512` | Views and cell size of the check sheet |
| `--budget web` | Limit triangles, textures and file size |
| `--detail low` | Overall mesh density |
| `--fmesh` | Also save the engine format |
| `--live` | Keep the process running for the next call |
| `--trust` | Lift the limits on foreign code for this run |
| `--parts dir`, `--assets dir` | More places to look for `part:` and `asset:` |
| `--json` | Machine-readable output |
| `--quiet` | Speak only when something is wrong |

For `inspect`: `--show persp,explode,depth,normal,wire,zebra`, `--from`, `--section y=1.5`, `--diff 3`, `--preview x.png`, `--pick X,Y`.

For `inspect --describe`: `--param name`, `--slot name`, `--preset name`, `--card file.livwerk.json`. For card folders: `--provide type`, `--match name=value`, `--for card --slot name`.

For `fit`: `--ref photo`, `--view az30el10`, `--outline "x,y …"`, `--secs 90`, `--keep` to leave the script unchanged.

## Environment

| Variable | |
| --- | --- |
| `LIVWERK_PARTS`, `LIVWERK_ASSETS` | Extra search folders |
| `LIVWERK_JS_SECONDS` | Time limit for a script that never yields. Default 60 |
| `LIVWERK_BUN` | Path to `bun`, used to run TypeScript |

## Exit codes

| Code | |
| --- | --- |
| 0 | Success. Reported problems do not change this |
| 1 | Error |
| 3 | A check called by the script failed |

## package.json

| Field | Use |
| --- | --- |
| `name`, `version`, `license` | Identity, recorded in the lock file and in cards |
| `exports` | Public entry points |
| `imports` | Private `#aliases` |
| `workspaces` | Packages in this repository |
| `livwerk.entry` | Script that `livwerk run` starts from |
| `livwerk.out` | Default output folder |
| `livwerk.budget`, `livwerk.render` | Defaults for this project |
