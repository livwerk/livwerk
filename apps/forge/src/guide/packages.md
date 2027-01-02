<!-- package; npm; shared parts; share parts; shared package -->
# Model packages

A model can be an npm package of plain JavaScript source: import it by name, derive from it, never edit it.

```
"livwerk"           the built-in modeling module, never installed
@livwerk/cli        the npm package with the command
@ada/ripple-lamp    somebody's model
```

## use: install, inspect, derive
<!-- lock; use somebody's model -->

```sh
npm install --ignore-scripts --save-exact @ada/ripple-lamp@1.0.0
livwerk inspect node_modules/@ada/ripple-lamp/lamp.livwerk.js --describe
```

`--describe` prints parameters, ranges, presets and slots. Then:

```js
import { cyl } from "livwerk"
import RippleLamp from "@ada/ripple-lamp"

const stand = cyl("stand", { radius: 0.18, height: 0.04, mat: { color: "#6d4a30", rough: 0.5 } })
RippleLamp.derive({ height: 0.3, lacquer: "#193f46" })().on(stand)
```

- The first run records version and content hash in `livwerk.lock`; commit it. After a deliberate update: `livwerk lock @ada/ripple-lamp`.
- A package is code that runs. In the standalone CLI it reads only inside the project and writes only inside `--out`; this is not a security sandbox.
- No `--trust` unless the user asks for it. Check the license before redistributing a variation.

## make: publish your own
<!-- publish my model -->

```json
{
  "name": "@ada/ripple-lamp",
  "version": "1.0.0",
  "license": "MIT",
  "files": ["*.livwerk.js", "LICENSE"],
  "exports": { ".": "./lamp.livwerk.js", "./ball-knob": "./ball-knob.livwerk.js" }
}
```

The entry file exports a `part` card and a default function: `help parts files`. Do not list `livwerk` in `dependencies`. Ask before running `npm publish`.

## release: when a new version breaks models
<!-- publish; new version -->

`livwerk registry` compares each part with the registry file it replaces. Removed or tighter parameters, slots, presets, mounting holes, joints, goals or piece names need a new major version; otherwise nothing is written. `--against owner/repo` compares with a published one, `--against none` skips it.

`livwerk update` lists the same differences and stops at breaking ones until you add `--breaking`. `livwerk inspect <file> --describe --contract` prints what is compared. To move placed parts to a new version: `help interfaces replace`.

## workspace: several packages in one repository
<!-- two models share the same parts -->

Root `package.json` with `"workspaces": ["packages/*"]`: they import each other by name without installing. `"livwerk": { "entry": "./main.livwerk.js", "out": "./out" }` lets `livwerk run` work with no arguments.

## zip: send one file
<!-- pack; send a model; example does not run alone -->

`livwerk pack main.livwerk.js --out corner.livwerk.zip` bundles the script with its imports. `livwerk run corner.livwerk.zip --out out` builds it anywhere.
