"use strict";
(() => {
  API.style("realistic", {
    api: 1, title: "Realistic", note: "path traced, large soft key, shallow focus, film response",
    light: {
      lamps: [{ from: { left: 58, up: 38 }, color: "#ffe6c8", power: 3.1, size: 13, focus: 0.5 }, { from: { right: 128, up: 28 }, color: "#a9c4f0", power: 1.5, size: 16, aspect: 1.6 }, { from: { right: 50, up: 16 }, color: "#8fa6c6", power: 0.14, size: 36 }],
      sky: { top: "#59616e", horizon: "#4a4744", ground: "#2b2826", strength: 0.62 }, floor: { color: "#5d564f", rough: 0.42, shine: 0.7 }, back: { top: "#26262a", horizon: "#575049" },
      fog: 0.5, blur: 0.012, lens: 70, glow: 3.4, display: { exposure: 0.95, contrast: 1.36, white: 12, saturation: 1.1, bloom: 0.05, vignette: 0.3, grain: 0.05 },
    },
    shade: { model: "trace" },
    params: { warmth: { value: 0, min: -1, max: 1, note: "cool to warm", to: "light.display.temp" }, blur: { value: 0.012, min: 0, max: 0.1, note: "depth of field", to: "light.blur" }, exposure: { value: 0.95, min: 0.1, max: 4, to: "light.display.exposure" } },
    presets: { daylight: { "light.sky.strength": 1.6, "light.back.top": "#8fb0d0", "light.back.horizon": "#dfe6ea", "light.floor.color": "#b9b4aa", exposure: 0.62 } },
  });
  API.style("anime", {
    api: 1, title: "Anime", note: "flat light and shade with a hard edge, colored ink lines, painted sky",
    light: { lamps: [{ from: { left: 46, up: 48 }, color: "#fff4e0", power: 2, size: 1 }] },
    shade: { model: "cel", tones: 3, simplify: 5, chroma: 1.18, light: 0.04, gloss: 1, metal: 1, rim: 0.6, rim_width: 3, rim_color: "#fffaf0", edge_warmth: 0.6 },
    shadow: { color: "#5b57d6", tint: 0.42, dark: 0.74, deep: 0.82, edge: 0.1, soft: 0.012, contact: 0.5, reach: 0.1 },
    line: { width: 2.3, color: "#1c1626", inner: 0.55, crease: 40, wobble: 0.28, light: 0.7, trace: 0.6 },
    back: { top: "#3f8fe0", horizon: "#cfeefa", floor: "#f6efe2", clouds: 0.8, cloud: "#ffffff", cloud_shade: "#b9d6f2", pool: 1.5, pool_shade: 0.3, pool_turn: 24 },
    post: [{ pass: "bloom", amount: 0.28, at: 0.72, radius: 16 }, { pass: "grade", shadows: "#3c4ac8", highlights: "#ffe2b0", split: 0.06, contrast: 1.02 }],
    params: { line: { value: 2.3, min: 0, max: 8, note: "ink line width in pixels at 720p", to: "line.width" }, shade: { value: 0.7, min: 0.3, max: 1, note: "brightness of the shaded side", to: "shadow.dark" }, clouds: { value: 0.8, min: 0, max: 1, to: "back.clouds" }, windowlight: { value: 0.3, min: 0, max: 1, note: "shade around the window light on the floor; 0 removes it", to: "back.pool_shade" }, glow: { value: 0.28, min: 0, max: 1, to: "post.bloom.amount" } },
    presets: {
      dusk: { "back.top": "#4a4a9e", "back.horizon": "#ffb98a", "back.floor": "#f0c8a8", "back.cloud": "#ffd9b8", "back.cloud_shade": "#b277a8", "shadow.color": "#5a2f8a", "shadow.tint": 0.5, shade: 0.58, glow: 0.45, "light.lamps": [{ from: { left: 78, up: 20 }, color: "#ffc890", power: 2, size: 1 }] },
      plain: { clouds: 0, "back.top": "#f4f1ea", "back.horizon": "#f4f1ea", "back.floor": "#f4f1ea", "back.pool": 0 },
    },
  });
  API.style("illustration", {
    api: 1, title: "Illustration", note: "gouache strokes over a loose wash on toothed paper, pencil contours",
    light: { lamps: [{ from: { left: 52, up: 46 }, color: "#fff0d8", power: 2, size: 8 }] },
    shade: { model: "paint", tones: 5, simplify: 3, chroma: 1.06, steps: 3, warm: "#f2c883", unify: 0.08, brush: 1, detail: 1, jitter: 1, hold: 3 },
    shadow: { color: "#4d5386", dark: 0.44, strength: 0.72, spread: 0.09, reach: 0.3 },
    line: { width: 1.7, color: "#3a2a2b", inner: 0.7, crease: 34, wobble: 0.6, light: 0.9, strength: 0.8, loose: 1 },
    back: { paper: "#f3ead9", wash: "#b9d0cc", wash2: "#eccba0", strength: 0.75, room: 1.35, grain: 1, tooth: 1 },
    params: { brush: { value: 1, min: 0.3, max: 3, note: "stroke size", to: "shade.brush" }, detail: { value: 1, min: 0, max: 2, note: "how much is worked out with the small brush", to: "shade.detail" }, pencil: { value: 0.8, min: 0, max: 1, to: "line.strength" }, wash: { value: 0.75, min: 0, max: 1, note: "strength of the background wash", to: "back.strength" } },
    presets: { sketch: { wash: 0.35, detail: 0.2, brush: 1.6, pencil: 1, "line.loose": 2.2 }, night: { "back.wash": "#4f6a9a", "back.wash2": "#6a5a8e", "shadow.color": "#2b3160", "shade.warm": "#b8c4f0", wash: 1 } },
  });
})();
