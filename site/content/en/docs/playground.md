---
title: Use the Playground
description: Write, run, adjust and share models in the browser.
section: start
order: 3
---

The [Playground](/playground) is an editor and a 3D view in one page. Livwerk itself runs in your browser tab, compiled to WebAssembly. The first visit downloads the engine, and after that it starts from the browser's cache.

## The basics

It opens with an example and rebuilds the model shortly after you stop typing. Turn off **Run as I type** in the More menu if a model is heavy, and use the **Run** button.

Drag to orbit, right-drag to pan, scroll to zoom. Click a part of the model to jump to the line that made it. Double-click to frame it.

## Parameters

Everything declared with `params()` or `tune()` appears in the **Parameters** panel: sliders for ranges, menus for choices, pickers for colors. Dragging a control does not touch your source. When you like the result, **Write into source** makes the current values the new defaults.

## Problems and parts

**Problems** lists errors, and the parts that float, overlap or are hidden, with a suggested fix for each. [Checking and fixing](/docs/checking) explains them. **Parts** lists the pieces with their size and triangle count. **Console** shows what you print with `console.log()`.

## Files

A project can have as many files as you like, in folders. Import the modeling functions in each file that uses them, for example `import { box } from "livwerk"`. The Playground provides this built-in module without npm. For your own code, use relative paths, `part:` names or packages in `packages/` with a `workspaces` entry. Files can come from your computer: use **Import** or drop a ZIP on the page.

Your work is kept in this browser. It is not uploaded, and it is gone if you clear the site's data, so export anything you care about.

## Share and export

**Share** packs the whole project into a link. The source is inside the link itself and nothing is stored on a server. Large projects make links that some chat apps cut off. Send the ZIP instead.

**Export** gives you the model as a GLB, the project as a ZIP, or a picture. The ZIP runs on the command line without changes.

## What is different from the desktop

- One thread, no GPU. Expect builds to be slower. See [Performance](/docs/performance).
- No `render()` pictures and no video. The 3D view is a live preview.
- No npm packages, no imports from URLs, no dynamic `import()`.
- No access to files outside the project.

The modeling functions are the same, and a model built in both places has the same shape.

## Find your way

The gallery under **Examples** covers most of what these docs describe. Good ones to take apart:

- [Ripple lamp](/playground?example=ripple-lamp): a first look at parameters.
- [Vine clasp](/playground?example=vine-clasp): turn off the chains and change the leaf curl. Keep mesh detail at 1 while editing.
- [Bookcase](/playground?example=bookcase): dividing a space.
- [Desk lamp](/playground?example=desk-lamp): hinges.
- [Cottage](/playground?example=cottage): doors and windows that fit their openings.
- [Tide lamp](/playground?example=tide-lamp): one model, three editions.
