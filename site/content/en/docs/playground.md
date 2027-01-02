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

The examples of the gallery open as finished models, so you can look around and play their motion while the engine loads in the background. Your first change builds the model in your browser.

After a change you see a draft first, then the full model with its checks. Generated textures are limited to 1024 pixels while you work, and sharpened when you pause for a few seconds. **Export** always uses their full size.

## Parameters

Everything declared with `params()` or `tune()` appears in the **Parameters** panel: sliders for ranges, menus for choices, pickers for colors. Dragging a control does not touch your source. When you like the result, **Write into source** makes the current values the new defaults.

## Problems and parts

**Problems** lists errors, and the parts that float, overlap or are hidden, with a suggested fix for each. [Checking and fixing](/docs/checking) explains them. **Parts** lists the pieces with their size and triangle count. **Console** shows what you print with `console.log()`.

## Files

A project can have as many files as you like, in folders. Import the modeling functions in each file that uses them, for example `import { box } from "livwerk"`. The Playground provides this built-in module without npm. For your own code, use relative paths, `part:` names or packages in `packages/` with a `workspaces` entry. Files can come from your computer: use **Import** or drop a ZIP on the page.

Your work is kept in this browser. It is not uploaded, and it is gone if you clear the site's data, so export anything you care about.

## Share and export

**Share** packs the whole project into a link. The source is inside the link itself and nothing is stored on a server. Large projects make links that some chat apps cut off. Send the ZIP instead.

**Export** gives you the model as a GLB, the project as a ZIP, or a picture of the current view. The ZIP runs on the command line without changes.

Two more entries make finished output in the browser:

- **Render image** draws the pictures your script asks for with `render()`. A script without one gets a studio picture. Several pictures arrive as a ZIP.
- **Render video from shots** turns the `shot()` calls in your script into an MP4, or a WebM if the browser cannot encode H.264.

Both run on your processor and can take minutes. Keep the tab open, or press **Stop** to cancel. [Rendering](/docs/rendering) covers the settings and the limits.

## What is different from the desktop

- Up to eight threads, and no GPU for builds or renders. Expect both to be slower. See [Performance](/docs/performance).
- `render()` and `shot()` do nothing while you edit. The 3D view is a live preview, and **Export** makes the finished pictures and video.
- Video has no HDR, no soundtrack and no fades between shots.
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
