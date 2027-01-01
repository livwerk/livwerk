# Model packages

A model can be an npm package of plain JavaScript source. Others import it by name, derive from it and never edit it.

Do not confuse three names: `"livwerk"` is the built-in modeling module and is never installed; `@livwerk/cli` is the npm package with the command; anything else, such as `@ada/ripple-lamp`, is somebody's model.

## Use one

```sh
npm install --ignore-scripts --save-exact @ada/ripple-lamp@1.0.0
livwerk inspect node_modules/@ada/ripple-lamp/lamp.livwerk.js --describe
```

`--describe` prints its parameters, ranges, presets and slots. Then:

```js
import { cyl } from "livwerk"
import RippleLamp from "@ada/ripple-lamp"

const stand = cyl("stand", { radius: 0.18, height: 0.04, mat: { color: "#6d4a30", rough: 0.5 } })
RippleLamp.derive({ height: 0.3, lacquer: "#193f46" })().on(stand)
```

The first run records version and content hash in `livwerk.lock`; commit it. After a deliberate update, accept the new version with `livwerk lock @ada/ripple-lamp`.

A package is code that runs. With the standalone CLI, a run that imports from `node_modules` can read only inside the project and write only inside `--out`; this is not a security sandbox. Do not add `--trust` unless the user asks for it. Check the license before redistributing a variation.

## Make one

```json
{
  "name": "@ada/ripple-lamp",
  "version": "1.0.0",
  "license": "MIT",
  "files": ["*.livwerk.js", "LICENSE"],
  "exports": { ".": "./lamp.livwerk.js", "./ball-knob": "./ball-knob.livwerk.js" }
}
```

The entry file exports a `part` card and a default function (see parts). Do not list `livwerk` in `dependencies`. Ask before running `npm publish`.

## Several packages in one repository

A root `package.json` with `"workspaces": ["packages/*"]` lets them import each other by name without installing. `"livwerk": { "entry": "./main.livwerk.js", "out": "./out" }` lets `livwerk run` work with no arguments.

## Send one file

`livwerk pack main.livwerk.js --out corner.livwerk.zip` bundles the script with everything it imports. `livwerk run corner.livwerk.zip --out out` builds it anywhere.
