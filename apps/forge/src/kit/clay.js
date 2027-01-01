"use strict";
(() => {
  const { V, Piece } = K, { then } = K.affine, USE = "become expects a piece and what it turns into: become(ball, star, { at: 1, for: 0.8 })";
  const shown = new Map(), clays = new Map();
  const note = (p, t, on) => shown.set(p, [...(shown.get(p) ?? []), { t, on }].sort((a, b) => a.t - b.t));
  const away = (p, t) => {
    const l = shown.get(p), k = l.findLastIndex((x) => x.t <= t);
    return k < 0 ? l[0].on : !l[k].on;
  };
  const tiny = (p, t, now) => K.shaped(now, K.restOf(p).foot, { size: [0.0005, 0.0005, 0.0005] });
  const plain = K.delta;
  const blend = (a, b, k) => ({ m: a.m.map((v, i) => V.add(V.mul(v, 1 - k), V.mul(b.m[i], k))), t: V.add(V.mul(a.t, 1 - k), V.mul(b.t, k)) });
  K.delta = (p, t) => {
    const c = clays.get(p);
    if (c) {
      if (t < c.at || t >= c.to) return K.shaped({ m: [[1, 0, 0], [0, 1, 0], [0, 0, 1]], t: [0, 0, 0] }, c.core, { size: [0.02, 0.02, 0.02] });
      const big = K.shaped({ m: [[1, 0, 0], [0, 1, 0], [0, 0, 1]], t: [0, 0, 0] }, c.core, { size: [c.grow, c.grow, c.grow] });
      return then(blend(plain(c.a, c.at), plain(c.b, c.to), c.ease((t - c.at) / (c.to - c.at))), big);
    }
    return shown.has(p) && away(p, t) ? tiny(p, t, plain(p, t)) : plain(p, t);
  };
  K.melts = (p) => clays.has(p) || shown.has(p);
  K.meltEnd = () => [...clays.values()].reduce((m, c) => Math.max(m, c.to), 0);
  K.meltList = () => [...new Map([...clays.values()].map((c) => [c.a.name + c.at, c])).values()].map((c) => ({ who: c.a, what: "become", at: c.at, to: c.to, into: c.b.name }));
  API.become = (from, into, o = {}) => {
    K.known(o, ["at", "for", "ease", "fine"], "become");
    const [[a], [b]] = [from, into].map((x) => { const l = K.cast(x, USE); if (l.length !== 1) throw new Error(USE + ". Group several pieces first"); return l; });
    if (a === b) throw new Error("become needs two different pieces, got " + K.say(a) + " twice");
    const at = (o.at ?? 0) + K.since, secs = o.for ?? 1, fine = o.fine ?? 1;
    if (!Number.isFinite(at) || !(secs > 0)) throw new Error("become at and for must be seconds (for must be positive)");
    const clash = [...clays.values()].find((c) => c.a === a && c.to > at && c.at < at + secs);
    if (clash) throw new Error(K.say(a) + " already turns into " + K.say(clash.b) + " from " + clash.at + " to " + clash.to + " s. Start the next one after it");
    for (const p of [a, b]) K.touch(p);
    const [x, y] = [a, b].map((p) => K.leavesOf(p).filter((q) => !q.hidden).flatMap((q) => K.flat(q.build()))), ease = o.ease ?? "inout";
    K.ready(null, [a, b].flatMap(K.leavesOf).flatMap((q) => K.matsOf(q)));
    const r = API.forge.call("clip.clay", { id: K.unique("clay." + a.name), from: x, to: y, levels: Math.max(1, Math.min(4, Math.round(2 + fine))) }), curve = K.ease(ease, "become");
    [a, b].forEach((p, i) => { if (r.off[i] > r.size[i] * 0.02) engine.call("__warn", "The clay between " + K.say(a) + " and " + K.say(b) + " cannot follow parts of " + K.say(p) + ": off by " + (r.off[i] * 100).toFixed(1) + " cm. Thin or hollow parts are covered over. Use a fuller shape or shorten for"); });
    note(a, at, false);
    note(b, at + secs, true);
    const span = (v) => [[at - K.since, v[0]], [at + secs - K.since, v[1]]], lit = (c) => { const top = Math.max(...c); return top > 1e-6 ? { color: c.map((v) => v / top), power: top } : 0; };
    const same = (v) => JSON.stringify(v[0]) === JSON.stringify(v[1]);
    for (const x of r.parts) {
      const p = new Piece("clay", "mesh", { id: x.id }, { float: true, through: true });
      clays.set(p, { a, b, at, to: at + secs, ease: curve, core: r.core, grow: r.grow });
      K.faceKeys(p, { clay: span([0, 1]) }, ease);
      const set = Object.fromEntries([["color", x.color], ["rough", x.rough], ["metal", x.metal], ["glow", x.glow.map(lit)]].filter(([, v]) => !same(v)).map(([k, v]) => [k, span(v)]));
      if (Object.keys(set).length) API.keys(p, set, { ease });
    }
    K.links.push([a, b]);
    K.turnover();
    return into;
  };
})();
