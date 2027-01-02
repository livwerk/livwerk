"use strict";
(() => {
  const { V, X, Y, Z, Piece } = K;
  const list = [];
  const KEYS = ["at", "fall", "break", "cloth", "jelly", "push", "turn", "spin", "bounce", "heavy", "grip", "tough", "pin", "stiff", "inner", "seed", "spring", "damp", "fine"];
  const round = (v) => v.map((x) => Math.round(x * 1e6) / 1e6);
  K.physical = (o) => o.fall || o.break || o.cloth || o.jelly;
  K.drop = (l, o) => {
    K.known(o, KEYS, "go with fall, break, cloth or jelly");
    for (const p of l) {
      p.sim = true;
      p.afloat = true;
      list.push({ p, o: o.fall ? { ...K.brittle(p), ...o } : o });
    }
  };
  const gather = () => {
    for (let i = list.length; i--;) if (list[i].live) list.splice(i, 1);
    for (const e of K.softs()) {
      e.p.sim = e.p.afloat = true;
      list.push({ ...e, live: true });
    }
    return list.length > 0;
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
  const place = (x, p) => {
    if (x === "corners") return { corners: true };
    if (typeof x === "string") {
      if (!HOLD[x]) throw new Error(K.say(p) + " pin must be " + Object.keys(HOLD).join(", ") + ", corners or a part location");
      return { dir: HOLD[x] };
    }
    const side = K.sideOf(x);
    return side ? { dir: round(side.dir) } : { at: round(K.spot(x, "mid0").find(null).p) };
  };
  const GRAB = ["spot", "by", "from", "until"];
  const holds = (pin, p) => (pin === undefined ? [] : [].concat(pin).map((x) => {
    if (!K.isPlain(x) || x.spot === undefined) return place(x, p);
    const by = x.by === undefined ? undefined : K.leavesOf(x.by)[0]?.ids?.[0];
    K.known(x, GRAB, K.say(p) + " pin", "Use { spot: \"top\", until: 2 } or { spot: \"corners\", by: hand, from: 1, until: 3 }");
    return { ...place(x.spot, p), from: x.from, until: x.until, by };
  }));
  const weight = (p, o) => {
    const own = K.physicsSet(p);
    return { bounce: o.bounce ?? own?.bounce, grip: o.grip ?? own?.friction, heavy: o.heavy, mass: K.physicsOf(p).mass * (o.heavy ?? 1) };
  };
  const blame = (fault, softened) => {
    const [id, p] = [...softened].find(([x]) => fault.includes(" s: " + x + " ")) ?? [];
    if (!p?.of) return "";
    const why = K.say(p) + " is soft, of " + K.lit(p.of.name);
    return p.ids?.includes(id) ? ". " + why : ". Cause: " + id + " hangs on or rests on " + K.say(p) + ", and " + why + ". Give " + K.say(p) + " a firm material";
  };
  const run = (secs, bake, probe, keep) => {
    K.comb?.();
    const bodies = [], cloths = [], softened = new Map();
    for (const { p, o } of list) {
      const ids = [...new Set(under(p))], who = K.say(p);
      if (!ids.length) throw new Error(who + " was not built and cannot fall");
      if (o.cloth || o.jelly) for (const id of ids) softened.set(id, p), cloths.push({ id, jelly: !!o.jelly, at: bake ? 0 : o.at, push: speed(o.push, who + " push"), turn: whirl(o, who), hold: holds(o.pin, p), stiff: o.stiff, heavy: o.heavy, grip: o.grip, damp: o.damp, spring: o.spring, bounce: o.bounce, cells: o.fine === undefined ? undefined : Math.round(500 * o.fine) });
      else bodies.push({ ids, own: !!p.of, at: bake ? 0 : o.at, push: speed(o.push, who + " push"), turn: whirl(o, who), ...weight(p, o), pieces: o.break === true ? 24 : o.break, tough: o.tough, seed: o.seed, inner: o.inner === undefined ? undefined : K.paint(o.inner) });
    }
    K.sweepUp();
    const clean = (x) => JSON.parse(JSON.stringify(x)), ropes = K.lines(), soft = cloths.filter((c) => c.jelly);
    for (const c of soft) API.forge.call("sim.dice", clean({ ids: [c.id], cells: c.cells }));
    const r = API.forge.call("sim.run", clean({ secs, bake, probe, bodies, cloths, ropes, pours: K.tanked(secs), wets: K.dampen(cloths.map((c) => c.id)), ...K.sampled(0, secs, 60, true), wind: K.air?.wind, gust: K.air?.gust }));
    if (!probe && !keep) K.forget();
    API.forge.echo(r.cached ? "Physics: reused the saved " + secs.toFixed(1) + " s simulation" : "Physics: simulated " + secs.toFixed(1) + " s in " + (r.ms / 1000).toFixed(1) + " s");
    if (r.told.fault) engine.call("__warn", "Physics stopped early. " + r.told.fault + blame(r.told.fault, softened));
    K.wantsBreak = bodies.some((b) => b.pieces);
    if (r.lost.length) throw new Error("Physics simulation diverged: " + r.lost.slice(0, 5).join(", ") + " fell far away. Check for initial intersections or missing support below");
    return r;
  };
  K.waiting = gather;
  K.forget = () => { if (list.some((x) => x.live)) K.spend(); list.splice(0); };
  K.simulate = (secs, keep, probe) => {
    if (!gather() && !K.lines().length && !K.wetting()) return null;
    const all = [...list], r = run(secs, false, probe, keep);
    if (probe) return r;
    const solid = all.filter(({ o }) => !o.cloth && !o.jelly);
    K.simmed = new Map(solid.map(({ p }) => [p, under(p)[0]]));
    K.simStart = new Map(solid.map(({ p, o }) => [p, o.at ?? 0]));
    K.simFree = solid.filter(({ o }) => o.at > 0).map(({ p, o }) => ({ ids: under(p), at: o.at }));
    K.simSoft = new Set(all.filter((x) => !solid.includes(x)).flatMap(({ p }) => K.leavesOf(p)));
    K.turnover();
    return r;
  };
  API.wind = (o, gust = 0.5) => { K.air = { wind: speed(o, "wind"), gust }; };
  const airs = [];
  const FIRE = ["size", "at", "for", "smoke", "heat", "glow", "color", "seed", "k"], SMOKE = ["size", "at", "for", "thick", "color", "seed", "k"];
  const blaze = (fire) => (where, o = {}) => {
    const l = fire ? FIRE : SMOKE, who = fire ? "fire" : "smoke";
    K.known(o, l, who);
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
  const nameOf = (x) => (typeof x === "string" ? [x] : x instanceof K.Liquid ? [x.id] : K.flat(x).flatMap((p) => K.leavesOf(p).flatMap((q) => q.ids ?? [])));
  const report = (r) => {
    const among = (id, x) => { const l = nameOf(x); return l.includes(id) || l.some((n) => id.startsWith(n + ".shard.")); };
    const parts = (x) => nameOf(x).map((id) => r.told.soft[id]).filter(Boolean);
    const names = new Map(K.all.filter((p) => p.ids && K.leaf(p)).flatMap((p) => p.ids.map((id) => [id, p.name])));
    const named = (id) => { const [own, bit] = id.split(".shard."); return (names.get(own) ?? own) + (bit ? ".shard." + bit : ""); };
    const led = (x) => x instanceof Piece && K.moves(x) && !nameOf(x).some((id) => r.told.moved.includes(id));
    const carried = (p, t) => {
      const b = K.box(p), c = Array.from({ length: 8 }, (_, i) => K.moved(p, t, [0, 1, 2].map((k) => (i >> k & 1 ? b.hi[k] : b.lo[k])))), mid = (s) => K.moved(p, s, V.mul(V.add(b.lo, b.hi), 0.5));
      return { center: round(mid(t)), low: round([0, 1, 2].map((k) => Math.min(...c.map((q) => q[k])))), high: round([0, 1, 2].map((k) => Math.max(...c.map((q) => q[k])))), velocity: round(V.mul(V.sub(mid(t + 1 / 120), mid(t)), 120)) };
    };
    const at = (x, t) => { const times = [].concat(t), l = led(x) ? times.map((s) => carried(x, s)) : API.forge.call("sim.at", { ids: nameOf(x).flatMap((id) => [id, ...r.shards.filter((s) => s.startsWith(id + ".shard."))]), times }); return Array.isArray(t) ? l : l[0]; };
    const hits = (a, b) => r.told.hits.filter((h) => (a === undefined || among(h.a, a) && (b === undefined || among(h.b, b)) || among(h.b, a) && (b === undefined || among(h.a, b)))).map((h) => ({ time: h.t, a: named(h.a), b: named(h.b), at: h.at, normal: h.n, velocity: h.v, speed: h.speed, impulse: h.push }));
    const inside = (liquid, who, t = K.tried) => {
      const l = K.flat(who).map((p) => at(p, t)), d = liquid instanceof K.Liquid ? r.told.soft[liquid.id].grain : 0;
      if (!(liquid instanceof K.Liquid)) throw new Error("inside expects what pour or splash returned, then a part: run.inside(water, cup, 2)");
      return API.forge.call("sim.share", { id: liquid.id, t, low: [0, 1, 2].map((k) => Math.min(...l.map((b) => b.low[k])) - d), high: [0, 1, 2].map((k) => Math.max(...l.map((b) => b.high[k])) + d) }).inside;
    };
    return { inside, fault: r.told.fault ?? null, calm: r.calm, cached: r.cached, ms: r.ms, cost: r.told.cost, breaks: r.breaks.map(([id, t]) => [named(id), t]), hits, at, of: (x) => parts(x)[0] ?? null, landed: (x) => parts(x)[0]?.landed ?? hits(x)[0]?.time ?? null };
  };
  API.simulate = (secs = 4) => {
    const quiet = K.quiet;
    K.quiet = true;
    K.flush();
    try {
      if (!gather() && !K.cords.length && !K.wetting() && !K.hitsLeft()) throw new Error("simulate has nothing to move: release(part), a cloth or soft part with of, go(part, { fall: true }), a rope, pour or splash");
      K.tried = secs;
      if (K.hitsLeft()) K.unfold(secs, true);
      gather();
      return report(run(secs, false, true));
    } finally {
      K.quiet = quiet;
    }
  };
  API.settle = (secs = K.tried ?? 4) => {
    K.quiet = true;
    K.flush();
    if (!gather() && !K.cords.length && !K.wetting() && !K.hitsLeft()) throw new Error("settle has nothing to move: release(part), a cloth or soft part with of, go(part, { fall: true }), a rope, pour or splash");
    if (K.hitsLeft()) K.unfold(secs, true);
    gather();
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
    return Object.assign(p, { own: true, woven: true, afloat: p.afloat || !!p.of, redo: ["mesh.plane", sheet] });
  };
})();
