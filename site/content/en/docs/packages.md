---
title: Model packages
description: Publish a code model on npm, pin a version and derive your own edition.
section: packages
order: 1
---

You can publish your own Livwerk model on npm as JavaScript source. Give it a `package.json`, a version and a public entry point. Another model can import the package by name and export a variation:

```js
import Chest from "@lin/chest"

export default Chest.derive({ timber: "#6b442c", width: 0.8 })
```

`Chest.derive` changes the defaults without editing the original. It is a method of the imported part, so this file needs no Kit functions. The names `@lin/chest` and `@ada/ripple-lamp` are examples, not packages to look up on npm.

![Three chests of drawers from one part: painted fronts with cup handles, plain oak with bar handles, and dark walnut with drop handles](/docs/packages-1.webp)

All three come from one chest. The left and right ones each replace the color and the handle, and the original file stays as it is. [Open it in the Playground](/playground?example=drawer-chest).

## What to install

- `"livwerk"` is the **built-in modeling module**. Each file that calls Kit functions must import them explicitly, for example `import { box, group } from "livwerk"`. Do not install `livwerk` or list it in `dependencies`.
- `@livwerk/cli` is the npm package for the **command-line tool**. It supplies the `livwerk` command, not the modeling functions.
- `@ada/ripple-lamp` is a **model package**. On the desktop, install a published model in your project or use a local workspace. The Playground supports workspace packages but does not install from npm.

## Make one

Here is the manifest for the [lamp and its replaceable knob](/docs/package-tutorial). Use your own npm scope and package name.

```json file=package.json
{
  "name": "@ada/ripple-lamp",
  "version": "1.0.0",
  "license": "MIT",
  "files": ["*.livwerk.js", "LICENSE"],
  "exports": {
    ".": "./lamp.livwerk.js",
    "./ball-knob": "./ball-knob.livwerk.js"
  }
}
```

- `files` selects what to ship. Include any local modules and assets the model needs. `exports` selects the public import paths: `@ada/ripple-lamp` and `@ada/ripple-lamp/ball-knob`. Use `imports` for internal `#aliases`. Neither field hides files in the archive.
- The entry file should be a part: it exports a `part` card and a default function. That gives users parameters, presets and slots.
- Set `license` to the license you chose and include its text in `LICENSE`. This example uses MIT. Choose the model license separately from the license for the tool. Spell out what others may do with the source, bundled assets and generated models. Only distribute material you have permission to share.
- Write plain `.js`. TypeScript in an installed package only runs with `--trust`.

## Publish a version

From the package folder, preview the files, then publish if you intend to make the source public:

```sh
npm pack --dry-run --ignore-scripts
npm publish --access public
```

Use a new version for each release. For example, use `1.0.1` for a compatible fix, `1.1.0` for an optional new parameter and `2.0.0` if you remove a public slot. Document the Livwerk version the model needs separately from the model's own version.

## Install and derive

In the consuming project, substitute the publisher's actual name and version. Review the package and its dependencies before running them:

```sh
npm install --ignore-scripts --save-exact @ada/ripple-lamp@1.0.0
```

```js file=main.livwerk.js
import { cyl } from "livwerk"
import RippleLamp from "@ada/ripple-lamp"

const DuskLamp = RippleLamp.derive({ height: 0.3, lacquer: "#193f46" })
const stand = cyl("stand", { radius: 0.18, height: 0.04 })
DuskLamp().on(stand)
```

To share a derived part, export the new factory from its own package and list the original package in `dependencies`. You can also replace a slot or change colors by role. See [Derive and theme](/docs/derive). Check the original license before redistributing a variation and keep any required notices. Neither `.derive()` nor `livwerk pack` grants redistribution rights.

A model project, as opposed to a library, can add a `livwerk` section:

```json
{
  "name": "reading-corner",
  "private": true,
  "livwerk": { "entry": "./main.livwerk.js", "out": "./out", "budget": "web", "render": "studio" }
}
```

Those four keys are the only ones allowed. With `entry` set, `livwerk run` in that folder needs no arguments.

## Work on several at once

Put packages in one repository with `workspaces`:

```json file=package.json
{
  "private": true,
  "workspaces": ["packages/*"],
  "livwerk": { "entry": "./main.livwerk.js" }
}
```

Every package under `packages/` can import the others by name, with no install step. A path such as `../lamps/packages/*` shares packages with another project. `livwerk run @yu/tram` runs one of them.

## Send a model as one file

```sh
livwerk pack main.livwerk.js --out corner.livwerk.zip
livwerk run corner.livwerk.zip --out out
```

The bundle contains the script, local modules, parts, assets, the lock file and the files used from installed packages. It is treated as foreign code when it runs, so the fence applies.

## Review code and updates

An npm model is executable code. npm installation happens outside Livwerk; `--ignore-scripts` skips install scripts but does not stop the model running when imported. Keep sensitive files out of the project. Use `@livwerk/cli` only for trusted projects.

In the standalone CLI, importing from `node_modules` or running a `.livwerk.zip` limits the **whole run** to reading inside the project and writing inside `--out`. Workspace code is treated as your own. `--trust` lifts the restrictions for one run. These limits are not a security sandbox. You can search [capability cards](/docs/capability-cards) without running model code.

Commit `package.json`, `package-lock.json` and `livwerk.lock`. On first import, Livwerk records the installed version and content hash. This detects later changes but does not establish that the original code was safe. After installing an update, review the changes before accepting them with `livwerk lock @ada/ripple-lamp`. See [Lock file and trust](/docs/lockfile-and-trust).

Next: [make a package, install it and remix it](/docs/package-tutorial).
