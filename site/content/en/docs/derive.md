---
title: Derive and theme
description: Change an imported model without editing it.
section: packages
order: 3
---

A part is a factory: a function that builds a piece. `.derive()` and `.theme()` are methods of that factory. They return a new factory and leave the original alone. Import the parts themselves; this example calls no Kit functions.

```js
import Lamp from "./lamp.livwerk.js"
import PetalDial from "./petal-dial.livwerk.js"

const Porcelain = Lamp.derive({
  timber: "#c79568",
  lacquer: "#193f46",
  slots: { dial: PetalDial },
})
const Dusk = Lamp.theme({ wood: "#5a3136", accent: "#3d2036", hardware: "#e0a06a" })
```

![Three editions of the same lamp: walnut, porcelain and dusk](/docs/derive-1.webp)

[The whole project is in the Playground](/playground?example=tide-lamp).

## Other defaults

`Lamp.derive({ width: 1.4 })` sets a new default for a lamp with a `width` parameter. Callers can still pass their own value, and the original limits still apply.

## Other parts

A model lists the places where a part can be replaced:

```js
export const part = {
  name: "Tide lamp",
  slots: { dial: { type: "lighting.dial", note: "Seats on its bottom center, 48 mm across at most" } },
  params: { … },
}

export default ({ width }, { dial = MoonDial }) => { … }
```

A replacement has to declare the same interface with `provide: "lighting.dial"`. Without it, `derive` refuses:

```text
Error: Part lamp slots.knob requires lamp.knob, peek does not declare an interface; use a factory declaring part.provide: "lamp.knob" instead
```

The type string is an agreement between authors. Livwerk compares the strings and does not check the geometry, so write down in `note` what the replacement must respect: where its origin is, how large it can be.

A slot can also ask for a size:

```js
slots: { handle: { type: "furniture.handle.twoPin", match: { span: 0.128 } } }
```

When someone plugs in a handle whose `span` parameter is adjustable, it is set to 128 mm. A handle that cannot reach that value is rejected.

Several slots can share a default. With `fallback: "handle"`, a drawer uses whatever is in `handle` unless its own slot is filled. Both slots must ask for the same `type` and `match`.

## Reach into a slot

Once a slot has been filled with `derive`, you can adjust the part inside it without importing that part. Name the slot as the second argument:

```js
import Entry from "@lin/entry-cabinet"

const Wide = Entry.derive({ span: 0.16 }, { slot: "handle" })
const Black = Entry.theme({ hardware: "#202832" }, { slot: "handle" })
```

Here the author of `Entry` filled the `handle` slot, and we change that handle's span or color. A slot that still uses the default from the function body cannot be reached this way. Fill it first.

## Themes

`theme` changes colors by role instead of by parameter name. If authors use the same few roles, one theme works across models from different people. The examples on this site use `wood`, `accent`, `hardware` and `stone`.

```js
params: { timber: { value: "#994b30", role: "wood" } }
```

A theme only affects the factory you call it on. It does not reach into the slots, so give them their own.

## A chain of editions

A derived factory is a factory. Export it, and the next person can derive from yours:

```js file=tram.livwerk.js
import Bench from "@lin/tideline"
import Loop from "./loop.livwerk.js"

export default Bench.derive({
  timber: "#efc987",
  edge: "#962d28",
  slots: { support: Loop },
})
```

This is a complete package entry. List `@lin/tideline` in the package dependencies. Yu can pick up improvements by updating that dependency and reviewing the [lock file](/docs/lockfile-and-trust).
