---
title: What is Livwerk?
description: A modeling tool where the model is a readable JavaScript file.
section: start
order: 1
---

Livwerk builds 3D models from JavaScript. You write a `.livwerk.js` file that says what the parts are and how they sit together. Livwerk works out the positions, builds the geometry, checks it, and exports a GLB.

```js livwerk
import { around, cyl, group, lathe, rod } from "livwerk"

const top = cyl("top", { radius: 0.3, height: 0.03, round: 0.01 }).at([0, 0.45, 0])
const legs = around({ count: 3, radius: "70%" }, (at) =>
  rod("leg", { radius: 0.014, height: 0.45 }).under(top, at))
const bowl = lathe("bowl", { profile: [
  { radius: 0, height: 0 }, { radius: 0.05, height: 0 }, { radius: 0.11, height: 0.07 },
  { radius: 0.104, height: 0.07 }, { radius: 0.045, height: 0.008 }, { radius: 0, height: 0.008 },
], curve: true }).on(top, { left: 0.06 })

group("table", [top, ...legs], { mat: { color: "#b9824f", rough: 0.5 } })
bowl.look({ color: "#2f7d7c", rough: 0.25, coat: 0.6 })
```

![A small three-legged table with a teal bowl on it](/docs/what-is-livwerk-1.webp)

The first line imports the modeling functions from `"livwerk"`, a built-in module. Each file needs its own imports. Methods such as `.on()` and `.look()` belong to pieces, so they need no separate import.

Nothing in that file says where the bowl is in space. It says the bowl is on the table, six centimeters to the left. Raise the table and the bowl comes along.

## The source is the model

In most tools the file you share is a mesh, and the decisions behind it are gone. In Livwerk you share the source. Someone else can read it, change a number, replace a leg, or import the whole thing into a scene of their own. The GLB is a build product, like a compiled program.

This has practical consequences:

- **You can diff it.** A change to a chair is a few lines in Git.
- **You can parameterize it.** Declare a width once and it becomes a slider in the Playground and a flag on the command line.
- **You can import it.** Models are ES modules. They can live in packages, take options, and accept replacement parts. See [Model packages](/docs/packages).
- **An AI can write it.** The language is small, the errors say what to change, and Livwerk can report which parts float or collide.

## How it differs from other tools

**Blender, Maya and similar programs** give you direct control over every vertex, plus sculpting, animation and a large ecosystem. If you want to push points around by eye, use them. Livwerk is for models you would rather describe than drag, and for models that need many variations.

**OpenSCAD, CadQuery, build123d and other code CAD tools** are built around exact solids for manufacturing. Livwerk has booleans, fillets and constraints too, but works with meshes and spends its effort on materials, organic shapes and assets for games, film and the web. If you need STEP files or tolerances for a machine shop, use a CAD kernel.

**Three.js** is a rendering library. You can build geometry with it, but you compute the coordinates yourself. A Livwerk model exports to GLB, which Three.js loads.

## Where it runs

The [Playground](/playground) runs Livwerk in the browser, with nothing to install. The desktop command line, `livwerk`, runs the same source with threads and a GPU renderer. It also handles packages, project folders and batch work.

These docs describe Livwerk 0.10.0. In this version the command line prints its messages in Chinese. The docs explain them in English and quote the original text where you may need to search for it.

Next: [build your first model](/docs/first-model).
