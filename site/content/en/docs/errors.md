---
title: Common errors
description: What the messages mean, with the original text so you can search for it.
section: reference
order: 3
---

Livwerk 0.10.0 prints errors in Chinese on the command line. This page groups them by meaning and quotes the original. Every message ends with the file and line, written `(在 lamp.livwerk.js 第 12 行)`: "in lamp.livwerk.js, line 12". A `hint` of `看 help kit place` means "see `livwerk help kit place`".

## Names and options

### Unknown option

```text
Error: box a 不认识 colour:有 mat、round、noise、grow、sym、segs、crease、float、through、grain
```

`box` does not know `colour`. The list after the colon is what it accepts. `look` and the placement methods report typos the same way. Colors belong in `.look({ color })`, not in the shape's options.

### Unknown part parameter

```text
Error: 零件 lamp 没有参数 heigth:有 height、radius、fins、wave、timber、lacquer
```

The part has no parameter called `heigth`. The valid names follow.

### Not defined

```text
ReferenceError: fetch is not defined
```

Check the spelling and the imports in the file named by the error. If `box` is missing, add `import { box } from "livwerk"` to that file. An import in another file does not carry over. Browser and Node APIs such as `fetch`, `window`, `process` and timers are not available in model scripts.

### No piece with that name

```text
Error: 没有叫 cup 的零件
```

`scene.get("cup")` found nothing. Names repeat as `cup#1`, `cup#2`, and pieces inside a group need the path: `table.cup`.

## Values

### Outside the range

```text
Error: 零件 lamp 的 height(Height of the light) 要 0.14 … 0.42 m,给的是 3
Error: --var h 要 0 … 1,给的是 3
Error: params 的 h 的默认值 要 0 … 1,给的是 2
```

"Must be between … and …, was given …". The third form means the default itself is outside `min` and `max`.

A `--var` name that the script does not declare is ignored without a message. If a flag seems to do nothing, check its spelling.

### Not a color

```text
Error: look 的颜色写 "#c9a56a" 或 [r, g, b](0 … 1),不是 "red"
```

Write `"#c0392b"`. Color names are not supported.

### Missing size or wrong call shape

```text
Error: box 没给尺寸
Error: cyl c 写成 cyl(名字, { radius: 0.1, height: 0.5 })
```

"No size given", and "write it as …". Round shapes take an object, boxes take a list.

### Old parameter syntax

```text
Error: params 的 h 换成具名的写法了,照抄:h: { value: 0.2, min: 0.1, max: 0.4, note: "h" }
```

Lists such as `h: [0.2, 0.1, 0.4]` are no longer accepted. The message contains the replacement to paste.

## Placement

### No tip or root

```text
Error: “a” 没有头和尾:tip、root、along 只有 cyl、limb、tube、rod 这些长条的零件才有
```

`.tip`, `.root` and `.along()` exist on long shapes only. For a box, use `.top` or `.front.slide({ up: "80%" })`.

### Circular placement

```text
Error: “a” 的位置绕了一圈又靠到自己身上
```

A rests on B and B rests on A. Give one of them a fixed position with `.at()`.

### Assembly does not fit

```text
Error: “m” 装不上,这 2 条打架,去掉或改掉其中一条就行:
  贴合 b.bottom ↔ a.top:别的都照办,它差 2000 毫米
  贴合 b.top ↔ a.bottom:别的都照办,它差 2000 毫米
```

"These two rules conflict; remove or change one." Each line says how far that rule misses, in millimeters, if the others are met.

### Hinge seat not perpendicular

```text
hinge 的 seat 第 1 面不和轴垂直:斜着的轴,.top 是朝天的那面,端面写 .tip(上端)、.root(下端)
```

The seat must be the end face of the axis. After `.lay("front")`, the end faces of a cylinder are `.tip` and `.root`, not `.front` and `.back`.

### No hole there

```text
Error: “a” 上没有孔:孔是 subtract 挖出来的
```

`.hole()` finds holes made by `.subtract()`, by the name of the cutter.

## Imports and packages

| Message | Meaning |
| --- | --- |
| `缺零件 x` | `part:x` was not found. Put it in `parts/x.livwerk.js` next to the script |
| `缺素材 x` | `asset:x` was not found in `assets/` |
| `读不了模块 …` | The imported file does not exist. Check the path and the extension |
| `没有找到包 x` | No workspace or installed package has that name. Install it, or check `workspaces` |
| `包 x 没有对外给 x/y` | The package does not export that path. Its `exports` are listed |
| `slots.knob 要 lamp.knob` | The replacement does not declare `provide: "lamp.knob"` |
| `slots.handle 未声明:可替换 knob` | The part has no slot called `handle`. The real ones follow |
| `内容和 livwerk.lock 记的不一样` | An installed file was changed. Reinstall, or accept with `livwerk lock` |
| `和 livwerk.lock 对不上` | Another version is installed than the one that was locked |
| `别人的代码只能读项目目录里的文件` | Foreign code tried to read outside the project |
| `别人的代码只能往 --out 里写` | Foreign code, or your own code in the same run, tried to write outside `--out` |
| `脚本里不能用 node:fs` | Node modules are not available |

See [Lock file and trust](/docs/lockfile-and-trust) for the last five.

## Repeatable results

```text
Error: Math.random 每次不一样:用 rand(n)(同一个 n 同一个值)
Error: 脚本里不能读日期时间(同一份脚本要出同一份字节)
```

Random numbers and the date would make each run different. Use `rand(n)`, with a different `n` for each thing you randomize.

## Time and memory

```text
连着算了 60 秒没停,当死循环停下了:停在 loop.livwerk.js 第 1 行。
```

The script ran for 60 seconds without finishing and was treated as an endless loop. Look at the line it names. If the work is real, raise `LIVWERK_JS_SECONDS`.

## No error, but no model

```text
0 件,0.0 秒。没写 --out,没存
```

"0 pieces, nothing saved because `--out` is missing." The script ran and made nothing: usually a function that is defined and never called.

Reports about floating or overlapping pieces are not errors. They are covered in [Checking and fixing](/docs/checking).
