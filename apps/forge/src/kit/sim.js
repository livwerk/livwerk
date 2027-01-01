"use strict";
(() => {
  const { V, X, Y, Z, Piece } = K;
  const list = [];
  const KEYS = ["at", "fall", "break", "cloth", "jelly", "push", "turn", "spin", "bounce", "heavy", "grip", "tough", "pin", "stiff", "inner", "seed"];
  const round = (v) => v.map((x) => Math.round(x * 1e6) / 1e6);
  K.physical = (o) => o.fall || o.break || o.cloth || o.jelly;
  K.drop = (l, o) => {
    const odd = Object.keys(o).find((k) => !KEYS.includes(k));
    if (odd) throw new Error("Unknown go physics option for fall, break, cloth or jelly: " + odd + ". Options: " + KEYS.join(", "));
    for (const p of l) {
      p.sim = true;
      p.afloat = true;
      list.push({ p, o });
    }
  };
  const speed = (o, who) => (o === undefined ? undefined : round(K.offset(o, () => 0, who)));
  const whirl = (o, who) => {
    let v = o.spin ? [0, o.spin, 0] : [0, 0, 0];
    for (const [, d, x] of K.wordsOf(o.turn, who + " turn")) v = V.add(v, V.mul(V.norm(V.cross(Y, d)), Number(x)));
    return round(V.mul(v, Math.PI / 180));
  };
  const under = (p) => K.all.filter((q) => {
    if (!K.leaf(q) || q.hidden) return false;
    for (let r = q, i = 0; r && i < 64; r = K.carrier(r), i++) {
      if (r === p) return true;
      if (r.sim) return false;
    }
    return false;
  }).flatMap((q) => q.ids ?? []);
  const HOLD = { top: Y, bottom: [0, -1, 0], left: X, right: [-1, 0, 0], front: Z, back: [0, 0, -1] };
  const holds = (pin, p) => (pin === undefined ? [] : [].concat(pin).map((x) => {
    if (x === "corners") return { corners: true };
    if (typeof x === "string") {
      if (!HOLD[x]) throw new Error(K.say(p) + " pin must be " + Object.keys(HOLD).join(", ") + ", corners or a part location");
      return { dir: HOLD[x] };
    }
    return { at: round(K.spot(x, "mid0").find(null).p) };
  }));
  const run = (secs, bake, probe) => {
    const bodies = [], cloths = [];
    for (const { p, o } of list) {
      const ids = [...new Set(under(p))], who = K.say(p);
      if (!ids.length) throw new Error(who + " was not built and cannot fall");
      if (o.cloth || o.jelly) for (const id of ids) cloths.push({ id, jelly: !!o.jelly, hold: holds(o.pin, p), stiff: o.stiff, heavy: o.heavy, grip: o.grip });
      else bodies.push({ ids, at: bake ? 0 : o.at, push: speed(o.push, who + " push"), turn: whirl(o, who), bounce: o.bounce, heavy: o.heavy, grip: o.grip, pieces: o.break === true ? 24 : o.break, tough: o.tough, seed: o.seed, inner: o.inner === undefined ? undefined : K.paint(o.inner) });
    }
    const clean = (x) => JSON.parse(JSON.stringify(x));
    const r = API.forge.call("sim.run", clean({ secs, bake, probe, bodies, cloths, ...K.sampled(0, secs, 60, true), wind: K.air?.wind, gust: K.air?.gust }));
    if (!probe) list.splice(0);
    API.forge.echo(r.cached ? "Physics: reused the saved " + secs.toFixed(1) + " s simulation" : "Physics: simulated " + secs.toFixed(1) + " s in " + (r.ms / 1000).toFixed(1) + " s");
    K.wantsBreak = bodies.some((b) => b.pieces);
    if (r.lost.length) throw new Error("Physics simulation diverged: " + r.lost.slice(0, 5).join(", ") + " fell far away. Check for initial intersections or missing support below");
    return r;
  };
  K.waiting = () => list.length > 0;
  K.forget = () => list.splice(0);
  K.simulate = (secs, keep) => {
    if (!list.length) return null;
    const all = [...list], r = run(secs, false);
    const solid = all.filter(({ o }) => !o.cloth && !o.jelly);
    K.simmed = new Map(solid.map(({ p }) => [p, under(p)[0]]));
    K.simStart = new Map(solid.map(({ p, o }) => [p, o.at ?? 0]));
    K.simFree = solid.filter(({ o }) => o.at > 0).map(({ p, o }) => ({ ids: under(p), at: o.at }));
    K.turnover();
    if (keep) list.push(...all);
    return r;
  };
  API.wind = (o, gust = 0.5) => { K.air = { wind: speed(o, "wind"), gust }; };
  const airs = [];
  const FIRE = ["size", "at", "for", "smoke", "heat", "glow", "color", "seed", "k"], SMOKE = ["size", "at", "for", "thick", "color", "seed", "k"];
  const blaze = (fire) => (where, o = {}) => {
    const l = fire ? FIRE : SMOKE, who = fire ? "fire" : "smoke", odd = Object.keys(o).find((k) => !l.includes(k));
    if (odd) throw new Error(who + " does not recognize " + odd + ". Options: " + l.join(", "));
    airs.push({ fire, where: K.spot(where, "above"), o });
  };
  API.fire = blaze(true);
  API.smoke = blaze(false);
  K.burn = (total) => airs.splice(0).map(({ fire, where, o }) => {
    const at = where.find(null).p, who = where.piece, n = who && K.moves(who) ? Math.ceil(total * 30) + 1 : 1;
    const path = Array.from({ length: n }, (_, i) => round(who ? K.moved(who, i / 30, at) : at));
    const { size, at: from, for: len, ...rest } = o;
    const r = API.forge.call("sim.smoke", JSON.parse(JSON.stringify({ fire, path, secs: total, size: size ?? (fire ? 0.4 : 0.5), from, to: len === undefined ? undefined : (from ?? 0) + len, wind: K.air?.wind, fine: engine.call("__draft", null) ? 0.62 : 1, ...rest })));
    return r.hash;
  }).join("");
  API.simulate = (secs = 4) => {
    if (!list.length) throw new Error("simulate requires a prior go(part, { fall: true }), cloth or jelly");
    const quiet = K.quiet;
    K.quiet = true;
    K.flush();
    try {
      return run(secs, false, true);
    } finally {
      K.quiet = quiet;
    }
  };
  API.settle = (secs = 4) => {
    if (!list.length) throw new Error("settle requires a prior go(part, { fall: true }) to let falling parts come to rest");
    K.quiet = true;
    K.flush();
    const r = run(secs, true);
    K.quiet = false;
    if (!r.calm) API.forge.echo("settle: after " + secs + " seconds some objects are still moving. Allow more time");
    return r;
  };
  API.cloth = (name, size, o = {}) => {
    const [w, d] = Array.isArray(size) ? size : [size, size], cell = o.cell ?? Math.max(Math.max(w, d) / 48, 0.008);
    const id = K.fresh("_" + name);
    const sheet = { w, d, cuts: [Math.max(2, Math.round(w / cell)), Math.max(2, Math.round(d / cell))] };
    const p = K.make(name, "mesh", { id }, o);
    return Object.assign(p, { own: true, redo: ["mesh.plane", sheet] });
  };
})();
