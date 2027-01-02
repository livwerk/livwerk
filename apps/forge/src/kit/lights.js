"use strict";
(() => {
  const list = [];
  const READ = {
    power: (v, who) => { if (!(v >= 0)) throw new Error(who + " expects a factor: 1 is the light as set, 0 is off"); return v; },
    color: (v, who) => K.linear(v, who), yaw: Number, pitch: Number,
    at: (v) => K.spot(v, "mid0").find(null).p,
  };
  const names = () => engine.call("clip.lamps", {}).lamps;
  K.lampNamed = (n, o) => n === "sky" || n === "sun" || names().includes(n) && (o?.power !== undefined || !K.all.some((p) => p.name === n));
  K.lampKeys = (who, o, ease) => {
    const say = "keys " + who;
    if (!K.isPlain(o)) throw new Error(say + " expects { power: [[0, 0], [1, 1]] }");
    K.known(o, who === "sky" ? ["power", "color"] : Object.keys(READ), say);
    const made = Object.fromEntries(Object.entries(o).map(([k, v]) => [k, K.ramp(v, say + " " + k, ease, (x) => READ[k](x, say + " " + k))]));
    list.push({ who, made, to: Math.max(...Object.values(made).map((f) => f.to)) });
  };
  K.lampEnd = () => list.reduce((m, x) => Math.max(m, x.to), 0);
  K.sampled = (from, to, fps, still) => {
    const some = (k, l) => (l.length ? { [k]: l } : {});
    return { tracks: K.tracks(from, to, fps), ...(!still && K.simFree?.length ? { free: K.simFree } : {}), ...some("plays", K.plays()), ...some("draws", K.draws(from, to, fps)), ...(still ? {} : { ...some("paints", K.paints(from, to, fps)), ...some("lights", K.lights(from, to, fps)) }) };
  };
  const shade = K.shade;
  K.shade = (a) => {
    const top = (p) => { let hit = null; for (let q = p, i = 0; q && i < 64; q = K.carrier(q), i++) if (K.walks(q)) hit = q; return hit; }, loose = (p, q) => { for (let x = p, i = 0; x && x !== q && i < 64; x = K.carrier(x), i++) if (K.busy(x)) return true; return false; }, by = new Map(), apart = new Set(), still = [];
    for (const p of K.all) for (const id of K.leaf(p) ? p.ids ?? [] : []) { const q = top(p); if (!q) { still.push(id); continue; } by.set(id, q); if (loose(p, q) || K.playing() && K.facesOf(p).length) apart.add(id); }
    if (!by.size) return shade(a);
    const groups = new Map();
    for (const id of a.ids) { const q = by.get(id) ?? null; groups.set(q, [...(groups.get(q) ?? []), id]); }
    for (const [q, ids] of groups) shade({ ...a, ids, among: q ? [...ids.filter((id) => !apart.has(id)), "~"] : a.among ? a.among.filter((id) => !by.has(id)) : [...new Set(still)] });
  };
  K.lights = (from, to, fps) => {
    if (!list.length) return [];
    const all = names(), n = Math.max(1, Math.round((to - from) * fps));
    return list.map(({ who, made }) => {
      const k = all.indexOf(who);
      if (who !== "sky" && k < 0) throw new Error("keys: the light " + who + " is gone. Lights: sky, " + all.join(", "));
      return { who: who === "sky" ? -1 : k, from, fps, set: Object.fromEntries(Object.entries(made).map(([p, f]) => [p, Array.from({ length: n + 1 }, (_, i) => [f(from + i / fps)].flat().map((x) => Math.round(x * 1e6) / 1e6))])) };
    });
  };
})();
