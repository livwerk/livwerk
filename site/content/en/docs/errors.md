---
title: Common errors
description: What the messages mean and how to fix them.
section: reference
order: 3
---

Most messages that come from your script end with the file and line, such as `(at lamp.livwerk.js line 12)`. Some add a `Hint` with a help command to run. Without `--out`, a single script reports the same text as JSON, with `code`, `msg` and sometimes `hint`.

## Names and options

### Unknown option

```text
Error: box “a” has no option colour. Options: size; common options: mat round segs key tags float. See help box
```

`box` does not know `colour`. The message lists its own options and the most common shared ones. `look` and the placement methods report typos the same way. Colors belong in `.look({ color })`, not in the shape's options.

### Unknown part parameter

```text
Error: Part lamp has no parameter heigth. Options: height, radius, fins, wave, timber, lacquer
```

A misspelled parameter. The valid names follow.

### Not defined

```text
ReferenceError: fetch is not defined
```

Check the spelling and the imports in the file named by the error. If `box` is missing, add `import { box } from "livwerk"` to that file. An import in another file does not carry over. Browser and Node APIs such as `fetch`, `window`, `process` and timers are not available in model scripts.

### No piece with that name

```text
Error: No part named cup in the scene
```

`scene.get("cup")` found nothing. Names repeat as `cup#1`, `cup#2`, and pieces inside a group need the path: `table.cup`.

## Values

### Outside the range

```text
Error: Part lamp: height(Height of the light) expects 0.14 … 0.42 m, got 3
Error: --var h expects 0 … 1, got 3
Error: params: h default value expects 0 … 1, got 2
```

The value is outside the declared range. The third form means the default itself is outside `min` and `max`.

A `--var` name that the script does not declare is ignored without a message. If a flag seems to do nothing, check its spelling.

### Not a color

```text
Error: look color must be "#c9a56a" or [r, g, b] (0 … 1), got "red"
```

Write `"#c0392b"`. Color names are not supported.

### Missing size or wrong call shape

```text
Error: box “a” is missing size; expected a number | [a number, a number, a number]
Error: cyl c expects cyl(name, { radius: 0.1, height: 0.5 })
```

Round shapes take `radius` and `height`. Boxes take `size`, as one number for a cube or a list of width, height and depth.

### Old parameter syntax

```text
Error: params: h now uses named arguments. Use: h: { value: 0.2, min: 0.1, max: 0.4 }
```

Lists such as `h: [0.2, 0.1, 0.4]` are no longer accepted. The message contains the replacement to paste.

## Placement

### No tip or root

```text
Error: “a” has no endpoints. tip, root and along require an elongated part such as cyl, limb, tube or rod
```

`.tip`, `.root` and `.along()` exist on long shapes only. For a box, use `.top` or `.front.slide({ up: "80%" })`.

### Circular placement

```text
Error: “a” has a circular placement dependency
```

A rests on B and B rests on A. Give one of them a fixed position with `.at()`.

### Assembly does not fit

```text
Error: “m” cannot be assembled: these 2 constraints conflict. Remove or change one of them:
  mate b.bottom ↔ a.top: with all other constraints satisfied, this one is off by 2000 mm
  mate b.top ↔ a.bottom: with all other constraints satisfied, this one is off by 2000 mm
```

The listed rules cannot all hold. Each line says how far that rule misses, in millimeters, if the others are met.

### Hinge seat not perpendicular

```text
Error: “m” hinge seat face 1 is not perpendicular to the axis. On a tilted axis .top faces up; use .tip (upper end) or .root (lower end)
```

The seat must be the end face of the axis. After `.lay("front")`, the end faces of a cylinder are `.tip` and `.root`, not `.front` and `.back`.

### No hole there

```text
Error: “a” has no holes. Create holes with subtract
```

`.hole()` finds holes made by `.subtract()`, by the name of the cutter.

## Imports and packages

| Message | Meaning |
| --- | --- |
| `Missing part x` | `part:x` was not found. Put it in `parts/x.livwerk.js` next to the script |
| `Missing asset x` | `asset:x` was not found in `assets/` |
| `Cannot read module …` | The imported file does not exist. Check the path and the extension |
| `Cannot find package x in …` | No workspace or installed package has that name. Install it, or check `workspaces` |
| `Package x does not export x/y` | The package does not export that path. Its `exports` are listed |
| `slots.knob requires lamp.knob` | The replacement does not declare `provide: "lamp.knob"` |
| `slots.handle is undeclared: replaceable slots: knob` | The part has no slot called `handle`. The real ones follow |
| `The contents of x differ from livwerk.lock` | An installed file was changed. Reinstall, or accept with `livwerk lock` |
| `livwerk.lock pins x to …, but … is installed` | Another version is installed than the one that was locked |
| `Third-party code can only read project files` | Foreign code tried to read outside the project |
| `Third-party code can only write to --out` | Foreign code, or your own code in the same run, tried to write outside `--out` |
| `Scripts cannot use node:fs` | Node modules are not available |

See [Lock file and trust](/docs/lockfile-and-trust) for the last five.

## Repeatable results

```text
Error: Math.random is nondeterministic. Use rand(n) for repeatable values
Error: Scripts cannot read the date or time because output must be deterministic. Measure elapsed time with performance.now()
```

Random numbers and the date would make each run different. Use `rand(n)`, with a different `n` for each thing you randomize.

## Time and memory

```text
Error: Stopped after 60 seconds of uninterrupted execution (possible infinite loop): stopped at loop.livwerk.js line 1. Set LIVWERK_JS_SECONDS to allow longer runs
```

The script ran for 60 seconds without finishing and was treated as an endless loop. Look at the line it names. If the work is real, raise `LIVWERK_JS_SECONDS`.

## No error, but no model

```text
0 objects, 0.1 s. Not saved (no --out). Check with livwerk ask lamp.livwerk.js
```

The `0 objects` is the clue. The script ran and made nothing: usually a function that is defined and never called.

Reports about floating or overlapping pieces are not errors. They are covered in [Checking and fixing](/docs/checking).
