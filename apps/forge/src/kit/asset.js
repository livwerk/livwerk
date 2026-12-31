"use strict";
(() => {
  const API = globalThis.__kit.api;
  const K = globalThis.__kit;
  const done = new Set();
  K.loaded = new Map();
  K.assets = new Map();
  K.assetOf = (id, raw) => K.assets.get(id)?.(raw)?.mat;
  K.asset = (a) => {
    const at = (f) => a.dir + "/" + f, has = (f) => a.files.includes(f);
    const load = (f, srgb) => {
      if (!has(f)) return undefined;
      const id = a.id + "." + f.replace(/\..*/, "");
      API.forge.call("tex.load", { id, path: at(f), srgb, max: engine.call("__draft", null) ? 512 : 2048 });
      return id;
    };
    if (a.kind === "texture") {
      const make = (all = {}) => {
        const { tile, color, bump, ...more } = all, base = own({ tile, color, bump });
        return { ...(Object.keys(more).length ? K.surface(more, base.mat) : base), with: (o) => make({ ...all, ...o }) };
      };
      K.assets.set(a.id, (raw) => own(raw));
      const own = (raw = {}) => {
        const o = Object.fromEntries(Object.entries(raw).filter(([, v]) => v !== undefined));
        const tile = o.tile ?? a.size[0] ?? 1, name = a.id + (Object.keys(o).length ? "*" + JSON.stringify(o) : "");
        if (!done.has(name)) {
          const quiet = K.quiet;
          K.quiet = true;
          const arm = load("arm.jpg", false);
          API.forge.call("mat.set", { name, color: o.color ?? "#ffffff", tex: load("color.jpg", true), tile, ...(has("normal.jpg") ? { normal: load("normal.jpg", false) } : {}), ...(arm ? { mr: arm, ao: arm } : {}), set: { "surf.normal": o.bump ?? 1 } });
          K.quiet = quiet;
          K.know(name);
          done.add(name);
        }
        for (const w of K.watching) w.mats.has(name) || w.mats.set(name, [o, undefined, a.id]);
        return { mat: name };
      };
      make.asMat = make;
      return make;
    }
    if (a.kind === "hdri") {
      return (o = {}) => {
        API.forge.call("film.sky", { pitch: 60, intensity: 0, sky: [0.72, 0.76, 0.82], horizon: [0.62, 0.65, 0.69], ground: [0.24, 0.23, 0.22], back: [[0.55, 0.6, 0.66], [0.78, 0.8, 0.83]] });
        API.forge.call("light.envmap", { path: at(a.main), rotate: o.turn ?? 0, gain: o.gain ?? 1, background: o.show === false ? false : o.blur ?? 0 });
        K.photo = { path: at(a.main), turn: o.turn ?? 0, gain: o.gain ?? 1, blur: o.blur ?? 0, show: o.show !== false };
      };
    }
    return (o = {}) => {
      if (!K.loaded.has(a.id)) {
        const id = K.unique("_" + a.id), quiet = K.quiet;
        K.quiet = true;
        API.forge.call("file.load", { path: at(a.main), id });
        K.quiet = quiet;
        K.loaded.set(a.id, { id });
      }
      const p = K.make(o.name ?? a.id, "mesh", K.loaded.get(a.id), {});
      p.own = true;
      p.scan = true;
      return p;
    };
  };
})();
