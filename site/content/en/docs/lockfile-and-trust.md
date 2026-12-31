---
title: Lock file and trust
description: What livwerk.lock guarantees, and what other people's code may do.
section: packages
order: 4
---

## livwerk.lock

The first time a script imports an installed package, Livwerk writes `livwerk.lock` next to the `node_modules` folder it came from:

```json file=livwerk.lock
{
  "@ada/ripple-lamp": {
    "sha256": "ca8e4caadefbd8a462fe6f97a28f0d4799c2f6cc36de8da39bc56c097d1932d1",
    "version": "1.0.0"
  }
}
```

The hash covers every file in the package. Packages it depends on are listed under `needs` with their own hashes. On each run Livwerk compares what is installed with what is recorded, and stops when they differ:

```text
库 @ada/ripple-lamp 1.0.0 的内容和 livwerk.lock 记的不一样,有文件被改过。
重装:删掉 node_modules/@ada/ripple-lamp 再 bun install;认现在装的:livwerk lock @ada/ripple-lamp
```

"The contents of @ada/ripple-lamp 1.0.0 do not match livwerk.lock; a file was changed. To reinstall, delete the folder and run bun install. To accept what is installed, run livwerk lock."

- `livwerk lock <name>` accepts the installed version of one package.
- `livwerk lock` accepts all of them.

Your package manager's lock file records where a package came from. `livwerk.lock` records what the model was actually built from. Commit both.

Workspace packages are your own source and are not locked.

## What foreign code may do

These limits describe the standalone CLI. They do not cover npm install scripts. The Node.js host in `@livwerk/cli` is not a sandbox; use it only with trusted projects and dependencies.

Code is foreign if it comes from `node_modules` or from a `.livwerk.zip`. As soon as a run includes any, these limits apply to the whole run:

| Action | Allowed |
| --- | --- |
| Compute and build geometry | Yes |
| Read files in the project folder | Yes |
| Read files elsewhere | No |
| Write files | Only inside `--out` |
| Make videos, use game engine commands | No |
| Run TypeScript sources | No, ship `.js` |

An attempt outside the limits stops the run:

```text
"code": "fenced",
"hint": "确认来源可信,再加 --trust 重跑",
"msg": "库 peek 里出错:Error: file.load 出错(fenced):别人的代码只能读项目目录里的文件,不能碰 E:/…/model.glb"
```

"Foreign code may only read files in the project folder." The hint says to rerun with `--trust` if you trust the source.

The limits cover your own code too. For example, after `import { livwerk } from "livwerk"`, a call to `livwerk.file.save({ path: "part.stl" })` outside `--out` is refused if the same run imports an installed model. Save into the `--out` folder instead.

## --trust

```sh
livwerk run main.livwerk.js --trust --out out
```

`--trust` lifts the limits for one run. It is not remembered. Review the package and its dependencies first. Do not use `--trust` just to silence an error.

## What scripts can never do

With or without `--trust`, scripts have no network or process APIs, no `Math.random` and no clock. Imports of `node:fs`, `node:http` and similar are refused:

```text
脚本里不能用 node:fs(读写磁盘)
```

That also applies to npm libraries. Pure computation works. We ran `simplex-noise`, for example, without changes.

The limits reduce what a careless or hostile model can reach. They are not a security audit, and they have not been reviewed by a third party. Treat packages from strangers with the usual care.

## In the Playground

Everything runs inside your browser tab. The Playground does not install npm packages. Workspace packages that are part of the project work.
