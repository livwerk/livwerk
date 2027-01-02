"use strict";
(() => {
  const { V, Piece } = K;
  const tanks = [], damps = [];
  const round = (v) => v.map((x) => Math.round(x * 1e6) / 1e6);
  const clean = (x) => JSON.parse(JSON.stringify(x));
  const KINDS = {
    water: { look: { tint: "#f2fbff", clarity: 1.2 } },
    tea: { look: { tint: "#b8621b", clarity: 0.03 } },
    wine: { look: { tint: "#8c0f2a", clarity: 0.012 } },
    juice: { viscosity: 0.003, look: { color: "#f29a1f", rough: 0.12, soft: 1.2, soft_color: "#ffb13d", coat: 1 } },
    milk: { density: 1030, viscosity: 0.002, tension: 0.05, look: { color: "#f7f1e4", rough: 0.15, soft: 1.2, soft_color: "#fff0d8", coat: 1 } },
    oil: { density: 920, viscosity: 0.08, tension: 0.032, look: { tint: "#e3b53a", clarity: 0.05, ior: 1.47 } },
    honey: { density: 1420, viscosity: 9, tension: 0.07, cling: 2, look: { tint: "#d98a14", clarity: 0.018, ior: 1.49 } },
    chocolate: { density: 1200, viscosity: 2.5, tension: 0.05, cling: 1.6, look: { color: "#3a1c0f", rough: 0.2, coat: 0.8 } },
    paint: { density: 1300, viscosity: 0.6, tension: 0.035, cling: 1.6, look: { color: "#2f6fb0", rough: 0.18, coat: 1 } },
  };
  const OWN = ["kind", "density", "viscosity", "tension", "cling", "color", "clarity", "mat"];
  const brew = (x, who) => {
    const o = typeof x === "string" ? { kind: x } : x ?? {}, odd = Object.keys(o).find((k) => !OWN.includes(k)), kind = o.kind ?? "water";
    if (odd) throw new Error(who + " liquid does not recognize " + odd + ". Options: " + OWN.join(", "));
    if (!KINDS[kind]) throw new Error(who + " liquid must be " + Object.keys(KINDS).join(", ") + " or { kind: \"water\", color, clarity, viscosity, tension, density }, got " + kind);
    const { look, ...own } = KINDS[kind], { color, clarity, mat, kind: _, ...more } = o;
    const worn = { ...look, ...(color === undefined ? {} : look.tint ? { tint: color } : { color }), ...(clarity === undefined ? {} : { clarity }) };
    return { spec: { density: 1000, viscosity: 0.001, tension: 0.072, cling: 1, ...own, ...more }, look: worn, mat };
  };
  const paint = (name, { look, mat }) => {
    if (mat !== undefined) return K.paint(mat);
    const id = K.unique("liquid " + name), { tint, clarity = 1, ior = 1.33, color, rough, soft, soft_color, coat } = look, quiet = K.quiet;
    K.quiet = true;
    try {
      if (!tint) return K.paint({ name: id, color, rough, soft, soft_color, coat });
      const absorb = K.linear(tint, name).map((x) => Math.min(400, -Math.log(API.clamp(x, 0.004, 0.985)) / clarity));
      API.forge.call("mat.set", { name: id, color: "#ffffff", set: { "surf.transmit": 1, "surf.ior": ior, "surf.rough": 0.03, "surf.absorb": absorb } });
      return id;
    } finally {
      K.quiet = quiet;
    }
  };
  class Liquid {
    constructor(name, who, liquid, grain) {
      Object.assign(this, { name, id: "~" + K.fresh(name), made: brew(liquid, who), grain, spouts: [], bursts: [], fills: [], fine: 1, seed: 1 });
      tanks.push(this);
    }
    toString() { return this.name; }
  }
  K.Liquid = Liquid;
  const known = (o, l, who) => {
    const odd = Object.keys(o).find((k) => !l.includes(k));
    if (odd) throw new Error(who + " does not recognize " + odd + ". Options: " + l.join(", "));
  };
  const into = (o, who, name, grain) => {
    if (o.into === undefined) return new Liquid(o.name ?? name, who, o.liquid, grain);
    if (!(o.into instanceof Liquid)) throw new Error(who + " into expects what an earlier pour or splash returned");
    if (o.liquid !== undefined) throw new Error(who + " with into takes the liquid it joins. Remove liquid");
    if (grain !== undefined && o.into.grain !== undefined) o.into.grain = Math.min(o.into.grain, grain);
    return o.into;
  };
  const fine = (o, who) => { const f = o.fine ?? 1; if (!(f > 0.2 && f <= 4)) throw new Error(who + " fine must be between 0.2 and 4"); return f; };
  const POUR = ["at", "for", "rate", "radius", "speed", "dir", "rough", "liquid", "into", "fine", "name", "seed"];
  API.pour = (where, o = {}) => {
    known(o, POUR, "pour");
    const at = o.at ?? 0, len = o.for ?? 2, radius = o.radius ?? 0.006, rate = o.rate ?? 0.08;
    if (!(at >= 0) || !(len > 0) || !(radius > 0) || !(rate > 0)) throw new Error("pour expects at and for in seconds, radius in meters and rate in liters per second: pour(jug.spout, { at: 1, for: 2, rate: 0.08, radius: 0.006 })");
    const spot = K.spot(where, "mid0"), f = spot.find(null), liters = rate * len;
    const grain = Math.max(Math.min(radius * 0.52, 0.006), Math.cbrt(liters / 1000 / 24000)) / Math.cbrt(fine(o, "pour"));
    const tank = into(o, "pour", "pour", grain), way = o.dir === undefined ? null : K.offset(o.dir, () => 0, "pour dir"), side = f.n && Math.abs(f.n[1]) < 0.9 ? V.add(V.norm([f.n[0], 0, f.n[2]]), [0, -0.15, 0]) : [0, -1, 0];
    tank.seed = o.seed ?? tank.seed;
    tank.spouts.push({ spot, dir: V.norm(way ?? side), turns: !way, from: at, to: at + len, radius, rough: o.rough ?? 0.3, speed: o.speed ?? rate / 1000 / (Math.PI * radius * radius) });
    return tank;
  };
  const SPLASH = ["at", "volume", "speed", "spread", "dir", "liquid", "into", "fine", "name", "seed"];
  API.splash = (where, o = {}) => {
    known(o, SPLASH, "splash");
    const volume = o.volume ?? 0.05, speed = o.speed ?? 2, spread = o.spread ?? 0.5;
    if (!(volume > 0) || !(speed > 0) || !(spread >= 0 && spread <= 1)) throw new Error("splash expects volume in liters, speed in m/s and spread between 0 (straight up) and 1 (flat): splash(table.top, { at: 1, volume: 0.05, speed: 2, spread: 0.5 })");
    const spot = K.spot(where, "above"), f = spot.find(null), tank = into(o, "splash", "splash", API.clamp(Math.cbrt(volume / 1000 / 11000), 0.001, 0.008) / Math.cbrt(fine(o, "splash")));
    tank.seed = o.seed ?? tank.seed;
    tank.bursts.push({ spot, at: o.at ?? 0, volume: volume / 1000, speed, spread, way: o.dir === undefined ? f.n ?? [0, 1, 0] : K.offset(o.dir, () => 0, "splash dir") });
    return tank;
  };
  const FLUID = ["fill", "liquid", "into", "fine", "name", "seed"];
  API.fluid = (cup, o = {}) => {
    known(o, FLUID, "fluid");
    const fill = o.fill ?? 0.8, list = K.flat(typeof cup === "string" ? API.solid(cup) : cup);
    if (!list.length || list.some((p) => !(p instanceof Piece))) throw new Error("fluid expects the container first: fluid(cup, { fill: 0.8, liquid: \"tea\" })");
    if (!(fill > 0 && fill <= 1)) throw new Error("fluid fill is the share of the container, above 0 up to 1");
    const tank = into(o, "fluid", "fluid", undefined);
    tank.grain = undefined;
    tank.fine = fine(o, "fluid");
    tank.seed = o.seed ?? tank.seed;
    tank.fills.push({ list, fill });
    return tank;
  };
  const WET = ["at", "amount", "until", "dry", "soak"];
  API.wet = (who, o = {}) => {
    known(o, WET, "wet");
    const list = K.flat(typeof who === "string" ? API.solid(who) : who);
    if (!list.length || list.some((p) => !(p instanceof Piece))) throw new Error("wet expects a part or parts first: wet(shirt, { dry: 8 }) gets wet where liquid touches it, wet(shirt, { at: 1, amount: 1 }) all over");
    if (o.amount !== undefined && !(o.amount >= 0 && o.amount <= 1)) throw new Error("wet amount must be between 0 and 1");
    damps.push({ list, o });
    return who;
  };
  K.wetting = () => tanks.length > 0 || damps.length > 0;
  K.tanked = (secs) => tanks.map((t) => ({
    id: t.id, seed: t.seed, fine: t.fine, fills: t.fills.map(({ list, fill }) => ({ fill, ids: [...new Set(list.flatMap((p) => K.leavesOf(p)).flatMap((q) => q.ids ?? []))] })), mat: t.worn ??= paint(t.name, t.made), brew: { ...t.made.spec, grain: t.grain },
    spouts: t.spouts.map(({ spot, dir, turns, ...s }) => {
      const p = spot.find(null).p, who = spot.piece, moves = who && K.moves(who), n = moves ? Math.ceil(Math.min(secs, s.to) * 60) + 2 : 1;
      const path = Array.from({ length: n }, (_, i) => {
        if (!moves) return round([...p, ...dir]);
        const d = K.delta(who, i / 60);
        return round([...K.moved(who, i / 60, p), ...(turns ? K.Fr.app(d.m, dir) : dir)]);
      });
      return { ...s, path, fps: 60 };
    }),
    bursts: t.bursts.map(({ spot, way, ...b }) => ({ ...b, p: round(spot.piece && K.moves(spot.piece) ? K.moved(spot.piece, b.at, spot.find(null).p) : spot.find(null).p), n: round(V.norm(way)) })),
  }));
  K.damped = () => damps.map(({ list, o }) => {
    const ids = [...new Set(list.flatMap((p) => K.leavesOf(p)).flatMap((q) => q.ids ?? []))];
    return { ids, hand: o.amount !== undefined && !(tanks.length && o.at === undefined), ...o };
  });
  K.dampen = (woven) => {
    const l = K.damped(), ids = l.flatMap((x) => x.ids).filter((id) => !woven.includes(id));
    if (ids.length) API.forge.call("sim.dice", clean({ ids, edge: 0.012 }));
    return l;
  };
})();
