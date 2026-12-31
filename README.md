# Livwerk

**3D modeling in JavaScript.** Write a model as a program, change it in the browser, and export a GLB.

[Open Playground](https://livwerk.org/playground) · [Read the docs](https://livwerk.org/docs) · [Browse the showcase](https://livwerk.org/showcase)

[![Sunlight crosses the living room of Xianchi Villa, with a suspended fireplace and a pool beyond the glass.](site/public/showcase/villa/villa-living.webp)](https://livwerk.org/showcase#villa)

*Xianchi Villa · A still rendered from a scene built in JavaScript, from the window frames to the shrubs outside. [See all five views →](https://livwerk.org/showcase#villa)*

## Change a model

Each image opens an editable project. The JavaScript builds the geometry and materials; the pictures below are renders, not model inputs.

| [![Gold vine clasp](site/public/showcase/vine-clasp/clasp-1.webp)](https://livwerk.org/playground?example=vine-clasp) | [![City bicycle](site/public/showcase/bicycle/bike-1.webp)](https://livwerk.org/playground?example=bicycle) | [![Espresso machine](site/public/showcase/espresso/espresso-1.webp)](https://livwerk.org/playground?example=espresso) |
| :--- | :--- | :--- |
| **[Vine clasp](site/examples/vine-clasp/)** · Curl the leaves or change the alloy. | **[City bicycle](site/examples/bicycle/)** · Change the tooth count and follow the chain. | **[Espresso machine](site/examples/espresso/)** · Resize the boiler or turn the enamel red. |
| [![Waterfall table](site/public/showcase/waterfall-table/table-1.webp)](https://livwerk.org/playground?example=waterfall-table) | [![Platform shelter](site/public/showcase/platform-shelter/shelter-1.webp)](https://livwerk.org/playground?example=platform-shelter) | [![Tide lamp](site/public/showcase/tide-lamp/tide-1.webp)](https://livwerk.org/playground?example=tide-lamp) |
| **[Waterfall table](site/examples/waterfall-table/)** · Fold the stone grain around a corner. | **[Platform shelter](site/examples/platform-shelter/)** · Fit two benches to a changing span. | **[Tide lamp](site/examples/tide-lamp/)** · Switch between three finishes. |

## Christmas night

<a href="https://livwerk.org/playground?example=christmas-night"><img align="right" width="36%" alt="Illuminated tree with a red parcel in the snow" src="site/public/showcase/christmas-night/night.webp"></a>

[Three JavaScript files](site/examples/christmas-night/) build the tree, garlands and wrapped present. The four tiers carry 87 lights and 29 baubles.

[Open the scene](https://livwerk.org/playground?example=christmas-night) and switch from **classic** to **nordic**. Run the same project locally to see the snow and glow of the `snownight` render.

<br clear="right">

## From a curve to a lamp

[Open the Ripple lamp](https://livwerk.org/playground?example=ripple-lamp) and change **Crests around the ring** from 3 to 5. This loop places a wooden fin at each point around the base. A cosine wave sets its height.

```js
import { around, box, cosd } from "livwerk"

around({ count: fins, radius }, (at, i) => {
  const dip = wave * (0.5 - 0.5 * cosd((360 * peaks * i) / fins))
  box("fin", { size: [0.007, height * (1 - dip), 0.022], round: 0.003 })
    .look({ color: timber, rough: 0.5, each: { color: 0.08 } })
    .on(base, at)
})
```

The [full source](site/examples/ripple-lamp/main.livwerk.js) defines the base, light, materials and controls. In the Playground, select a part to find the line that made it. Choose **Export** to save the model or the source project.

## Source build

This repository contains the independent Livwerk modeling runtime. The Windows and npm binaries use a larger production runtime. They share the same modeling API but are not byte-for-byte builds of this source tree. The public runtime does not include the private character tools, procedural importer or AI denoiser.

Build the CLI with `cargo build --locked --release -p engine-forge --bin livwerk`. For optional Vulkan path tracing in `film.render`, add `--features gpu`. The default build uses the CPU. The web app needs a matching WebAssembly kernel and the villa viewer uses a separately generated scene cache.

## Run locally

**Livwerk 0.10.0 has an unstable API.** Expect breaking changes and pin the version you use. Every model file imports the tools it needs from the built-in `livwerk` module. Use `import { box as makeBox } from "livwerk"` if you want to name a variable `box`.

[Installation options](https://livwerk.org/#install) · [Sharing models through npm](https://livwerk.org/#community) · [Community and commercial licensing](LICENSE)

With the Livwerk CLI on your path, run the same example from the repository root:

```sh
livwerk run site/examples/ripple-lamp/main.livwerk.js --var peaks=5 --out lamp
```

Open `lamp/model.glb` in a glTF viewer, inspect `lamp/sheet.png` for multiple angles, or read `lamp/report.json` for dimensions and checks.

[First model](https://livwerk.org/docs/first-model) · [Command line](https://livwerk.org/docs/command-line) · [All Playground examples](site/examples/)
