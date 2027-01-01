# Livwerk

**3D modeling in JavaScript.** Edit a model in the browser, trace a part back to its source, and export a GLB. Reuse the same parts across projects.

[Playground](https://livwerk.org/playground) · [Docs](https://livwerk.org/docs) · [Showcase](https://livwerk.org/showcase) · [Install](#run-locally) · [npm](https://www.npmjs.com/package/@livwerk/cli)

[![Sunlight falls across a double-height living room overlooking the pool.](site/public/showcase/villa/living-small.webp)](https://livwerk.org/playground?example=villa)

**[Xianchi Villa](https://livwerk.org/playground?example=villa)** · [Source](site/examples/villa/) · [More views](https://livwerk.org/showcase#villa)<br>
Explore the living room and terrace in the Playground on a high-performance WebGPU device.

<a href="https://livwerk.org/playground?example=orrery&amp;finish=midnight"><img width="33%" src="site/public/showcase/orrery/midnight.webp" alt="Orrery in midnight enamel"></a><a href="https://livwerk.org/playground?example=orrery&amp;finish=ivory"><img width="33%" src="site/public/showcase/orrery/ivory.webp" alt="Orrery in ivory enamel"></a><a href="https://livwerk.org/playground?example=orrery&amp;finish=verdigris"><img width="33%" src="site/public/showcase/orrery/verdigris.webp" alt="Orrery in verdigris enamel"></a>

**[Orrery](https://livwerk.org/playground?example=orrery)** · [Source](site/examples/orrery/)<br>
One mechanical astronomical clock, three finishes: `midnight`, `ivory` and `verdigris`. Set the time and moon phase independently.

[![Gold leaves and a diamond-set vine wrap around a faceted amber-colored stone.](site/public/showcase/vine-clasp/clasp-3.webp)](https://livwerk.org/playground?example=vine-clasp)

**[Vine clasp](https://livwerk.org/playground?example=vine-clasp)** · [Source](site/examples/vine-clasp/)<br>
Change the curl of the leaves or switch from yellow gold to rose or white gold.

## Run locally

Use Node.js 22.13+ or Bun on Windows x64 or Linux x64 (glibc 2.35+ and GLIBCXX_3.4.30). From the repository root:

```sh
npm install @livwerk/cli
npx livwerk run site/examples/orrery/main.livwerk.js --var finish=ivory --out clock
```

With Bun, use `bun add @livwerk/cli` and replace `npx livwerk` with `bun --bun run livwerk`. For browser projects, use `@livwerk/wasm`.

Open `clock/model.glb` in a glTF viewer, compare views in `clock/sheet.png`, or inspect dimensions and checks in `clock/report.json`.

Each model file imports its tools from the built-in `livwerk` module. Alias a tool to keep its name free for a variable:

```js
import { box as makeBox } from 'livwerk'

const box = makeBox('base', { size: [0.16, 0.016, 0.16] })
```

**The API is unstable.** Pin your version and expect breaking changes.

[First model](https://livwerk.org/docs/first-model) · [CLI reference](https://livwerk.org/docs/command-line) · [Examples](site/examples/)

## Source build

This repository is the complete source of Livwerk. The Windows and npm binaries are built from it.

Build the CLI with `cargo build --locked --release -p engine-forge --bin livwerk`. Pictures and films render with Vulkan path tracing and a neural denoiser when the GPU supports ray queries, and on the CPU otherwise. The denoiser weights come from Intel Open Image Denoise under the [Apache License 2.0](gpu/src/oidn_small.LICENSE.txt). The web app needs a matching WebAssembly kernel and the villa viewer uses a separately generated scene cache.

## License

Livwerk is source-available, not OSI open source. It is dual-licensed under the Community License and a separate Commercial License.

The Community License permits commercial production up to **$10M in annual Group Revenue** (consolidated worldwide gross revenue). Above that, commercial production requires a Commercial License after any applicable 90-day transition. Learning, internal evaluation and noncommercial use have no revenue limit.

The examples in `site/examples`, the modeling guide in `apps/forge/src/guide` and the TypeScript declarations (`livwerk.d.ts`, `npm/index.d.ts`, `apps/forge/src/kit/*.d.ts`) are available under the [MIT License](LICENSE-MIT). Copy them into your own projects freely.

Your original model code and outputs are yours to license and sell without output royalties. See [LICENSE](LICENSE) for definitions and full terms.
