# Livwerk

**The physical world, written in code.** Say what things are made of and how they go together. Livwerk works out the rest.

[Website](https://livwerk.org) · [Playground](https://livwerk.org/playground) · [Docs](https://livwerk.org/docs) · [Parts](https://livwerk.org/parts) · [Showcase](https://livwerk.org/showcase) · [Install](#install) · [npm](https://www.npmjs.com/package/@livwerk/cli)

[![A wheel is pulled out of a running clock, a tooth count changes, and the clock comes apart into the files that made it.](.github/story.webp)](https://livwerk.org)

In the source of this clock, each line turns the next wheel. [Pull one out and see what stops](https://livwerk.org), or [open the whole clock in the Playground](https://livwerk.org/playground?example=orrery).

## Change one number

```js
const GREAT = { teeth: 38, module: 2 }
const MIDDLE = { teeth: 22, module: 2 }

at.middle = polar(reach(GREAT, MIDDLE), 0.25, ...at.great)
drives(great, middle, -GREAT.teeth / MIDDLE.teeth)
```

The size of the middle wheel decides where its neighbors sit and how fast they turn. All you type is its number of teeth. Give it 26 instead of 22: the wheel grows, the ones behind it move over to stay in mesh, and the clock loses 9 minutes every hour.

## Every part is a module

```js
import { hands } from '@livwerk/clock-hands'
import { chapter } from './chapter.js'
import { movement } from './movement.js'
```

Livwerk scripts are plain ES modules. Split a design into files, import a part by name and pass it your sizes.

## Take a part. Make it yours.

```sh
livwerk add @livwerk/clock-hands
```

This copies [the source of the hands](https://github.com/livwerk/parts/tree/main/packages/clock-hands) into your project. Open the file and change any line, even one the author never made an option.

```sh
livwerk update
```

When the author publishes a new version, this merges it with your edits. If you both changed the same lines, it stops and leaves your files alone.

[Browse shared parts](https://livwerk.org/parts). To share your own, run `livwerk registry` in a public GitHub repository and commit the `registry.json` it writes. Others add a part with `livwerk add you/your-repo/your-part`.

## Made with Livwerk

<a href="https://livwerk.org/playground?example=orrery&amp;finish=midnight"><img width="33%" src="site/public/showcase/orrery/midnight.webp" alt="Orrery in midnight enamel"></a><a href="https://livwerk.org/playground?example=orrery&amp;finish=ivory"><img width="33%" src="site/public/showcase/orrery/ivory.webp" alt="Orrery in ivory enamel"></a><a href="https://livwerk.org/playground?example=orrery&amp;finish=verdigris"><img width="33%" src="site/public/showcase/orrery/verdigris.webp" alt="Orrery in verdigris enamel"></a>

**[Orrery](https://livwerk.org/playground?example=orrery)**<br>
The sun tells the hours, the moon the minutes, and a comet sweeps the seconds. Eight wheels drive them.

[![Sunlight falls across a double-height living room overlooking the pool.](site/public/showcase/villa/living-small.webp)](https://livwerk.org/playground?example=villa)

**[Xianchi Villa](https://livwerk.org/playground?example=villa)** · [More views](https://livwerk.org/showcase#villa)<br>
Walk through the living room and terrace in the Playground on a high-performance WebGPU device.

[![Gold leaves and a diamond-set vine wrap around a faceted amber-colored stone.](site/public/showcase/vine-clasp/clasp-3.webp)](https://livwerk.org/playground?example=vine-clasp)

**[Vine clasp](https://livwerk.org/playground?example=vine-clasp)**<br>
Change the curl of the leaves or switch from yellow gold to rose or white gold.

## Install

The [Playground](https://livwerk.org/playground) needs no installation. To work on your own machine:

| Platform | |
| --- | --- |
| Node.js 22.13+ | `npm install @livwerk/cli`, then `npx livwerk` |
| Bun | `bun add @livwerk/cli`, then `bun --bun run livwerk` |
| Windows x64, standalone | [Download the ZIP](https://github.com/livwerk/livwerk/releases/latest) |
| macOS 15+, Apple silicon, standalone | [Download the archive](https://github.com/livwerk/livwerk/releases/latest). This build is untested |
| Browser apps | `npm install @livwerk/wasm` |

The npm packages run on Windows x64 and Linux x64 (glibc 2.35+ and GLIBCXX_3.4.30).

Try it from the root of this repository:

```sh
npm install @livwerk/cli
npx livwerk run site/examples/ripple-lamp/main.livwerk.js --var peaks=5 --out lamp
```

Open `lamp/model.glb` in a glTF viewer, compare views in `lamp/sheet.png`, or read dimensions and checks in `lamp/report.json`.

**The API is unstable.** Pin your version and expect breaking changes.

[First model](https://livwerk.org/docs/first-model) · [CLI reference](https://livwerk.org/docs/command-line) · [Examples](site/examples/)

## Source build

This repository is the complete source of Livwerk. The Windows, macOS and npm binaries are built from it.

Build the CLI with `cargo build --locked --release -p engine-forge --bin livwerk`. Pictures and films render with Vulkan path tracing and a neural denoiser when the GPU supports ray queries, and on the CPU otherwise. The denoiser weights come from Intel Open Image Denoise under the [Apache License 2.0](gpu/src/oidn_small.LICENSE.txt). The web app needs a matching WebAssembly kernel and the villa viewer uses a separately generated scene cache.

## License

Livwerk is source-available, not OSI open source. It is dual-licensed under the Community License and a separate Commercial License.

The Community License permits commercial production up to **$10M in annual Group Revenue** (consolidated worldwide gross revenue). Above that, commercial production requires a Commercial License after any applicable 90-day transition. Learning, internal evaluation and noncommercial use have no revenue limit.

The examples in `site/examples`, the modeling guide in `apps/forge/src/guide` and the TypeScript declarations (`livwerk.d.ts`, `npm/index.d.ts`, `apps/forge/src/kit/*.d.ts`) are available under the [MIT License](LICENSE-MIT). Copy them into your own projects freely.

Your original model code and outputs are yours to license and sell without output royalties. See [LICENSE](LICENSE) for definitions and full terms.
