"use strict";
(() => {
  const { V, Fr, X, Y, Z, Piece } = K;
  const ONE = Object.freeze({ m: [X, Y, Z], t: [0, 0, 0] });
  const point = (a, p) => V.add(a.t, Fr.app(a.m, p));
  const then = (a, b) => (a === ONE ? b : b === ONE ? a : { m: b.m.map((c) => Fr.app(a.m, c)), t: point(a, b.t) });
  const undo = (a) => {
    const [x, y, z] = a.m, d = V.dot(x, V.cross(y, z)), r = [V.cross(y, z), V.cross(z, x), V.cross(x, y)].map((v) => V.mul(v, 1 / (Math.abs(d) > 1e-18 ? d : 1e-18)));
    const m = [0, 1, 2].map((i) => [r[0][i], r[1][i], r[2][i]]);
    return { m, t: V.mul(Fr.app(m, a.t), -1) };
  };
  const KEYS = ["at", "for", "to", "hop", "hops", "spin", "lean", "grow", "roll", "pop", "hide", "path", "face", "orbit", "joint", "open", "every", "stagger", "about", "ease"];
  const acts = new Map();
  const plain = (x) => x && K.record(x);
  K.cast = (who, use) => {
    const own = typeof who === "string" ? K.all.filter((p) => p.name === who && !p.hidden) : [], list = K.flat(own.length === 1 ? own : typeof who === "string" ? API.solid(who) : who);
    if (!list.length || list.some((p) => !(p instanceof Piece))) throw new Error(use);
    for (const p of list) for (let q = p.parent; q; q = q.parent) if (q.kind === "csg") throw new Error(K.say(p) + " is already merged into or subtracted from " + K.say(q) + " and cannot move separately. Move " + K.say(q) + " instead");
    return list;
  };
  const big = (g, who) => {
    const v = typeof g === "number" ? [g, g, g] : g;
    if (!Array.isArray(v) || v.length !== 3 || !v.every((x) => Number.isFinite(x) && x >= 0)) throw new Error(who + " grow expects a factor like 1.2 or [width, height, depth] factors like [1.2, 0.8, 1.2], got " + JSON.stringify(g));
    return v;
  };

  API.go = (who, o = {}) => {
    if (K.physical(o) && K.softOnly(who)) return API.release(who, { at: o.at, push: o.push, turn: o.turn });
    if (K.isPlain(o.at)) return API.event(o.at, () => API.go(who, { ...o, at: 0 })), who;
    const list = K.cast(who, "go expects a part, parts or object name first: go(hat, { at: 1, for: 0.5, to: { up: 0.3 } })");
    list.forEach((p) => K.touch(p.parent));
    K.turnover();
    const later = K.since ? { ...o, at: (o.at ?? 0) + K.since } : o;
    if (K.swims(o)) {
      K.launch(list, later);
      return who;
    }
    if (K.physical(o)) {
      K.drop(list, later);
      return who;
    }
    const odd = Object.keys(o).find((k) => !KEYS.includes(k));
    if (odd) K.known(o, KEYS, "go");
    list.forEach((p, i) => {
      const at = (o.at ?? 0) + K.since + i * (o.stagger ?? 0), len = o.for ?? (o.pop || o.hide ? 0.45 : o.every ? Infinity : 1), say = K.say(p) + " go";
      if (!Number.isFinite(at) || !(len > 0)) throw new Error("go at, for and stagger must be seconds (for must be positive)");
      if (o.every !== undefined && !(o.every > 0)) throw new Error(say + " every expects seconds per repetition, got " + JSON.stringify(o.every));
      if (o.orbit !== undefined && (!Number.isFinite(o.orbit) || o.about === undefined)) throw new Error(say + " orbit expects degrees and what to circle: { orbit: 360, about: sun, every: 8 }");
      if (o.to || o.pop || o.path || o.orbit) p.afloat = true;
      const a = { ...o, at, len, ease: K.ease(o.ease ?? (o.pop ? "back" : o.path && o.every ? "linear" : undefined), "go") };
      if (o.grow !== undefined) a.grow = big(o.grow, say);
      if (o.path !== undefined) a.way = K.way(o.path, say);
      if (o.joint !== undefined) K.jointGo(p, o.joint, a);
      if (o.open !== undefined) K.jointOpen(p, o.open, a);
      if ((o.joint ?? o.open) !== undefined && !KEYS.some((k) => !["at", "for", "joint", "open", "every", "stagger", "ease"].includes(k) && o[k] !== undefined)) return;
      const l = acts.get(p) ?? [];
      l.push(a);
      l.sort((a, b) => a.at - b.at);
      acts.set(p, l);
    });
    return who;
  };

  const box = (p) => {
    const f = p.world();
    const sup = (d) => V.dot(f.t, d) + f.s * p.sup(Fr.dirBack(f, d));
    return { hi: [X, Y, Z].map(sup), lo: [X, Y, Z].map((d) => -sup(V.mul(d, -1))) };
  };
  const spots = new Map();
  const rest = (p) => {
    if (!spots.has(p)) {
      const { lo, hi } = box(p), mid = V.mul(V.add(lo, hi), 0.5);
      spots.set(p, { center: mid, foot: [mid[0], lo[1], mid[2]], top: [mid[0], hi[1], mid[2]], r: (hi[1] - lo[1]) / 2, front: V.norm(p.world().m[2]) });
    }
    return spots.get(p);
  };
  const spotted = (p, x) => (typeof x === "string" && rest(p)[x] ? rest(p)[x] : K.spot(x, "mid0").find(null).p);
  const pivotOf = (p, a) => {
    const r = rest(p);
    if (a.way) return r.foot;
    if (a.about !== undefined && a.orbit === undefined) return spotted(p, a.about);
    return a.roll || a.spin !== undefined && a.lean === undefined ? r.center : p.hung ? r.top : r.foot;
  };
  const yaw = (d) => API.atan2d(d[0], d[2]);

  K.shaped = (now, pivot, { off = [0, 0, 0], spin = 0, turns = [], size }) => {
    const c = point(now, pivot);
    let m = size ? [[size[0], 0, 0], [0, size[1], 0], [0, 0, size[2]]] : [X, Y, Z];
    if (spin) m = m.map((v) => V.turn(v, Y, spin));
    for (const [axis, deg] of turns) m = m.map((v) => V.turn(v, axis, deg));
    return then({ m, t: V.add(V.sub(c, Fr.app(m, c)), off) }, now);
  };
  const leans = (p, o, k = 1) => (o ? K.wordsOf(o, K.say(p) + " lean").map(([, d, v]) => [V.norm(V.cross(Y, d)), Number(v) * k]) : []);

  const step = (p, a, t, now) => {
    const early = t < a.at;
    if (early && !a.pop) return now;
    const u = early ? 0 : Math.min(1, (t - a.at) / a.len);
    let k = a.ease(u), turn = k;
    if (a.every) {
      const s = t - a.at, fade = Math.min(1, s / Math.min(a.every, 1)) * (Number.isFinite(a.len) ? API.clamp((a.at + a.len - t) / Math.min(a.every, 1), 0, 1) : 1);
      k = API.sind(360 * s / a.every) * fade;
      turn = Math.min(s, a.len) / a.every;
    }
    const pivot = a.pivot ??= pivotOf(p, a), turns = leans(p, a.lean, k);
    let off = [0, 0, 0], spin = (a.spin ?? 0) * turn;
    if (a.to !== undefined) off = V.mul(plain(a.to) ? a.off ??= K.offset(a.to, () => 0, K.say(p) + " to") : V.sub(a.goal ??= K.spot(a.to, "above").find(null).p, point(now, rest(p).foot)), k);
    if (a.way) {
      const lap = a.every ? (a.way.round ? turn : 1 - Math.abs(1 - (turn * 2) % 2)) : k, s = (a.way.round && lap >= 1 && !a.every ? 1 - 1e-9 : lap) * a.way.long;
      off = V.add(off, V.sub(a.way.at(s), point(now, pivot)));
      const d = V.mul(a.way.dir(s), a.every && !a.way.round && (turn * 2) % 2 > 1 ? -1 : 1);
      if (a.face !== false && Math.hypot(d[0], d[2]) > 0.05) spin += yaw(d) - yaw(Fr.app(now.m, rest(p).front));
    }
    if (a.orbit !== undefined) {
      const mid = (q) => (typeof a.about === "string" && rest(p)[a.about] ? rest(p)[a.about] : K.nowAt(a.about, q)), c = mid(t), here = point(now, pivot);
      off = V.add(off, V.sub(V.add(c, V.turn(V.sub(here, a.hub ??= mid(a.at)), Y, a.orbit * turn)), here));
    }
    if (a.roll) {
      const flat = [off[0], 0, off[2]], l = V.len(flat);
      if (l > 1e-9) turns.push([V.cross(Y, V.norm(flat)), l / Math.max(1e-6, rest(p).r) * 180 / Math.PI]);
    }
    if (a.hop) {
      const h = u >= 1 ? 0 : (u * (a.hops ?? 1)) % 1;
      off = V.add(off, [0, a.hop * 4 * h * (1 - h), 0]);
    }
    const one = (a.pop ? Math.max(0.0005, early ? 0 : k) : 1) * (a.hide ? Math.max(0.0005, 1 - k) : 1), size = a.grow || one !== 1 ? (a.grow ?? [1, 1, 1]).map((g) => one * (1 + (g - 1) * k)) : undefined;
    return K.shaped(now, pivot, { off, spin, turns, size });
  };
  K.acted = (p, t, now) => {
    for (const a of acts.get(p) ?? []) now = step(p, a, t, now);
    return now;
  };
  K.actEnd = () => [...acts.values()].flat().reduce((m, a) => Math.max(m, Number.isFinite(a.len) ? a.at + a.len : a.at + a.every), 0);
  Object.assign(K, { acts, box, restOf: rest, leans, ONE, affine: { point, then, undo }, sized: big, isPlain: plain });
})();
