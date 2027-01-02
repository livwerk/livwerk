"use strict";
(() => {
  const { V } = K;
  const OWN = ["name", "size", "spp", "key", "light", "glow", "fog", "snow", "back", "exposure", "sky"];

  const { LOOKS } = K;
  const list = [];
  API.render = (look, o = {}) => {
    if (!LOOKS[look] && !K.styles.has(look)) throw new Error("Unknown preset " + look + ". Available: " + [...Object.keys(LOOKS), ...K.styles.keys()].join(", "));
    K.known(o, [...K.VIEW, ...OWN], "render");
    if ([o.eye, o.look].every((v) => Array.isArray(v) && v.length === 3 && v.every(Number.isFinite))) API.forge.call("air.set", { start: { eye: o.eye, look: o.look, lens: o.lens ?? 50 } });
    list.push({ look, o });
  };
  const amount = (o, k) => {
    const v = o[k] ?? 1;
    if (!(v >= 0)) throw new Error("render " + k + " expects a multiplier: 1 leaves it unchanged, 0 disables it");
    return v;
  };
  const framed = ({ look, o, plain }) => {
    const own = K.lookOf(look, plain), view = Object.fromEntries(K.VIEW.filter((k) => o[k] !== undefined).map((k) => [k, o[k]])), size = (o.size ?? own.size ?? [1280, 720]).map((x) => Math.round(x * (engine.call("__draft", null) ? 0.5 : 1) / 2) * 2);
    const [lo, hi] = engine.call("__feel", { op: "span" }) ?? [[-0.5, 0, -0.5], [0.5, 1, 0.5]], mid = V.mul(V.add(lo, hi), 0.5);
    if (view.look === undefined) view.look = K.make("全部", "box", { size: V.sub(hi, lo) }, {}).center(mid).guide();
    return { cam: K.lens({ lens: 50, ...own.view, ...(view.eye && { from: undefined }), ...view }, size[0] / size[1]), size, lo, hi, mid };
  };
  const photo = (o) => {
    if (o.sky === undefined) return null;
    const was = [K.photo, K.quiet];
    [K.photo, K.quiet] = [null, true];
    try {
      if (typeof o.sky === "function") o.sky();
      if (!K.photo) throw new Error("render sky expects an environment map: import dusk from \"asset:name\", then sky: dusk or sky: () => dusk({ turn: 90 })");
      if (o.key) throw new Error("Do not combine render sky with key. The map provides lighting; use turn to rotate it");
      return K.photo;
    } finally {
      [K.photo, K.quiet] = was;
    }
  };
  const shoot = ({ look, o, plain }, i) => {
    const draft = engine.call("__draft", null), { cam, size, lo, hi, mid } = framed({ look, o, plain }), own = K.lookOf(look, plain), fwd = cam.slice(3, 6), az = API.atan2d(-fwd[0], -fwd[2]);
    const toward = (a) => {
      const [l, up] = K.angles(a);
      return [API.sind(az + l) * API.cosd(up), API.sind(up), API.cosd(az + l) * API.cosd(up)];
    };
    const s = { toward, mid, low: lo[1], wide: V.len(V.sub(hi, lo)) / 2, far: V.len(V.sub(mid, cam.slice(0, 3))), key: o.key, back: o.back, title: K.roots().length === 1 ? K.roots()[0].name : o.name, ...Object.fromEntries(["light", "glow", "fog", "snow"].map((k) => [k, amount(o, k)])) };
    const set = { ...own.set(s), ...own.lens?.(cam, s, o) };
    set.display.exposure *= 2 ** (o.exposure ?? 0);
    if (engine.call("__preview", null)) {
      const dir = (engine.call("__out", null) ?? ".").replace(/\\/g, "/");
      return API.forge.call("film.still", { path: (/^([/\\]|\w:)/.test(o.name ?? "") ? "" : dir + "/") + (o.name ?? "render" + (i || "")) + ".png", size, cam: set.cam ?? cam, ortho: set.ortho, quick: true });
    }
    const env = photo(o);
    if (env) Object.assign(set, { photo: { ...env, gain: env.gain * s.light, low: s.low }, lamps: (env.lamps ?? []).map((l) => ({ ...l, rgb: V.mul(l.rgb, s.light) })), ...(env.show && { floor: undefined, fog: undefined, back: undefined }) });
    const dir = (engine.call("__out", null) ?? ".").replace(/\\/g, "/");
    K.staged?.([cam], size);
    K.stir?.(!draft);
    const got = API.forge.call("film.still", { path: (/^([/\\]|\w:)/.test(o.name ?? "") ? "" : dir + "/") + (o.name ?? "render" + (i || "")) + ".png", size, spp: draft ? 32 : o.spp ?? 256, cam, fur: K.furMark() || undefined, ...set });
    K.dry?.();
    for (const x of got?.changed ?? []) engine.call("__warn", "render " + (own.style?.name ?? look) + ": " + x);
  };
  K.sight = (cam, [w, h]) => [...cam.slice(0, 3), h / 2 / cam[9], ...cam.slice(3, 6), Math.atan(cam[9] * Math.hypot(1, w / h))];
  K.eyes = () => {
    const l = wanted().map((x) => { const { cam, size } = framed(x); return K.sight(cam, size); });
    return [...l, ...K.shotEyes()];
  };
  const wanted = () => {
    const want = engine.call("__asked", null).render, usual = engine.call("__project", null)?.render;
    const base = typeof usual === "string" ? { look: usual, o: {} } : usual ? { look: usual.look, o: Object.fromEntries(Object.entries(usual).filter(([k]) => k !== "look")) } : null;
    if (want === false || engine.call("__bare", null)) return [];
    if (!list.length && engine.call("__asked", null).web === "image") return [base ?? { look: "studio", o: {} }];
    const all = list.length ? list.map((x) => ({ look: want ?? x.look, plain: !!want, o: { ...base?.o, ...x.o } })) : want ? [{ look: want, plain: true, o: base?.o ?? {} }] : [];
    all.forEach((x) => K.lookOf(x.look, x.plain));
    return all;
  };
  K.develop = () => {
    const l = wanted();
    if (l.length) K.season();
    if (l.length && !engine.call("__preview", null)) K.groom(0);
    l.forEach(shoot);
  };
})();
