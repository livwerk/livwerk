"use strict";
(() => {
  const { V, Piece } = K;
  const tanks = [], damps = [];
  const round = (v) => v.map((x) => Math.round(x * 1e6) / 1e6);
  const clean = (x) => JSON.parse(JSON.stringify(x));
  const brew = (x, who) => {
    const { kind, mat, ...more } = typeof x === "string" ? { kind: x } : x ?? {}, { density, viscosity, tension, cling, tinted, name } = K.stuff({ like: kind ?? "water", ...more }, who);
    if (viscosity === undefined) throw new Error(who + " needs a liquid such as water, tea, oil or honey, and " + name + " is solid");
    const { color, ...look } = tinted;
    return { spec: { density, viscosity, tension, cling }, look: look.tint && color ? { ...look, tint: color } : tinted, mat };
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
    if (o.into === undefined) return new Liquid(o.name ?? name, who, o.of ?? o.liquid, grain);
    if (!(o.into instanceof Liquid)) throw new Error(who + " into expects what an earlier pour or splash returned");
    if ((o.of ?? o.liquid) !== undefined) throw new Error(who + " with into takes the liquid it joins. Remove of");
    if (grain !== undefined && o.into.grain !== undefined) o.into.grain = Math.min(o.into.grain, grain);
    return o.into;
  };
  const fine = (o, who) => { const f = o.fine ?? 1; if (!(f > 0.2 && f <= 4)) throw new Error(who + " fine must be between 0.2 and 4"); return f; };
  const POUR = ["at", "for", "of", "liters", "rate", "radius", "speed", "dir", "rough", "liquid", "into", "fine", "name", "seed"];
  API.pour = (where, o = {}) => {
    known(o, POUR, "pour");
    const at = o.at ?? 0, len = o.for ?? 2, radius = o.radius ?? 0.006, rate = o.liters === undefined ? o.rate ?? 0.08 : o.liters / len;
    if (!(K.isPlain(at) || at >= 0) || !(len > 0) || !(radius > 0) || !(rate > 0)) throw new Error("pour expects at and for in seconds, radius in meters and rate in liters per second: pour(jug.spout, { at: 1, for: 2, rate: 0.08, radius: 0.006 })");
    const spot = K.spot(where, "mid0"), f = spot.find(null), liters = rate * len;
    const grain = Math.max(Math.min(radius * 0.52, 0.006), Math.cbrt(liters / 1000 / 24000)) / Math.cbrt(fine(o, "pour"));
    const tank = into(o, "pour", "pour", grain), way = o.dir === undefined ? null : K.offset(o.dir, () => 0, "pour dir"), side = f.n && Math.abs(f.n[1]) < 0.9 ? V.add(V.norm([f.n[0], 0, f.n[2]]), [0, -0.15, 0]) : [0, -1, 0];
    tank.seed = o.seed ?? tank.seed;
    const spout = { spot, dir: V.norm(way ?? side), turns: !way, radius, rough: o.rough ?? 0.3, speed: o.speed ?? rate / 1000 / (Math.PI * radius * radius) };
    K.onset(at, (t) => Object.assign(spout, { from: t, to: t + len }));
    tank.spouts.push(spout);
    return tank;
  };
  const SPLASH = ["at", "of", "liters", "volume", "speed", "spread", "dir", "liquid", "into", "fine", "name", "seed"];
  API.splash = (where, o = {}) => {
    known(o, SPLASH, "splash");
    const volume = o.liters ?? o.volume ?? 0.05, speed = o.speed ?? 2, spread = o.spread ?? 0.5;
    if (!(volume > 0) || !(speed > 0) || !(spread >= 0 && spread <= 1)) throw new Error("splash expects volume in liters, speed in m/s and spread between 0 (straight up) and 1 (flat): splash(table.top, { at: 1, volume: 0.05, speed: 2, spread: 0.5 })");
    const spot = K.spot(where, "above"), f = spot.find(null), tank = into(o, "splash", "splash", API.clamp(Math.cbrt(volume / 1000 / 11000), 0.001, 0.008) / Math.cbrt(fine(o, "splash")));
    tank.seed = o.seed ?? tank.seed;
    const burst = { spot, volume: volume / 1000, speed, spread, way: o.dir === undefined ? f.n ?? [0, 1, 0] : K.offset(o.dir, () => 0, "splash dir") };
    K.onset(o.at ?? 0, (t) => { burst.at = t; });
    tank.bursts.push(burst);
    return tank;
  };
  const FLUID = ["fill", "of", "liquid", "into", "fine", "name", "seed"];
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
  K.wetting = () => tanks.length > 0 || damps.length > 0 || K.drinks().some((p) => p.opts.wet > 0);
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
  const soaked = () => {
    const named = new Set(damps.flatMap((d) => d.list.flatMap(K.leavesOf)));
    return K.drinks().filter((p) => p.opts.wet > 0 || tanks.length && !named.has(p)).map((p) => ({ list: [p], o: { edge: Math.max(0.012, ...p.bounds().size.map((x) => x / 100)), ...(p.opts.wet > 0 && { at: -1, amount: p.opts.wet }) } }));
  };
  K.damped = () => [...damps, ...soaked()].map(({ list, o }) => {
    const ids = [...new Set(list.flatMap((p) => K.leavesOf(p)).flatMap((q) => q.ids ?? []))];
    return { ids, hand: o.amount !== undefined && !(tanks.length && o.at === undefined), ...o };
  });
  K.dampen = (woven) => {
    const l = K.damped();
    for (const { ids, edge = 0.012 } of l) {
      const left = ids.filter((id) => !woven.includes(id));
      if (left.length) API.forge.call("sim.dice", clean({ ids: left, edge }));
    }
    return l;
  };
})();
