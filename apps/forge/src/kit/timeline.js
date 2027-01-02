"use strict";
(() => {
  const { V, Fr, X, Y, Z, Piece, Spot, Point, ONE, acts } = K, { point, then, undo } = K.affine;
  const MOVE = ["to", "spin", "lean", "grow", "stretch", "hide", "about"], SKIN = K.SKIN = ["color", "rough", "metal", "glow"];
  const keyed = new Map(), lives = new Map(), rides = new Map();
  let turn = 0, memo = new Map();
  K.turnover = () => { turn++; memo = new Map(); };
  K.mark = () => turn;
  K.settleRides = () => { turn++; memo = new Map(); };
  const push = (m, p, x) => { m.set(p, [...(m.get(p) ?? []), x]); K.turnover(); };

  class Bone extends Point {
    constructor(piece, bone, p) {
      super(p);
      Object.assign(this, { piece, bone });
    }
    slide(o) {
      return new Bone(this.piece, this.bone, V.add(this.p, K.offset(o, () => 0, this.bone, this.n)));
    }
  }
  K.Bone = Bone;
  const refAt = (x, t) => { const seat = K.seatOf(x); return seat ? K.seatAt(seat, t) : stiffAt(x, t); };
  const stiffAt = (x, t) => (x instanceof Bone ? then(K.delta(x.piece, t), K.boneAt(x.piece, x.bone, t)) : x instanceof Piece ? K.delta(x, t) : x?.piece instanceof Piece ? K.delta(x.piece, t) : ONE);
  const home = (x) => (x instanceof Point ? x.find(null).p : x instanceof Piece ? K.restOf(x).center : K.spot(x, "mid0").find(null).p);
  K.nowAt = (x, t) => point(refAt(x, t), home(x));

  const flag = (v) => (v === true ? 1 : v === false ? 0 : v);
  const reader = {
    to: (p, v) => (K.isPlain(v) ? K.offset(v, () => 0, K.say(p) + " keys to") : V.sub(K.spot(v, "above").find(null).p, K.restOf(p).foot)),
    spin: (p, v) => Number(v),
    lean: (p, v) => K.wordsOf(v, K.say(p) + " keys lean").reduce((s, [, d, x]) => V.add(s, V.mul(d, Number(x))), [0, 0, 0]),
    grow: (p, v) => K.sized(v, K.say(p) + " keys"),
    stretch: (p, v) => { if (!(v > 0)) throw new Error(K.say(p) + " stretch expects a factor: 1.2 is taller and thinner, 0.8 flatter and wider, got " + JSON.stringify(v)); return Number(v); },
    hide: (p, v) => Number(flag(v)),
  };
  const tint = (c, who) => K.linear(c, who);
  const skins = {
    color: (p, v) => tint(v, K.say(p) + " keys"),
    rough: (p, v) => Number(v),
    metal: (p, v) => Number(v),
    glow: (p, v) => (v === 0 || v === false ? [0, 0, 0] : V.mul(tint(v.color ?? (v.temperature ? K.kelvin(v.temperature) : v), K.say(p) + " keys glow"), v.power ?? 3)),
  };
  K.shapedBy = (p, r, now) => {
    if (r.stretch !== undefined) { const w = 1 / Math.sqrt(r.stretch), g = r.grow ?? [1, 1, 1]; r = { ...r, grow: [g[0] * w, g[1] * r.stretch, g[2] * w] }; }
    const size = r.hide ? (r.grow ?? [1, 1, 1]).map((g) => g * Math.max(0.0005, 1 - r.hide)) : r.grow, tip = r.lean && V.len(r.lean);
    return K.shaped(now, r.pivot, { off: r.to, spin: r.spin, turns: tip ? [[V.norm(V.cross(Y, V.norm(r.lean)), X), tip]] : [], size });
  };
  const pivot = (p, about) => (about === undefined ? (p.hung ? K.restOf(p).top : K.restOf(p).foot) : typeof about === "string" && K.restOf(p)[about] ? K.restOf(p)[about] : home(about));

  API.keys = (who, o, { ease, about } = {}) => {
    if (typeof who === "string" && K.lampNamed(who, o)) {
      K.lampKeys(who, o, ease);
      return who;
    }
    const list = K.cast(who, "keys expects a part, parts, an object name or a light first: keys(ball, { to: [[0, { up: 0 }], [1, { up: 0.5 }]] })");
    if (!o || !K.isPlain(o)) throw new Error("keys expects properties with moments: keys(ball, { grow: [[0, 1], [0.2, [1.2, 0.8, 1.2]]] })");
    K.known(o, [...Object.keys(reader), ...SKIN, "joint", "face"], "keys");
    const { joint, face, ...rest } = o;
    for (const p of list) {
      K.touch(p.parent);
      const made = Object.fromEntries(Object.entries(rest).map(([k, v]) => [k, K.ramp(v, K.say(p) + " keys " + k, ease, (x) => (reader[k] ?? skins[k])(p, x))]));
      const many = Object.values(made), moves = Object.keys(made).some((k) => MOVE.includes(k));
      if (moves) p.afloat = true;
      if (many.length) push(keyed, p, { made, moves, about, to: Math.max(...many.map((f) => f.to)) });
      if (face) K.faceKeys(p, face, ease);
      if (joint) K.jointKeys(p, joint, ease);
    }
    return who;
  };
  API.animate = (who, fn) => {
    if (typeof fn !== "function") throw new Error("animate expects a part and a function of time: animate(boat, (t) => ({ to: { up: 0.02 * Math.sin(t * 2) } }))");
    const list = K.cast(who, "animate expects a part, parts or object name first: animate(boat, (t) => ({ spin: t * 30 }))");
    list.forEach((p, i) => {
      const say = K.say(p) + " animate", call = (t) => {
        const r = fn(t, i);
        if (!r || !K.isPlain(r)) throw new Error(say + " must return properties such as { spin: 30 }, got " + JSON.stringify(r) + " at " + t.toFixed(3) + " s");
        K.known(r, [...MOVE, ...SKIN], say);
        return r;
      };
      const [a, , b] = [call(0.5), call(0), call(0.5)].map((x) => JSON.stringify(x));
      if (a !== b) throw new Error(say + " gave two different answers for 0.5 s. Frames are computed in any order, so use only the time passed in, not counters or earlier frames");
      K.touch(p.parent);
      p.afloat = true;
      push(lives, p, { at: K.since, moves: MOVE.some((k) => call(0.5)[k] !== undefined), skin: SKIN.filter((k) => call(0.5)[k] !== undefined), call });
    });
    return who;
  };
  const live = (p, a, t, now) => {
    const r = a.call(t - a.at), at = pivot(p, r.about);
    return K.shapedBy(p, { pivot: at, ...Object.fromEntries(Object.entries(r).filter(([k]) => reader[k]).map(([k, v]) => [k, reader[k](p, v)])) }, now);
  };
  const own = (p, t) => {
    let now = K.jointAt(p, t);
    for (const k of keyed.get(p) ?? []) if (k.moves) now = K.shapedBy(p, { pivot: k.pivot ??= pivot(p, k.about), ...Object.fromEntries(Object.entries(k.made).filter(([n]) => reader[n]).map(([n, f]) => [n, f(t)])) }, now);
    now = K.acted(p, t, now);
    for (const a of lives.get(p) ?? []) if (a.moves && t >= a.at) now = live(p, a, t, now);
    return now;
  };

  const ride = (p, r) => {
    K.touch(p.parent);
    p.afloat = true;
    const l = rides.get(p) ?? [], same = l.find((x) => x.at === r.at);
    if (same) throw new Error(K.say(p) + " is given two carriers at " + (r.at - K.since) + " s. Keep one of attach, follow or release");
    rides.set(p, [...l, r].sort((a, b) => a.at - b.at));
    K.turnover();
  };
  const when = (o, who) => {
    const at = (o.at ?? 0) + K.since;
    if (!Number.isFinite(at)) throw new Error(who + " at must be seconds");
    return at;
  };
  const target = (x, who) => {
    if (x instanceof Piece || x instanceof Bone || x instanceof Spot || x?.piece instanceof Piece) return x;
    throw new Error(who + " expects a part, a location on it (hand.front) or a bone (hero.bone(\"handR\")), got " + (Array.isArray(x) ? JSON.stringify(x) : String(x)));
  };
  const among = (p, x) => { for (let q = x.piece ?? x; q; q = q.parent) if (q === p) throw new Error(K.say(p) + " cannot be attached to itself or to a part inside it"); };
  API.attach = (who, to, o = {}) => {
    K.known(o, ["at", "since", "until", "snap", "ease"], "attach");
    if (K.isPlain(o.since)) return API.event(o.since, () => API.attach(who, to, { ...o, since: 0 })), who;
    const grip = who instanceof Spot || who?.piece instanceof Piece ? who : null, list = K.cast(grip ? grip.piece : who, "attach expects a part, then what carries it: attach(cup, hero.bone(\"handR\"), { at: 1 })"), ref = target(to, "attach");
    const since = when({ at: o.since ?? o.at }, "attach"), tie = grip && K.fasten(grip, ref, since);
    if (tie) return K.onset(o.until, (t) => { tie.until = t; }, grip.piece), who;
    for (const p of list) {
      among(p, ref);
      if (K.stirsWith(ref, p)) throw new Error("attach would make " + K.say(p) + " carry itself: what it is attached to already rides on it");
      ride(p, { kind: "attach", at: since, ref, grip, snap: o.snap === true ? 0.2 : o.snap ?? 0, ease: K.ease(o.ease, "attach") });
    }
    if (o.until !== undefined) API.release(list, { at: o.until });
    return who;
  };
  API.release = (who, o = {}) => {
    o = Object.fromEntries(Object.entries(o).filter(([, v]) => v !== undefined));
    K.known(o, ["at", "fall", "coast", "push", "turn", "bounce", "grip", "heavy"], "release");
    if (K.isPlain(o.at)) {
      K.cast(who, "release expects a part: release(cup, { at: 3 })").forEach((p) => { p.afloat = true; K.letGo(p, { at: 1e9 }); });
      return K.freeing(o.at, () => API.release(who, { ...o, at: 0 }), K.cast(who)), who;
    }
    const at = when(o, "release"), { fall = true, coast = 0.3, ...more } = o;
    for (const p of K.cast(who, "release expects a part: release(cup, { at: 3 })")) {
      if (K.letGo(p, { ...more, at })) continue;
      ride(p, { kind: "release", at, coast: fall ? 0 : coast });
      if (fall) K.drop([p], { ...more, fall: true, at });
    }
    return who;
  };
  API.follow = (who, to, o = {}) => {
    if (Array.isArray(to) && !(to[0] instanceof Piece) || to instanceof Piece && ["limb", "tube"].includes(K.core(to).kind) && !K.moves(to)) return API.go(who, { path: to, ...o });
    K.known(o, ["at", "lag", "face"], "follow");
    const ref = target(to, "follow"), lag = o.lag ?? 0.15;
    if (!(lag >= 0)) throw new Error("follow lag is how many seconds it trails behind, got " + JSON.stringify(o.lag));
    for (const p of K.cast(who, "follow expects a part, then what to follow: follow(bee, flower, { lag: 0.3 })")) {
      among(p, ref);
      ride(p, { kind: "follow", at: when(o, "follow"), ref, lag, face: o.face });
    }
    return who;
  };

  const late = (f, t, from, lag) => {
    if (!(lag > 1e-4)) return f(t);
    const n = 24, w = Array.from({ length: n }, (_, i) => { const u = (i + 0.5) / n * 6; return [u * lag / 2, u * Math.exp(-u)]; }), sum = w.reduce((s, x) => s + x[1], 0);
    return w.reduce((s, [d, k]) => V.add(s, V.mul(f(Math.max(from, t - d)), k / sum)), [0, 0, 0]);
  };
  K.late = late;
  const carried = (p, t) => {
    const bone = K.heldBy(p);
    if (bone) return refAt(bone, t);
    const up = carrier(p);
    return up && K.moves(up) ? K.delta(up, t) : ONE;
  };
  const hold = (p, x) => {
    if (x instanceof Bone) return K.restOf(p).center;
    if (x instanceof Piece) return K.restOf(p).foot;
    const { lo, hi } = K.box(p), n = V.norm(x.find(null).n), c = K.restOf(p).center;
    return V.sub(c, V.mul(n, [0, 1, 2].reduce((s, k) => s + Math.abs(n[k]) * (hi[k] - lo[k]) / 2, 0)));
  };
  const leg = (p, l, i, t) => {
    if (i < 0) return carried(p, t);
    const r = l[i];
    if (r.turn !== turn && r.ref instanceof Piece) r.on = K.onSkin(r.ref, K.restOf(p).center);
    const ref = r.on ?? r.ref;
    if (r.turn !== turn) Object.assign(r, { turn, was: leg(p, l, i - 1, r.at), mine: null });
    if (r.kind === "attach") {
      const back = r.back = r.mine ? r.back : undo(refAt(ref, r.at));
      r.mine ??= { d: r.snap > 0 || r.grip ? V.sub(home(r.ref), point(back, point(then(r.was, own(p, r.at)), r.grip ? home(r.grip) : hold(p, r.ref)))) : null };
      const held = then(back, r.was), d = (r.snap > 0 || r.grip) && r.mine.d;
      return then(refAt(ref, t), d ? then({ m: [X, Y, Z], t: V.mul(d, r.snap > 0 ? r.ease(Math.min(1, (t - r.at) / r.snap)) : 1) }, held) : held);
    }
    const c = K.restOf(p).center, spot = (q, j) => point(then(leg(p, l, j, q), own(p, q)), c);
    if (r.kind === "release") {
      if (!r.coast) return r.was;
      r.mine ??= V.mul(V.sub(spot(r.at, i - 1), spot(Math.max(0, r.at - 1 / 60), i - 1)), 60);
      return then({ m: [X, Y, Z], t: V.mul(r.mine, r.coast * (1 - Math.exp(-(t - r.at) / r.coast))) }, r.was);
    }
    const f = (q) => K.nowAt(ref, q), d = V.sub(late(f, t, r.at, r.lag), f(r.at));
    let out = then({ m: [X, Y, Z], t: d }, r.was);
    if (r.face) {
      const here = point(then(out, own(p, t)), c), look = V.sub(f(t), here), front = Fr.app(then(r.was, own(p, t)).m, K.restOf(p).front), part = Math.min(1, (t - r.at) / 0.4);
      if (Math.hypot(look[0], look[2]) > 1e-3) {
        const deg = ((API.atan2d(look[0], look[2]) - API.atan2d(front[0], front[2]) + 540) % 360 - 180) * part, m = [X, Y, Z].map((v) => V.turn(v, Y, deg));
        out = then({ m, t: V.sub(here, Fr.app(m, here)) }, out);
      }
    }
    return out;
  };
  K.rideOf = (p) => rides.has(p);
  K.heldUntil = (p) => {
    let end = 0;
    for (let q = p; q; q = q.parent) {
      const last = rides.get(q)?.at(-1);
      end = Math.max(end, ...(acts.get(q) ?? []).map((a) => a.at + a.len), ...(keyed.get(q) ?? []).filter((k) => k.moves).map((k) => k.to), lives.has(q) || last && last.kind !== "release" ? Infinity : last?.at ?? 0);
    }
    return end;
  };
  const based = (p, t) => {
    const l = rides.get(p);
    if (!l) return carried(p, t);
    let i = l.length - 1;
    while (i >= 0 && l[i].at > t) i--;
    return leg(p, l, i, t);
  };

  const carrier = K.carrier = (p) => (p.base && p.base.parent === p.parent ? p.base : p.parent ?? p.base);
  const busy = K.busy = (q) => acts.has(q) || q.sim || rides.has(q) || K.swimming(q) || lives.has(q) || keyed.has(q) || K.swings(q) || K.drawn(q) || K.melts(q);
  const walks = K.walks = (q) => busy(q) || K.rigged(q);
  const alone = (q) => q.freed || walks(q);
  const up = function* (p, top) { for (let q = p, i = 0; q && q !== top && i < 64; q = carrier(q), i++) yield q; };
  K.moves = (p) => { for (const q of up(p)) if (alone(q)) return true; return false; };
  K.stirs = (p, top) => { for (const q of up(p, top)) if (alone(q)) return true; return false; };
  K.stirsWith = (x, p) => {
    const seen = new Set(), go = (q) => { for (; q && !seen.has(q); q = carrier(q)) { if (q === p) return true; seen.add(q); for (const r of rides.get(q) ?? []) if (r.ref && go(r.ref.piece ?? r.ref)) return true; } return false; };
    return go(x.piece ?? x);
  };
  K.painted = (p) => keyed.get(p)?.some((k) => SKIN.some((s) => k.made[s])) || lives.get(p)?.some((a) => a.skin.length) || false;
  K.delta = (p, t) => {
    const had = !K.baking && memo.get(p);
    if (had && had.t === t) return had.d;
    const sim = p.sim && K.simmed?.has(p) && t >= K.simStart.get(p) && K.simAt(p, t), d = sim || then(based(p, t), K.swimming(p) ? K.swimAt(p, t) : own(p, t));
    if (!K.baking) memo.set(p, { t, d });
    return d;
  };
  K.moved = (p, t, q) => point(K.delta(p, t), q);
  K.skinned = (p, t) => {
    const out = {};
    for (const q of [...up(p)].reverse()) {
      for (const k of keyed.get(q) ?? []) for (const s of SKIN) if (k.made[s]) out[s] = k.made[s](t);
      for (const a of lives.get(q) ?? []) if (a.skin.length && t >= a.at) { const r = a.call(t - a.at); for (const s of a.skin) if (r[s] !== undefined) out[s] = skins[s](q, r[s]); }
    }
    return out;
  };
  K.acting = () => acts.size > 0 || keyed.size > 0 || lives.size > 0 || rides.size > 0 || K.jointEnd() > 0 || K.drawEnd() > 0 || K.meltEnd() > 0 || K.playing();
  K.lasts = () => Math.max(K.actEnd(), K.playEnd(), K.jointEnd(), K.lampEnd(), K.drawEnd(), K.meltEnd(), ...[...keyed.values()].flat().map((k) => k.to), ...[...rides.values()].flat().map((r) => r.at), lives.size ? 4 : 0);

  const told = (o, skip = ["at", "for", "len", "ease", "off", "way", "hub", "goal", "pivot", "turn"]) => JSON.parse(JSON.stringify(Object.fromEntries(Object.entries(o).filter(([k, v]) => v !== undefined && !skip.includes(k))), (k, v) => (v instanceof Piece ? v.name : v instanceof Spot ? K.labelOf(v) : typeof v === "function" ? undefined : v)));
  K.diary = () => [
    ...[...acts].flatMap(([who, l]) => l.map((a) => ({ who, what: "go", at: a.at, ...(Number.isFinite(a.len) && { to: a.at + a.len }), ...told(a) }))),
    ...[...keyed].flatMap(([who, l]) => l.map((k) => ({ who, what: "keys", at: Math.min(...Object.values(k.made).map((f) => f.from)), to: k.to, keys: Object.keys(k.made) }))),
    ...[...lives].flatMap(([who, l]) => l.map((a) => ({ who, what: "animate", at: a.at }))),
    ...[...rides].flatMap(([who, l]) => l.map((r, i) => ({ who, what: r.kind, at: r.at, ...(l[i + 1] && { to: l[i + 1].at }), ...(r.ref && { on: r.ref.bone ?? (r.ref.piece ?? r.ref).name }) }))),
    ...K.playList(), ...K.drawList(), ...K.meltList(),
  ];
  const swum = (p) => {
    for (let q = p; q; q = q.parent) if (K.swimming(q)) return true;
    return false;
  };
  const leaves = (p) => (K.leaf(p) ? [p] : p.kids.flatMap(leaves));
  const six = (x) => Math.round(x * 1e6) / 1e6, REST = [1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0];
  const movers = () => K.all.filter((p) => K.leaf(p) && p.ids && K.moves(p));
  const grid = (from, to, fps) => Array.from({ length: Math.max(1, Math.round((to - from) * fps)) + 1 }, (_, i) => from + i / fps);
  const single = (p) => { if (p.shared) throw new Error(K.say(p) + " has been batched with identical parts and cannot move separately. Use go before rendering"); };
  K.tracks = (from, to, fps) => {
    const times = grid(from, to, fps), l = movers().filter((p) => !swum(p)), rows = l.map(() => []);
    K.warm(times);
    times.forEach((t, k) => { l.forEach((p, i) => { const d = K.delta(p, t); rows[i].push([...d.m[0], ...d.m[1], ...d.m[2], ...d.t].map(six)); }); if (!k) K.warm(times); });
    return l.flatMap((p, i) => {
      const keys = rows[i], same = keys.every((k) => k.every((x, j) => x === keys[0][j]));
      if (same && keys[0].every((x, j) => x === REST[j])) return [];
      single(p);
      return [{ ids: p.ids, from, fps, m: same ? [keys[0]] : keys }];
    });
  };
  K.paints = (from, to, fps) => movers().filter((p) => [...up(p)].some(K.painted)).map((p) => {
    single(p);
    const rows = grid(from, to, fps).map((t) => K.skinned(p, t)), set = Object.fromEntries(SKIN.filter((s) => rows.some((r) => r[s] !== undefined)).map((s) => { const first = rows.find((r) => r[s] !== undefined)[s]; return [s, rows.map((r) => [r[s] ?? first].flat().map(six))]; }));
    return { ids: p.ids, from, fps, set };
  });
  K.leavesOf = leaves;
})();
