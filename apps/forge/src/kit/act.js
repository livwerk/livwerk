"use strict";
(() => {
  const { V, Fr, X, Y, Z, Piece, Spot, Point } = K;
  const ONE = Object.freeze({ m: [X, Y, Z], t: [0, 0, 0] });
  const point = (a, p) => V.add(a.t, Fr.app(a.m, p));
  const then = (a, b) => ({ m: b.m.map((c) => Fr.app(a.m, c)), t: point(a, b.t) });
  const EASE = {
    linear: (p) => p,
    in: (p) => p * p,
    out: (p) => 1 - (1 - p) * (1 - p),
    inout: (p) => p * p * (3 - 2 * p),
    back: (p) => 1 + 2.7 * (p - 1) ** 3 + 1.7 * (p - 1) ** 2,
    step: (p) => (p < 1 ? 0 : 1),
  };
  K.ease = (name, who) => {
    if (name === undefined) return EASE.inout;
    if (!EASE[name]) throw new Error(who + " ease must be " + Object.keys(EASE).join(", ") + ", got " + name);
    return EASE[name];
  };
  const KEYS = ["at", "for", "to", "hop", "hops", "spin", "lean", "grow", "roll", "pop", "hide", "every", "about", "ease"];
  const acts = new Map();
  const plain = (x) => x && K.record(x);

  API.go = (who, o = {}) => {
    const list = K.flat(typeof who === "string" ? API.solid(who) : who);
    if (!list.length || list.some((p) => !(p instanceof Piece))) throw new Error("go expects a part, parts or object name first: go(hat, { at: 1, for: 0.5, to: { up: 0.3 } })");
    list.forEach((p) => K.touch(p.parent));
    if (K.swims(o)) {
      K.launch(list, o);
      return who;
    }
    if (K.physical(o)) {
      K.drop(list, o);
      return who;
    }
    const odd = Object.keys(o).find((k) => !KEYS.includes(k));
    if (odd) throw new Error("Unknown go option " + odd + ". Options: " + KEYS.join(", "));
    for (const p of list) {
      for (let q = p.parent; q; q = q.parent) if (q.kind === "csg") throw new Error(K.say(p) + " is already merged into or subtracted from " + K.say(q) + " and cannot move separately. Move " + K.say(q) + " instead");
      const at = o.at ?? 0, len = o.for ?? (o.pop || o.hide ? 0.45 : o.every ? Infinity : 1);
      if (!Number.isFinite(at) || !(len > 0)) throw new Error("go at and for must be seconds (for must be positive)");
      if (o.to || o.pop) p.afloat = true;
      const l = acts.get(p) ?? [];
      l.push({ ...o, at, len, ease: K.ease(o.ease ?? (o.pop ? "back" : undefined), "go") });
      l.sort((a, b) => a.at - b.at);
      acts.set(p, l);
    }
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
      spots.set(p, { center: mid, foot: [mid[0], lo[1], mid[2]], top: [mid[0], hi[1], mid[2]], r: (hi[1] - lo[1]) / 2 });
    }
    return spots.get(p);
  };
  const pivotOf = (p, a) => {
    const r = rest(p);
    if (a.about !== undefined) return typeof a.about === "string" && r[a.about] ? r[a.about] : K.spot(a.about, "mid0").find(null).p;
    return a.roll || a.spin !== undefined && a.lean === undefined ? r.center : p.hung ? r.top : r.foot;
  };
  const offsetOf = (p, a) => {
    if (a.to === undefined) return [0, 0, 0];
    if (plain(a.to)) return K.offset(a.to, () => 0, K.say(p) + " to");
    return V.sub(K.spot(a.to, "above").find(null).p, rest(p).foot);
  };

  const own = (p, t) => {
    let now = ONE;
    for (const a of acts.get(p) ?? []) {
      const early = t < a.at;
      if (early && !a.pop) continue;
      const u = early ? 0 : Math.min(1, (t - a.at) / a.len);
      let k = a.ease(u), turn = k;
      if (a.every) {
        const s = t - a.at, fade = Math.min(1, s / Math.min(a.every, 1)) * (Number.isFinite(a.len) ? API.clamp((a.at + a.len - t) / Math.min(a.every, 1), 0, 1) : 1);
        k = API.sind(360 * s / a.every) * fade;
        turn = s / a.every;
      }
      const c = point(now, a.pivot ??= pivotOf(p, a));
      let m = [X, Y, Z], off = V.mul(a.off ??= offsetOf(p, a), k);
      const rot = (axis, deg) => { m = m.map((v) => V.turn(v, axis, deg)); };
      if (a.spin) rot(Y, a.spin * turn);
      if (a.lean) for (const [, d, v] of K.wordsOf(a.lean, K.say(p) + " lean")) rot(V.norm(V.cross(Y, d)), Number(v) * k);
      if (a.roll) {
        const flat = [off[0], 0, off[2]], l = V.len(flat);
        if (l > 1e-9) rot(V.cross(Y, V.norm(flat)), l / Math.max(1e-6, rest(p).r) * 180 / Math.PI);
      }
      if (a.hop) {
        const h = u >= 1 ? 0 : (u * (a.hops ?? 1)) % 1;
        off = V.add(off, [0, a.hop * 4 * h * (1 - h), 0]);
      }
      const size = (a.pop ? Math.max(0.0005, early ? 0 : k) : 1) * (a.hide ? Math.max(0.0005, 1 - k) : 1) * (a.grow !== undefined ? 1 + (a.grow - 1) * k : 1);
      if (size !== 1) m = m.map((v) => V.mul(v, size));
      now = then({ m, t: V.add(V.sub(c, Fr.app(m, c)), off) }, now);
    }
    return now;
  };
  const carrier = (p) => (p.base && p.base.parent === p.parent ? p.base : p.parent ?? p.base);
  K.carrier = carrier;
  K.moves = (p) => {
    for (let q = p, i = 0; q && i < 64; q = carrier(q), i++) if (acts.has(q) || q.sim || q.freed || K.swimming(q)) return true;
    return false;
  };
  K.stirs = (p, top) => {
    for (let q = p, i = 0; q && q !== top && i < 64; q = carrier(q), i++) if (acts.has(q) || q.sim || q.freed || K.swimming(q)) return true;
    return false;
  };
  K.delta = (p, t) => {
    const up = carrier(p), mine = K.swimming(p) ? K.swimAt(p, t) : acts.has(p) ? own(p, t) : ONE;
    const base = up && K.moves(up) ? K.delta(up, t) : ONE;
    return base === ONE ? mine : mine === ONE ? base : then(base, mine);
  };
  K.moved = (p, t, q) => point(K.delta(p, t), q);
  K.box = box;
  K.acting = () => acts.size > 0;

  const swum = (p) => {
    for (let q = p; q; q = q.parent) if (K.swimming(q)) return true;
    return false;
  };
  const leaves = (p) => (K.leaf(p) ? [p] : p.kids.flatMap(leaves));
  K.tracks = (from, to, fps) => {
    const n = Math.max(1, Math.round((to - from) * fps)), out = [];
    for (const p of K.all) {
      if (!K.leaf(p) || !p.ids || !K.moves(p) || swum(p)) continue;
      const keys = Array.from({ length: n + 1 }, (_, i) => { const d = K.delta(p, from + i / fps); return [...d.m[0], ...d.m[1], ...d.m[2], ...d.t].map((x) => Math.round(x * 1e6) / 1e6); });
      const same = keys.every((k) => k.every((x, i) => x === keys[0][i]));
      if (same && keys[0].every((x, i) => x === [1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0][i])) continue;
      if (p.shared) throw new Error(K.say(p) + " has been batched with identical parts and cannot move separately. Use go before rendering");
      out.push({ ids: p.ids, from, fps, m: same ? [keys[0]] : keys });
    }
    return out;
  };
  K.leavesOf = leaves;
  K.isPlain = plain;
})();
