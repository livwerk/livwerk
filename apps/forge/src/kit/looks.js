"use strict";
(() => {
  const K = globalThis.__kit;
  const { V } = K;
  const rgb = (c, k = 1) => (typeof c === "string" ? [1, 3, 5].map((i) => (parseInt(c.slice(i, i + 2), 16) / 255) ** 2.2) : c).map((x) => x * k);

  const snownight = (s) => {
    const moon = s.toward(s.key ?? { left: 142, up: 33 }), haze = [0.03, 0.046, 0.1];
    return {
      lamps: [{ to: moon, rgb: rgb([0.42, 0.58, 1], 0.2 * s.light), size: 1.5 }, { to: s.toward({ left: 38, up: 26 }), rgb: rgb([1, 0.8, 0.58], 0.34 * s.light), size: 30, focus: 0.35 }],
      sky: { top: rgb([0.026, 0.042, 0.1], s.light), rim: rgb([0.06, 0.08, 0.15], s.light), ground: rgb([0.04, 0.046, 0.07], s.light) },
      back: { top: [0.0032, 0.0075, 0.026], rim: haze, stars: 1, cloud: 0.34, moon, moon_rgb: [1.5, 1.62, 1.8], moon_size: 0.85 },
      fog: { density: Math.max(0.0018, 0.2 / s.wide) * s.fog, start: Math.max(s.far * 0.3, Math.min(s.far + s.wide * 0.4, s.wide * 6)), rgb: haze, low: 0.006 * s.fog, height: s.low, falloff: 2.6, patch: 0.4, air: 0.0014 * s.fog },
      floor: { at: [s.mid[0], s.low, s.mid[2]], reach: s.wide * 60, rgb: [0.3, 0.36, 0.5], rough: 0.85, spec: 0.25 },
      glow: { gain: 5.5 * s.glow },
      snow: { amount: 0.55 * s.snow, size: 0.011, wind: [0.42, -1.1, 0.16], sky: [0.03, 0.045, 0.085], moon: [0.03, 0.04, 0.07] },
      display: { exposure: 1.32, contrast: 1.24, white: 14, saturation: 1.14, bloom: 0.11, vignette: 0.3, grain: 0.05, auto: 0.12, auto_range: [0.85, 1.3] },
    };
  };

  const studio = (s) => {
    const back = rgb(s.back ?? "#d8d2c8"), lit = V.mul(back, 1.02);
    return {
      lamps: [
        { to: s.toward(s.key ?? { left: 48, up: 42 }), rgb: rgb([1, 0.95, 0.88], 1.7 * s.light), size: 17, focus: 0.4 },
        { to: s.toward({ right: 62, up: 20 }), rgb: rgb([0.78, 0.88, 1], 0.32 * s.light), size: 34 },
        { to: s.toward({ right: 152, up: 46 }), rgb: rgb([1, 0.97, 0.93], 0.9 * s.light), size: 13, aspect: 1.8 },
      ],
      sky: { top: rgb([0.5, 0.51, 0.53], s.light), rim: V.mul(back, 0.42 * s.light), ground: V.mul(back, 0.24 * s.light) },
      back: { top: V.mul(back, 0.7), rim: lit },
      floor: { at: [s.mid[0], s.low, s.mid[2]], reach: s.wide * 60, rgb: V.mul(back, 0.86), rough: 0.5, spec: 0.7 },
      fog: { density: 0.75 / s.wide * s.fog, start: s.far + s.wide * 0.9, rgb: lit },
      glow: { gain: 3.2 * s.glow },
      display: { exposure: 0.8, contrast: 1.32, white: 9, saturation: 1.14, bloom: 0.035, vignette: 0.24, grain: 0.04 },
    };
  };

  const ground = (s, c, more) => ({ at: [s.mid[0], s.low, s.mid[2]], reach: s.wide * 60, rgb: c, rough: 0.6, spec: 0.5, ...more });
  const isometric = (s) => {
    const back = rgb(s.back ?? "#e4e9ee");
    return {
      lamps: [{ to: s.toward(s.key ?? { left: 38, up: 50 }), rgb: rgb([1, 0.96, 0.9], 1.9 * s.light), size: 7 }, { to: s.toward({ right: 60, up: 30 }), rgb: rgb([0.8, 0.88, 1], 0.4 * s.light), size: 40 }],
      sky: { top: rgb([0.74, 0.78, 0.84], s.light), rim: V.mul(back, 0.62 * s.light), ground: V.mul(back, 0.4 * s.light) },
      back: { top: back, rim: back }, floor: ground(s, V.mul(back, 0.94), { spec: 0 }), glow: { gain: 2.6 * s.glow },
      display: { exposure: 0.74, contrast: 1.24, white: 10, saturation: 1.24, bloom: 0.02 },
    };
  };
  const clay = (s) => {
    const back = rgb(s.back ?? "#d8cfc5");
    return {
      ...studio({ ...s, back: s.back ?? "#d8cfc5" }), mats: { rgb: rgb("#cdb9a4"), rough: 0.86 }, glow: { gain: 0 },
      lamps: [{ to: s.toward(s.key ?? { left: 55, up: 40 }), rgb: rgb([1, 0.96, 0.9], 1.5 * s.light), size: 24, focus: 0.3 }, { to: s.toward({ right: 120, up: 35 }), rgb: rgb([0.86, 0.92, 1], 0.6 * s.light), size: 30 }],
      sky: { top: rgb([0.62, 0.62, 0.64], s.light), rim: V.mul(back, 0.5 * s.light), ground: V.mul(back, 0.3 * s.light) },
      display: { exposure: 0.84, contrast: 1.28, white: 8, saturation: 0.96, bloom: 0.02, vignette: 0.2, grain: 0.03 },
    };
  };
  const miniature = (s) => {
    const back = rgb(s.back ?? "#c9d3cf");
    return {
      ...studio({ ...s, back: s.back ?? "#c9d3cf" }),
      lamps: [{ to: s.toward(s.key ?? { left: 52, up: 40 }), rgb: rgb([1, 0.9, 0.74], 2.4 * s.light), size: 5 }, { to: s.toward({ right: 70, up: 26 }), rgb: rgb([0.7, 0.85, 1], 0.36 * s.light), size: 34 }],
      sky: { top: rgb([0.5, 0.58, 0.7], s.light), rim: V.mul(back, 0.45 * s.light), ground: V.mul(back, 0.25 * s.light) },
      glow: { gain: 4 * s.glow }, display: { exposure: 0.8, contrast: 1.42, white: 9, saturation: 1.42, bloom: 0.06, vignette: 0.3, grain: 0.03 },
    };
  };
  const cinematic = (s) => {
    const haze = rgb(s.back ?? [0.062, 0.05, 0.052]);
    return {
      lamps: [{ to: s.toward(s.key ?? { left: 118, up: 15 }), rgb: rgb([1, 0.56, 0.26], 5.2 * s.light), size: 3 }, { to: s.toward({ right: 48, up: 34 }), rgb: rgb([0.26, 0.52, 0.8], 0.42 * s.light), size: 40 }],
      sky: { top: rgb([0.045, 0.085, 0.13], s.light), rim: rgb([0.17, 0.13, 0.12], s.light), ground: rgb([0.03, 0.03, 0.034], s.light) },
      back: { top: [0.01, 0.024, 0.042], rim: V.mul(haze, 1.6) }, floor: ground(s, [0.05, 0.052, 0.056], { rough: 0.4, spec: 1 }),
      fog: { density: 0.5 / s.wide * s.fog, start: s.far + s.wide * 0.5, rgb: haze, low: 0.12 / s.wide * s.fog, height: s.low, falloff: 2 / s.wide, patch: 0.3, air: 0.03 / s.wide * s.fog },
      glow: { gain: 6 * s.glow }, display: { exposure: 1.12, contrast: 1.46, white: 13, saturation: 1.12, bloom: 0.13, vignette: 0.42, grain: 0.1 },
    };
  };
  const architecture = (s) => {
    const rim = rgb(s.back ?? "#dfeaf3");
    return {
      lamps: [{ to: s.toward(s.key ?? { left: 48, up: 38 }), rgb: rgb([1, 0.92, 0.78], 4.8 * s.light), size: 0.7 }],
      sky: { top: rgb([0.3, 0.5, 0.9], 0.8 * s.light), rim: rgb([0.66, 0.78, 0.92], 0.66 * s.light), ground: rgb([0.34, 0.33, 0.3], s.light) },
      back: { top: rgb("#4f8fd0"), rim }, floor: ground(s, rgb("#a3a08f"), { rough: 0.9, spec: 0.3 }),
      fog: { density: 0.16 / s.wide * s.fog, start: s.far + s.wide * 3, rgb: rim }, glow: { gain: 2 * s.glow },
      display: { exposure: 0.62, contrast: 1.3, white: 12, saturation: 1.12, bloom: 0.03, vignette: 0.08 },
    };
  };
  const toon = (s) => {
    const back = rgb(s.back ?? "#cfe6ea");
    return {
      lamps: [{ to: s.toward(s.key ?? { left: 42, up: 46 }), rgb: rgb([1, 0.96, 0.86], 1.35 * s.light), size: 0.5 }],
      sky: { top: rgb([0.56, 0.6, 0.74], s.light), rim: rgb([0.56, 0.6, 0.74], s.light), ground: rgb([0.56, 0.6, 0.74], s.light) },
      back: { top: V.mul(back, 0.94), rim: back }, floor: ground(s, [0.8, 0.8, 0.8]), toon: { bands: 3, outline: 2.4, line: [0.016, 0.012, 0.022] }, display: { exposure: 1.14 },
    };
  };
  const blueprint = (s) => ({ lamps: [], sheet: { paper: rgb(s.back ?? "#17417c"), ink: [0.93, 0.965, 1], title: s.title, parts: K.names().length }, display: { exposure: 1 } });

  const soft = (part) => (cam, s, view) => {
    if (view.f !== undefined) return {};
    const c = [...cam], d = view.focus === undefined ? V.dot(V.sub(s.mid, c.slice(0, 3)), c.slice(3, 6)) : c[10], deep = s.wide * 0.6;
    [c[10], c[11]] = [d, part * c[9] * d * (d + deep) / deep];
    return { cam: c };
  };
  const flat = (cam, s) => {
    const c = [...cam], back = s.wide * 4;
    [0, 1, 2].forEach((k) => { c[k] -= c[k + 3] * back; });
    c[11] = 0;
    return { cam: c, ortho: cam[9] * cam[10] };
  };
  const upright = (cam) => {
    const c = [...cam], w = Math.hypot(c[3], c[5]);
    if (w < 0.5) return {};
    const lean = c[4] / w;
    [c[3], c[4], c[5], c[6], c[7], c[8]] = [c[3] / w, 0, c[5] / w, 0, 1, 0];
    return { cam: c, shift: [0, -lean / c[9]] };
  };
  K.LOOKS = {
    studio: { set: studio }, snownight: { set: snownight }, clay: { set: clay },
    miniature: { set: miniature, view: { from: { left: 30, up: 30 }, lens: 85 }, lens: soft(0.02) },
    isometric: { set: isometric, view: { from: { left: 45, up: 35.264 } }, lens: flat },
    cinematic: { set: cinematic, view: { from: { left: 28, up: 6 }, lens: 60 }, size: [1920, 804], lens: soft(0.006) },
    architecture: { set: architecture, view: { from: { left: 34, up: 5 }, lens: 28 }, lens: upright },
    toon: { set: toon }, blueprint: { set: blueprint },
  };
})();
