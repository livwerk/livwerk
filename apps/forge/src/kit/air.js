"use strict";
(() => {
  const { V } = K;
  const TOP = ["sun", "haze", "ozone", "ground", "stars", "night", "clouds", "fog", "wind", "sea", "rain", "thunder", "hour", "day", "inside"];
  const SUN = ["left", "right", "up", "down", "front", "back", "power", "tint"], CLOUDS = ["cover", "base", "height", "size", "density", "fray", "veil", "seed"], FOG = ["density", "base", "height", "patch"];
  const SEA = ["level", "height", "length", "chop", "foam", "tint", "clarity", "seed", "fish", "mantas"];
  const CLEAR = { cover: 0.38, base: 900, height: 1100, size: 2400, density: 1, fray: 0.35, veil: 0.35, seed: 0 }, MIST = { density: 0, base: 0, height: 12, patch: 0.5 };
  const say = (o, keys, who) => { const odd = Object.keys(o).find((k) => !keys.includes(k)); if (odd) throw new Error(who + " does not recognize " + odd + ". Options: " + keys.join(", ")); };
  const num = (v, d, lo, hi, who) => {
    if (v === undefined) return d;
    if (!Number.isFinite(v) || v < lo || v > hi) throw new Error(who + " must be a number from " + lo + " to " + hi + ", got " + K.lit(v));
    return v;
  };
  const group = (v, first, base, keys, who, caps = {}) => {
    const o = typeof v === "number" ? { [first]: v } : v ?? {};
    say(o, keys, who);
    return Object.fromEntries(Object.entries(base).map(([k, d]) => [k, num(o[k], d, ...(caps[k] ?? [0, 1e5]), who + " " + k)]));
  };
  const hue = (c, who) => {
    if (Array.isArray(c) && c.length === 3 && c.every((v) => Number.isFinite(v) && v >= 0)) return c;
    const m = typeof c === "string" && /^#([0-9a-f]{6})$/i.exec(c);
    if (!m) throw new Error(who + " must be a color such as \"#ffe0b0\", got " + K.lit(c));
    return [0, 2, 4].map((i) => Math.round(Math.pow(parseInt(m[1].slice(i, i + 2), 16) / 255, 2.2) * 1e4) / 1e4);
  };
  const clock = (hour) => {
    const { sind, cosd, atan2d, asind } = API, turn = (hour - 12) * 15, up = asind(sind(38) * sind(12) + cosd(38) * cosd(12) * cosd(turn));
    return [-atan2d(-cosd(12) * sind(turn), cosd(12) * cosd(turn) * sind(38) - sind(12) * cosd(38)), up].map((v) => Math.round(v * 1e3) / 1e3);
  };
  const aim = (sun, night, hour, rain) => {
    const { power, tint, ...way } = sun ?? {};
    say(sun ?? {}, SUN, "air sun");
    const [azimuth, up] = Object.keys(way).length ? K.angles(way) : hour !== undefined ? clock(hour) : night ? [-40, 42] : [35, 38];
    return { azimuth, up, power: num(power, (night ? 0.5 : 5) * (1 - 0.6 * rain), 0, 100, "air sun power"), tint: tint === undefined ? (night ? [0.62, 0.76, 1] : [1, 1, 1]) : hue(tint, "air sun tint") };
  };
  const swell = (o, wind, speed) => {
    const height = num(o.height, Math.min(4, 0.12 + 0.018 * speed * speed), 0, 20, "air sea height"), long = num(o.length, Math.min(160, 6 + speed * 5), 0.5, 600, "air sea length");
    const main = Math.hypot(...wind) > 0.01 ? Math.atan2(wind[0], wind[2]) : 0.6, seed = num(o.seed, 1, 0, 1e6, "air sea seed"), list = [];
    const dice = (i) => { const x = Math.sin((i + 1) * 127.1 + seed * 311.7) * 43758.5453; return x - Math.floor(x); };
    for (let i = 0; i < 32; i++) {
      const t = i / 31, length = long * Math.pow(0.028, t) * (0.85 + 0.3 * dice(i * 4)), k = 2 * Math.PI / length, turn = main + (dice(i * 4 + 1) - 0.5) * (0.5 + 1.9 * t);
      list.push([Math.sin(turn) * k, Math.cos(turn) * k, length, Math.sqrt(9.81 * k), dice(i * 4 + 2) * 2 * Math.PI]);
    }
    const sum = Math.sqrt(list.reduce((s, w) => s + w[2] * w[2], 0) / 2);
    return list.map(([x, z, length, pace, phase]) => [x, z, height / 4 * length / (sum || 1), pace, phase].map((v) => Math.round(v * 1e6) / 1e6));
  };
  const read = (o) => {
    if (!K.isPlain(o)) throw new Error("air expects named settings: air({ sun: { left: 35, up: 30 }, clouds: 0.4, wind: { left: 4 } })");
    say(o, TOP, "air");
    const night = !!o.night, rain = num(o.rain, 0, 0, 1, "air rain"), hour = num(o.hour, undefined, 0, 24, "air hour"), sun = aim(o.sun, night, hour, rain);
    if (o.wind !== undefined) API.wind(o.wind, K.air?.gust);
    const blow = K.air?.wind ?? [-3.8, 0, -1.4], speed = Math.hypot(blow[0], blow[2]);
    const sea = o.sea === undefined || o.sea === false ? null : typeof o.sea === "number" ? { level: o.sea } : o.sea === true ? {} : o.sea;
    if (sea) say(sea, SEA, "air sea");
    const room = o.inside;
    if (room !== undefined && ![room?.at, room?.size].every((v) => Array.isArray(v) && v.length === 3 && v.every(Number.isFinite))) throw new Error("air inside is the box of a building: { at: [x, y, z] of the middle of its floor, size: [width, height, depth] }");
    return {
      version: 1, inside: room && { low: [room.at[0] - room.size[0] / 2, room.at[1], room.at[2] - room.size[2] / 2], high: [room.at[0] + room.size[0] / 2, room.at[1] + room.size[1], room.at[2] + room.size[2] / 2] }, sun, rain, thunder: !!o.thunder, hour, day: num(o.day, undefined, 5, 86400, "air day"), haze: num(o.haze, 1, 0, 50, "air haze"), ozone: num(o.ozone, 1, 0, 10, "air ozone"), ground: num(o.ground, 0.25, 0, 1, "air ground"), stars: num(o.stars, night ? 1 : 0, 0, 4, "air stars"),
      clouds: group(o.clouds, "cover", rain > 0 ? { ...CLEAR, cover: 0.8 + 0.2 * rain, density: 2.6, base: 600, height: 1500 } : night ? { ...CLEAR, cover: 0.22, veil: 0.2 } : CLEAR, CLOUDS, "air clouds", { cover: [0, 1], veil: [0, 1], fray: [0, 2], density: [0, 10] }),
      fog: group(o.fog, "density", rain > 0 ? { ...MIST, density: Math.round(rain * 15) / 1e4, height: 60 } : MIST, FOG, "air fog", { base: [-1e5, 1e5], density: [0, 5], patch: [0, 1] }),
      wind: { from: Math.round(Math.atan2(-blow[0], -blow[2]) * 180 / Math.PI * 100) / 100, speed: Math.round(speed * 100) / 100, gust: K.air?.gust ?? 0.4 },
      sea: sea && { level: num(sea.level, 0, -1e5, 1e5, "air sea level"), chop: num(sea.chop, 0.8, 0, 2, "air sea chop"), foam: num(sea.foam, 0.5, 0, 2, "air sea foam"), tint: hue(sea.tint ?? "#0d3d4a", "air sea tint"), clarity: num(sea.clarity, 6, 0.05, 100, "air sea clarity"), fish: num(sea.fish, 0, 0, 4000, "air sea fish"), mantas: num(sea.mantas, 0, 0, 12, "air sea mantas"), waves: swell(sea, blow, speed) },
    };
  };
  const dome = (now) => {
    const { sea, wind, fog, rain, thunder, hour, day, inside, ...seen } = now, text = JSON.stringify(seen);
    let h = 0x811c9dc5, g = 0x1b873593;
    for (let i = 0; i < text.length; i++) { h = Math.imul(h ^ text.charCodeAt(i), 0x01000193); g = Math.imul(g ^ text.charCodeAt(i), 0x5bd1e995); }
    const dir = (engine.call("__out", null) ?? ".").replace(/\\/g, "/");
    return API.forge.call("air.dome", { air: now, path: dir + "/.sky/" + (h >>> 0).toString(16).padStart(8, "0") + (g >>> 0).toString(16).padStart(8, "0") + ".hdr", size: engine.call("__draft", null) ? 512 : 1024 });
  };
  const water = (now) => {
    const { level, waves, tint } = now.sea, rings = [], pos = [], tris = [], many = 96;
    for (let r = 0.6; r < 3000; r *= 1.055) rings.push(r);
    const at = (x, z) => waves.reduce((y, [kx, kz, a, , p]) => (2 * Math.PI / Math.hypot(kx, kz) < Math.hypot(x, z) * 0.13 ? y : y + a * Math.cos(kx * x + kz * z + p)), level);
    pos.push([0, at(0, 0), 0]);
    rings.forEach((r, j) => { for (let i = 0; i < many; i++) { const t = (i + (j % 2) / 2) / many * 2 * Math.PI, x = Math.sin(t) * r, z = Math.cos(t) * r; pos.push([x, at(x, z), z].map((v) => Math.round(v * 1e4) / 1e4)); } });
    const id = (j, i) => 1 + j * many + i % many;
    for (let i = 0; i < many; i++) tris.push(0, id(0, i), id(0, i + 1));
    for (let j = 0; j + 1 < rings.length; j++) for (let i = 0; i < many; i++) tris.push(...(j % 2 ? [id(j, i), id(j + 1, i + 1), id(j, i + 1), id(j, i), id(j + 1, i), id(j + 1, i + 1)] : [id(j, i), id(j + 1, i), id(j, i + 1), id(j + 1, i), id(j + 1, i + 1), id(j, i + 1)]));
    const color = "#" + tint.map((c) => Math.round(Math.pow(c, 1 / 2.2) * 255).toString(16).padStart(2, "0")).join(""), raw = K.fresh("_sea"), quiet = K.quiet;
    K.quiet = true;
    API.forge.call("mat.set", { name: "sea", color, set: { "surf.rough": 0.05 } });
    API.forge.call("mesh.raw", { id: raw, pos, tris, crease: 180, mat: "sea" });
    K.quiet = quiet;
    const p = K.make("sea", "mesh", { id: raw, get box() { return [[-1, level - 1, -1], [1, level, 1]]; } }, { mat: { mat: "sea" }, float: true, through: true });
    p.own = true;
    K.sea = { p, now };
    return p.pin([0, 0, 0], { by: "origin" });
  };
  K.stir = (fine) => {
    if (!K.sea?.p.ids) return "";
    const { p, now } = K.sea;
    API.forge.call("mat.set", { name: "sea spray", color: "#e9eff0", set: { "surf.rough": 0.6 } });
    API.forge.call("sim.sea", { id: p.ids[0], air: now, fine });
    return JSON.stringify([now.sea, now.wind]);
  };
  K.dry = () => K.sea?.p.ids && API.forge.call("sim.sea", { id: K.sea.p.ids[0], off: true });
  API.air = (o = {}) => {
    const now = read(o);
    API.forge.call("air.set", { air: now });
    if (now.sea) water(now);
    let made;
    const use = (show = true) => {
      made ??= dome(now);
      const over = Math.min(1, Math.max(0, (now.clouds.cover - 0.55) / 0.4)) * Math.min(1, now.clouds.density), [r, g, b] = made.sun.rgb.map((v) => v * (1 - 0.94 * over * over * (3 - 2 * over))), top = Math.max(r, g, b, 1e-6);
      API.forge.call("film.sky", { yaw: now.sun.azimuth, pitch: now.sun.up, color: [r / top, g / top, b / top], intensity: top, size: 0.6 + 5 * over });
      API.forge.call("light.envmap", { path: made.path, rotate: 0, gain: 1, background: show ? 0 : false });
      K.photo = { path: made.path, turn: 0, gain: 1, blur: 0, show, lamps: [{ to: made.sun.to, rgb: [r, g, b], size: 0.6 + 5 * over }] };
    };
    return Object.assign(use, { settings: now });
  };
})();
