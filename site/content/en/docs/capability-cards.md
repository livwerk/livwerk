---
title: Capability cards
description: Find a part that fits, without running anyone's code.
section: packages
order: 5
---

A capability card is a JSON file that says what a part is: its parameters and ranges, the interface it provides, the slots it has, and which package it belongs to. You can search cards without executing the models they describe.

## Write a card

```sh
livwerk inspect ball-knob.livwerk.js --describe --card ball-knob.livwerk.json
```

```json file=ball-knob.livwerk.json
{
  "format": 1,
  "kind": "factory",
  "entry": "ball-knob.livwerk.js",
  "title": "Ball knob",
  "provide": "lamp.knob",
  "package": {
    "name": "@ada/ripple-lamp",
    "version": "1.0.0",
    "import": "@ada/ripple-lamp/ball-knob",
    "declaredLicense": "MIT"
  },
  "paramCount": 2,
  "params": {
    "metal": { "type": "color", "role": "hardware", "value": "#d9a662", "default": "#d9a662" },
    "size": { "type": "number", "unit": "m", "min": 0.008, "max": 0.02, "value": 0.012, "default": 0.012 }
  }
}
```

This is formatted and shortened; the real file is one line. The command runs the module to read its card, so use it on your own parts. It refuses to overwrite an existing file.

## Search a folder of cards

```sh
livwerk inspect cards --provide lamp.knob
livwerk inspect cards --provide lamp.knob --match size=0.05
```

The first lists every card that provides `lamp.knob`. The second also asks whether the part can be made 50 mm in `size`:

```json
{
  "provide": "lamp.knob",
  "match": { "size": 0.05 },
  "scanned": 2,
  "candidates": [
    { "card": "ball-knob.livwerk.json", "title": "Ball knob",
      "package": { "import": "@ada/ripple-lamp/ball-knob", … },
      "status": "incompatible", "param": "size", "reason": "max" }
  ]
}
```

It cannot: 50 mm is over the maximum. `import` is the string to write in your script.

## Ask what fits a slot

If you have a card for the model with the slot, let it write the query:

```sh
livwerk inspect cards --for ripple-lamp.livwerk.json --slot knob
```

Livwerk reads the slot's type and size requirements from that card and checks the other cards in the folder against them.

## Put a card in a bundle

```sh
livwerk pack lamp.livwerk.js --card ripple-lamp.livwerk.json --out ripple-lamp.livwerk.zip
livwerk inspect ripple-lamp.livwerk.zip --describe
```

When packing, Livwerk runs the source once and refuses the card if it does not match. When someone inspects the bundle, nothing is executed. The output says `Author card attached; source not verified`: the card came with the bundle and was not checked against the source.

## Limits

A card tells you that names and ranges agree. It does not prove that two parts meet cleanly, so look at the result. One search covers up to 128 cards in a single folder, up to 64 KB each.
