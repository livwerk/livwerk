"use strict";
(() => {
  const { V } = K, VERSION = 1, packs = new Map();
  const rgb = (c) => (typeof c === "string" ? [1, 3, 5].map((i) => { const x = parseInt(c.slice(i, i + 2), 16) / 255; return x <= 0.04045 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4; }) : c);
  const N = (lo, hi) => ({ lo, hi }), C = "color", T = "angles";
  const FORM = {
    light: { lamps: "lamps", sky: { top: C, horizon: C, ground: C, strength: N(0, 20) }, floor: { color: C, rough: N(0, 1), shine: N(0, 1) }, back: { top: C, horizon: C }, lens: N(10, 400), blur: N(0, 0.2), glow: N(0, 50), fog: N(0, 10), display: { exposure: N(0, 20), contrast: N(0, 4), white: N(1, 100), saturation: N(0, 4), bloom: N(0, 1), vignette: N(0, 1), grain: N(0, 1), temp: N(-1, 1), lift: N(0, 1) } },
    shade: { model: ["trace", "cel", "paint"], tones: N(0, 8), simplify: N(0.5, 64), chroma: N(0, 3), light: N(0, 1), gloss: N(0, 1), metal: N(0, 2), rim: N(0, 1), rim_width: N(0, 30), rim_color: C, edge_warmth: N(0, 2), aa: N(1, 4), warm: C, steps: N(1, 12), unify: N(0, 1), brush: N(0.1, 6), detail: N(0, 2), glass: N(0, 1), jitter: N(0, 4), hold: N(1, 12) },
    shadow: { color: C, tint: N(0, 1), dark: N(0, 1), deep: N(0, 1), edge: N(-1, 1), soft: N(0.001, 1), contact: N(0, 1), reach: N(0, 2), rays: N(0, 256), spread: N(0, 1), strength: N(0, 1) },
    line: { width: N(0, 30), color: C, inner: N(0, 3), crease: N(1, 180), wobble: N(0, 1), light: N(0, 1.5), trace: N(0, 1), strength: N(0, 1), loose: N(0, 8) },
    back: { top: C, horizon: C, floor: C, clouds: N(0, 1), cloud: C, cloud_shade: C, pool: N(0, 10), pool_shade: N(0, 1), pool_turn: N(-360, 360), paper: C, wash: C, wash2: C, room: N(0.5, 10), strength: N(0, 1), grain: N(0.2, 8), tooth: N(0, 4) },
  };
  const PASS = {
    grade: { contrast: N(0, 4), saturation: N(0, 4), lift: N(0, 1), temp: N(-4, 4), gamma: N(0.1, 4), shadows: C, highlights: C, split: N(0, 2) }, bloom: { amount: N(0, 2), at: N(0, 1), radius: N(0, 200) }, vignette: { amount: N(0, 1), color: C },
    grain: { amount: N(0, 1) }, paper: { amount: N(0, 4), size: N(0.2, 8) }, halftone: { size: N(2, 100), amount: N(0, 1), turn: N(-180, 180), color: C },
  };
  const fail = (who, text) => { throw new Error("style “" + who + "” " + text); };
  const colored = (v) => (typeof v === "string" && /^#[0-9a-f]{6}$/i.test(v)) || (Array.isArray(v) && v.length === 3 && v.every((x) => Number.isFinite(x) && x >= 0));
  const match = (who, at, v, form) => {
    if (form === C) { if (!colored(v)) fail(who, at + ' must be "#rrggbb" or [r, g, b]'); return; }
    if (form === "lamps") {
      if (!Array.isArray(v) || !v.length || v.length > 8) fail(who, at + " must list 1 to 8 lamps; the first one is the key light");
      v.forEach((l, i) => match(who, at + "[" + i + "]", l, { from: T, color: C, power: N(0, 100), size: N(0, 80), focus: N(0, 1), aspect: N(0.1, 10) }));
      return;
    }
    if (form === T) { if (!K.isPlain(v)) fail(who, at + " must be angles like { left: 40, up: 45 }"); return; }
    if (Array.isArray(form)) { if (!form.includes(v)) fail(who, at + " must be one of " + form.join(", ")); return; }
    if ("lo" in form && "hi" in form) { if (!(Number.isFinite(v) && v >= form.lo && v <= form.hi)) fail(who, at + " must be a number from " + form.lo + " to " + form.hi + ", got " + K.lit(v)); return; }
    if (!K.isPlain(v)) fail(who, at + " must be an object with " + Object.keys(form).join(", "));
    for (const [k, x] of Object.entries(v)) {
      if (!(k in form)) fail(who, at + " does not recognize " + k + ". Options: " + Object.keys(form).join(", "));
      match(who, at + "." + k, x, form[k]);
    }
  };
  const copy = (x) => JSON.parse(JSON.stringify(x));
  const freeze = (x) => { if (x && typeof x === "object" && !Object.isFrozen(x)) { Object.freeze(x); Object.values(x).forEach(freeze); } return x; };
  const TOP = ["api", "title", "note", "base", "light", "shade", "shadow", "line", "back", "post", "shaders", "params", "presets"];
  const inside = (spec, path) => {
    const l = path.split(".");
    if (l[0] === "post") {
      const p = spec.post?.find((x) => (x.id ?? x.pass ?? x.shader) === l[1]);
      return p && [p, l[2], PASS[p.pass]?.[l[2]] ?? shaderForm(spec.shaders?.[p.shader], l[2])];
    }
    if (l[0] === "shaders") { const s = spec.shaders?.[l[1]]; return s && [s.set ??= {}, l[2], shaderForm(s, l[2])]; }
    let at = spec, form = FORM;
    for (const k of l.slice(0, -1)) { form = form?.[k]; at = at[k] ??= {}; if (!form) return; }
    return [at, l.at(-1), form?.[l.at(-1)]];
  };
  const shaderForm = (s, k) => { const d = s?.params?.[k]; return d && (typeof d.value === "string" ? C : N(d.min ?? -1e6, d.max ?? 1e6)); };
  K.shaderOf = (who, name, s) => {
    const at = "shaders." + name, OWN = ["stage", "code", "inputs", "params", "size", "steps", "fallback", "note"];
    if (!/^[a-z][a-zA-Z0-9]*$/.test(name)) fail(who, at + ": shader names use letters and digits and start in lower case");
    if (!K.isPlain(s)) fail(who, at + " must be { stage, code, inputs, params, fallback }");
    const odd = Object.keys(s).find((k) => !OWN.includes(k));
    if (odd) fail(who, at + " does not recognize " + odd + ". Options: " + OWN.join(", "));
    if (!["surface", "post", "compute"].includes(s.stage)) fail(who, at + ".stage must be surface, post or compute");
    if (typeof s.code !== "string" || !new RegExp("\\bfn\\s+" + s.stage + "\\s*\\(").test(s.code)) fail(who, at + ".code must be WGSL that defines fn " + s.stage + "(…)");
    if (s.code.length > 60000) fail(who, at + ".code is over 60,000 characters");
    const bad = /@(group|binding|compute|vertex|fragment|workgroup_size)\b|\bvar\s*<\s*(storage|uniform|workgroup)|\benable\b|\brequires\b|\boverride\b/.exec(s.code);
    if (bad) fail(who, at + ".code may not use " + bad[0] + ". Livwerk adds the entry point and the bindings; declare inputs and params instead");
    if (s.fallback === undefined) fail(who, at + ".fallback is required: \"skip\" or a built-in pass like { pass: \"grade\", contrast: 1.1 }, used when the shader cannot run");
    if (s.fallback !== "skip") vetPass(who, at + ".fallback", s.fallback, {});
    for (const [k, d] of Object.entries(s.params ?? {})) if (!K.isPlain(d) || !(Number.isFinite(d.value) || colored(d.value)) || !/^[a-z][a-zA-Z0-9_]*$/.test(k)) fail(who, at + ".params." + k + " must be { value, min, max, note } with a number or color value");
    if (s.stage === "compute" && !(Array.isArray(s.size) && s.size.length === 2 && s.size.every((x) => Number.isInteger(x) && x >= 1 && x <= 1024))) fail(who, at + ".size must be [width, height], at most 1024 each");
    if (s.steps !== undefined && !(Number.isInteger(s.steps) && s.steps >= 1 && s.steps <= 2000)) fail(who, at + ".steps must be a whole number from 1 to 2000");
  };
  const INPUTS = ["color", "albedo", "normal", "position", "depth", "light", "shade", "id"];
  const vetPass = (who, at, p, shaders) => {
    if (!K.isPlain(p)) fail(who, at + " must be { pass: \"bloom\", … } or { shader: \"name\" }");
    if (p.shader !== undefined) {
      if (!["surface", "post"].includes(shaders[p.shader]?.stage)) fail(who, at + ": no surface or post shader named " + p.shader + ". Shaders: " + (Object.keys(shaders).join(", ") || "none"));
      for (const [k, v] of Object.entries(p)) if (k !== "shader" && k !== "id") { const form = shaderForm(shaders[p.shader], k); if (!form) fail(who, at + ": shader " + p.shader + " has no parameter " + k); match(who, at + "." + k, v, form); }
      return;
    }
    if (!PASS[p.pass]) fail(who, at + ".pass must be one of " + Object.keys(PASS).join(", ") + ", or use { shader: \"name\" }");
    const { pass, id, ...rest } = p;
    match(who, at, rest, PASS[pass]);
  };
  const vet = (who, p) => {
    if (p.api !== VERSION) fail(who, "needs api: " + VERSION + " (the style interface this Livwerk speaks), got " + K.lit(p.api));
    const odd = Object.keys(p).find((k) => !TOP.includes(k));
    if (odd) fail(who, "does not recognize " + odd + ". Sections: " + TOP.join(", "));
    for (const k of Object.keys(FORM)) if (p[k] !== undefined) match(who, k, p[k], FORM[k]);
    for (const [k, s] of Object.entries(p.shaders ?? {})) {
      K.shaderOf(who, k, s);
      const loose = (s.inputs ?? []).find((x) => !INPUTS.includes(x) && p.shaders[x]?.stage !== "compute");
      if (loose) fail(who, "shaders." + k + ".inputs: unknown " + loose + ". Inputs: " + INPUTS.join(", ") + ", or the name of a compute shader in this pack");
    }
    (p.post ?? []).forEach((x, i) => vetPass(who, "post[" + i + "]", x, p.shaders ?? {}));
    for (const [k, d] of Object.entries(p.params ?? {})) {
      if (!K.isPlain(d) || d.to === undefined) fail(who, "params." + k + " must be { value, min, max, note, to: \"line.width\" }");
      for (const t of [].concat(d.to)) { const got = inside(copy(p), t); if (!got?.[2]) fail(who, "params." + k + ".to points at " + t + ", which is not a setting"); }
    }
    for (const [k, set] of Object.entries(p.presets ?? {})) { if (!K.isPlain(set)) fail(who, "presets." + k + " must be an object of settings"); put(who, copy(p), p, set, "presets." + k); }
  };
  const put = (who, spec, pack, set, at) => {
    for (const [k, v] of Object.entries(set)) {
      const knob = pack.params?.[k];
      if (!knob && !k.includes(".")) fail(who, at + " does not recognize " + k + ". Parameters: " + (Object.keys(pack.params ?? {}).join(", ") || "none") + "; or a full path like \"line.width\"");
      if (knob && Number.isFinite(v) && (v < (knob.min ?? -Infinity) || v > (knob.max ?? Infinity))) fail(who, k + " must be from " + knob.min + " to " + knob.max);
      for (const path of knob ? [].concat(knob.to) : [k]) {
        const got = inside(spec, path);
        if (!got?.[2]) fail(who, at + ": " + path + " is not a setting");
        match(who, path, v, got[2]);
        got[0][got[1]] = v;
      }
    }
  };
  const merge = (a, b) => { const out = { ...a }; for (const [k, v] of Object.entries(b)) out[k] = K.isPlain(v) && K.isPlain(a?.[k]) ? merge(a[k], v) : v; return out; };

  API.style = (name, pack) => {
    if (typeof name !== "string" || !/^[a-z][\w-]*$/i.test(name) || !K.isPlain(pack)) throw new Error('Define a style with style("ink-wash", { api: 1, shade: { model: "paint" }, … }); use it with scene.style(pack). See help styles');
    if (K.LOOKS[name]) fail(name, "has the name of a render preset. Choose another name");
    let p = copy(pack);
    if (p.base !== undefined) {
      const from = packs.get(p.base);
      if (!from) fail(name, "base " + p.base + " is unknown. Available: " + [...packs.keys()].join(", "));
      p = copy({ ...merge(from.pack, p), api: p.api });
      delete p.base;
      const said = (path) => path.split(".").reduce((at, k, i, l) => (i && l[0] === "post" && i === 1 ? at?.find?.((x) => (x.id ?? x.pass ?? x.shader) === k) : at?.[k]), pack);
      for (const [k, d] of Object.entries(p.params ?? {})) if (!(k in (pack.params ?? {}))) { const own = [].concat(d.to).map(said).find((x) => x !== undefined); if (own !== undefined) d.value = own; }
      const lives = (path) => inside(copy(p), path)?.[2];
      for (const k of Object.keys(from.pack.params ?? {})) if (!(k in (pack.params ?? {})) && ![].concat(p.params[k].to).every(lives)) delete p.params[k];
      for (const name of Object.keys(from.pack.presets ?? {})) if (!(name in (pack.presets ?? {}))) for (const k of Object.keys(p.presets[name])) if (!p.params?.[k] && !(k.includes(".") && lives(k))) delete p.presets[name][k];
    }
    vet(name, p);
    const made = freeze({ kind: "livwerk.style", name, pack: p });
    packs.set(name, made);
    return made;
  };
  K.resolve = (which, o = {}) => {
    const made = typeof which === "string" ? packs.get(which) : which;
    if (made?.kind !== "livwerk.style") throw new Error((typeof which === "string" ? "Unknown style " + which : "scene.style expects a style name or a pack made with style(…)") + ". Available: " + [...packs.keys()].join(", "));
    const { preset, ...set } = o, { name, pack } = made, spec = copy(pack);
    if (preset !== undefined && !pack.presets?.[preset]) fail(name, "has no preset " + preset + ". Available: " + (Object.keys(pack.presets ?? {}).join(", ") || "none"));
    for (const [k, d] of Object.entries(pack.params ?? {})) if (d.value !== undefined) put(name, spec, pack, { [k]: d.value }, "params");
    if (preset) put(name, spec, pack, pack.presets[preset], "presets." + preset);
    put(name, spec, pack, set, "options");
    const { params, presets, title, note, ...rest } = spec;
    return { name, preset, ...rest };
  };
  K.filmed = () => {
    const s = K.styleNow, l = s?.light?.lamps?.[0];
    if (!l || K.lamped) return s;
    const [yaw, pitch] = K.angles(l.from);
    API.forge.call("film.sky", { yaw, pitch, color: rgb(l.color ?? "#ffffff"), intensity: l.power ?? 2, size: l.size ?? 2 });
    return s;
  };
  K.styles = packs;
  const rig = (spec) => (s) => {
    const l = spec.light ?? {}, sky = l.sky ?? {}, k = (sky.strength ?? 1) * s.light, d = l.display ?? {}, back = l.back ?? {}, f = l.floor;
    const tone = (c, m = 1) => rgb(c).map((x) => x * m), far = s.back ?? back.horizon ?? "#d8d2c8";
    return {
      lamps: (l.lamps ?? [{ from: { left: 45, up: 45 } }]).map((x, i) => ({ to: s.toward(i === 0 && s.key ? s.key : x.from), rgb: tone(x.color ?? "#ffffff", (x.power ?? 1) * s.light), size: x.size ?? 10, focus: x.focus, aspect: x.aspect })),
      sky: { top: tone(sky.top ?? "#b8c0cc", k), rim: tone(sky.horizon ?? "#c8c8c8", k), ground: tone(sky.ground ?? "#8a8682", k) },
      back: { top: tone(s.back ?? back.top ?? "#b8b2a8"), rim: tone(far) },
      floor: { at: [s.mid[0], s.low, s.mid[2]], reach: s.wide * 60, rgb: tone(s.back ?? f?.color ?? far), rough: f?.rough ?? 0.6, spec: f?.shine ?? 0.5 },
      ...(l.fog ? { fog: { density: l.fog / s.wide * s.fog, start: s.far + s.wide * 0.9, rgb: tone(far) } } : {}),
      glow: { gain: (l.glow ?? 3) * s.glow }, display: { exposure: 1, ...d }, style: { ...spec, ...(s.back ? { back: { ...spec.back, top: s.back, horizon: s.back } } : {}) },
    };
  };
  K.lookOf = (look, plain) => {
    const own = K.LOOKS[look], now = packs.has(look) ? K.resolve(look) : own && !plain ? K.styleNow : null;
    if (!own && !now) throw new Error("Unknown preset " + look + ". Available: " + [...Object.keys(K.LOOKS), ...packs.keys()].join(", "));
    if (!now) return own;
    return { set: rig(now), view: now.light?.lens ? { lens: now.light.lens } : undefined, lens: now.light?.blur ? K.softLens(now.light.blur) : undefined, style: now };
  };
  const named = (x) => (x === undefined ? undefined : K.flat([x]).map((p) => (typeof p === "string" ? p : K.label(p))).filter(Boolean));
  API.scene = Object.freeze({
    ...API.scene,
    style: (which, o) => {
      if (which === undefined) return K.styleNow ? copy(K.styleNow) : null;
      K.styleNow = which === null ? null : K.resolve(which, o);
      API.forge.call("style.pack", { style: K.styleNow });
      return K.styleNow ? copy(K.styleNow) : null;
    },
    styles: () => [...packs.values()].map(({ name, pack }) => ({ name, title: pack.title, note: pack.note, model: pack.shade?.model ?? "trace", params: copy(pack.params ?? {}), presets: Object.keys(pack.presets ?? {}), shaders: Object.entries(pack.shaders ?? {}).map(([k, s]) => ({ name: k, stage: s.stage, fallback: s.fallback })) })),
    materials: (who) => K.trial(() => { K.names(); return K.tellOff("__space", { op: "materials", a: named(who) }); }),
  });
  for (const [name, pack] of Object.entries(K.packs)) API.style(name, pack);
})();
