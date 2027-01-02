"use strict";
(() => {
  const { V, Fr, X, Y, Z, Piece } = K, { point, undo } = K.affine;
  const TORSO = ["hips", "spine", "chest", "upperchest", "neck", "head", "shoulder", "root"], FPS = 60;
  const goals = [], looks = [], springs = [];
  const say = (p, what) => K.say(p) + " " + what;
  const plain = (r) => r.replace(/\.[lr]$/, "");
  const bones = (p, who) => { const l = K.bonesOf(p, who); return { l, by: new Map(l.map((b) => [b.name, b])), kids: (n) => l.filter((b) => b.in === n), role: (r) => l.find((b) => b.role === r) }; };
  const BEAK = /^(beak|bill|mouth|snout|muzzle|jaw)/i;
  const limb = (b, end) => {
    if (BEAK.test(end)) {
      const head = b.role("head")?.name ?? b.by.get(end).in, low = b.role("hips")?.name ?? b.l.find((q) => !q.in).name;
      return { bone: end, chain: low === head ? [head] : [low, head], tip: true, root: low, bow: true };
    }
    const up = [];
    for (let q = b.by.get(b.by.get(end).in); q && up.length < 2; q = b.by.get(q.in)) {
      if (TORSO.includes(plain(q.role)) || b.kids(q.name).length > 2) break;
      if (!/twist|roll/i.test(q.name)) up.push(q.name);
    }
    return { bone: end, bones: up.length, tip: up.length < 2, root: up.at(-1) ?? end };
  };
  const handOf = (p, side, who) => {
    const b = bones(p, who), want = side ?? "R";
    if (b.by.has(want)) return want;
    if (want === "mouth") {
      const jaw = b.l.find((q) => BEAK.test(q.name));
      if (jaw) return jaw.name;
      throw new Error(say(p, who) + " with the mouth needs a bone for it, from the head to the tip: beak: { on: \"head\", at: [0, 0.16, 0.05], to: [0, 0.155, 0.08], hold: beak }. Bones: " + b.l.map((x) => x.name).join(", "));
    }
    const s = { R: ".r", L: ".l", right: ".r", left: ".l" }[want];
    if (!s) throw new Error(say(p, who) + " hand expects \"R\", \"L\", \"mouth\" or a bone name, got " + JSON.stringify(side) + ". Bones: " + b.l.map((x) => x.name).join(", "));
    const hit = ["hand", "lowerarm", "upperarm", "wing"].map((r) => b.role(r + s)).find(Boolean);
    if (!hit) throw new Error(say(p, who) + " finds no " + (s === ".r" ? "right" : "left") + " hand. Name the bone: hand: \"" + b.l.at(-1).name + "\". Bones: " + b.l.map((x) => x.name).join(", "));
    return hit.name;
  };
  const time = (o, who, secs) => {
    const at = (o.at ?? 0) + K.since, len = o.for ?? secs;
    if (!Number.isFinite(at) || !(len > 0)) throw new Error(who + " at and for must be seconds (for must be positive)");
    return { at, len };
  };
  const held = (o, d) => (o.hold === undefined ? d : o.hold === false ? 0 : o.hold);
  const aim = (x, who) => {
    if (typeof x === "string") x = API.scene.get(x);
    if (Array.isArray(x) ? x.length === 3 && x.every(Number.isFinite) : x instanceof Piece || x instanceof K.Spot || x instanceof K.Point) return x;
    throw new Error(who + " expects a part, a location or a point [x, y, z], got " + JSON.stringify(x));
  };
  const track = (p, x, from, to, freeze = to, lift = [0, 0, 0]) => {
    const n = Math.max(1, Math.ceil((to - from) * FPS)), rows = [];
    for (let i = 0; i <= n; i++) {
      const t = from + i / FPS, q = Math.min(t, freeze), world = V.add(Array.isArray(x) ? x : K.nowAt(x, q), lift);
      rows.push(point(undo(K.delta(p, t)), world).map((v) => +v.toFixed(5)));
      if (!i && !Array.isArray(x)) K.warm(Array.from({ length: n + 1 }, (_, j) => Math.min(from + j / FPS, freeze)));
    }
    return { from, fps: FPS, set: { p: rows } };
  };
  const until = (x) => (x.hold === true ? Math.max(K.span || 0, K.lasts(), x.at + x.len) : x.at + x.len + x.hold + x.back);

  const ready = new Map(), doing = new Set();
  let mark = -1;
  const fresh = () => { if (mark !== K.turnOf()) { mark = K.turnOf(); ready.clear(); } };
  const bake = (p, c) => {
    const base = K.baseRows().filter((r) => r.rig === c.id), stages = [base], put = (more) => { stages.push([...stages.at(-1), ...more]); ready.set(p, { stages, done: false }); };
    ready.set(p, { stages, done: false });
    K.baking = (K.baking ?? 0) + 1;
    try {
      const mine = goals.filter((g) => g.p === p), root = K.bonesOf(p, "reach").find((b) => b.role === "hips") ?? K.bonesOf(p, "reach").find((b) => !b.in);
      const pins = mine.filter((g) => g.x === "here"), reach = mine.filter((g) => g.x !== "here"), skin = (g) => {
        if (!(g.x instanceof Piece)) return [0, 0, 0];
        const { lo, hi } = K.box(g.x), way = V.sub(K.nowAt(p.bone(g.limb.root, 0), g.at), K.nowAt(g.x, g.at));
        return V.mul(V.norm(way), Math.min(...V.sub(hi, lo)) * 0.42);
      }, row = (g, x, freeze) => ({ kind: "goal", rig: c.id, ...g.limb, root: root?.name, pull: g.pull, pole: g.pole, at: g.at, end: g.at + g.len, hold: g.hold, fade: [g.fade ?? g.len, g.back], ease: g.ease, ...track(p, x, g.at, until(g), freeze, Array.isArray(x) ? undefined : skin(g)) });
      const bows = reach.filter((g) => g.limb.bow), hands = reach.filter((g) => !g.limb.bow);
      if (bows.length) put(bows.map((g) => row(g, g.x, g.freeze)));
      if (pins.length) put(pins.map((g) => row(g, K.nowAt(p.bone(g.limb.bone), g.at))));
      if (hands.length) put(hands.map((g) => row(g, g.x, g.freeze)));
      const gaze = looks.filter((g) => g.p === p);
      if (gaze.length) put(gaze.flatMap((g) => g.sets.map((s) => ({ kind: "look", rig: c.id, bones: s.bones, most: s.most, front: g.front, at: g.at, end: g.at + g.len, hold: g.hold, fade: [g.len * s.quick, g.back], ease: g.ease, ...track(p, g.x, g.at, until(g)) }))));
      const loose = springs.filter((g) => g.p === p);
      if (loose.length) {
        const to = Math.max(K.span || 0, K.lasts()), n = Math.ceil(to * FPS), moves = K.moves(p) ? { from: 0, fps: FPS, set: { m: Array.from({ length: n + 1 }, (_, i) => { const d = K.delta(p, i / FPS); return [...d.m.flat(), ...d.t].map((v) => +v.toFixed(5)); }) } } : {};
        put(loose.map((g) => ({ kind: "spring", rig: c.id, ...g.how, ...moves })));
      }
      ready.get(p).done = true;
    } finally {
      K.baking--;
      if (!K.baking) K.settleRides();
    }
  };
  K.rowsFor = (p) => {
    fresh();
    const c = K.crew.get(p);
    if (!ready.has(p)) bake(p, c);
    const { stages } = ready.get(p);
    return { level: "@" + (stages.length - 1), rows: stages.at(-1) };
  };
  K.plays = () => {
    fresh();
    const base = K.baseRows();
    return [...base, ...[...K.crew].filter(([, c]) => c.id).flatMap(([p]) => { const { rows } = K.rowsFor(p); return rows.filter((r) => ["goal", "look", "spring"].includes(r.kind)); })];
  };
  const add = (l, x) => { l.push(x); K.renew(); };
  const one = (q, who) => { const p = K.ownerOf(q); K.bonesOf(p, who); return p; };

  Object.assign(Piece.prototype, {
    reach(to, o = {}) {
      K.known(o, ["at", "for", "hand", "hold", "back", "pull", "pole", "ease"], "reach");
      const p = one(this, "reach"), x = to === "here" ? to : aim(to, say(p, "reach")), { at, len } = time(o, say(p, "reach"), 0.5);
      for (const h of [].concat(o.hand ?? "R")) add(goals, { p, x, limb: limb(bones(p, "reach"), handOf(p, h, "reach")), at, len, fade: x === "here" ? 0 : undefined, hold: held(o, true), back: o.back ?? (x === "here" ? 0.15 : 0.4), pull: o.pull ?? (x === "here" ? 1 : 0), pole: o.pole && V.norm(K.offset(o.pole, () => 0, "reach pole")), ease: o.ease, freeze: o.freeze });
      return this;
    },
    lookAt(to, o = {}) {
      K.known(o, ["at", "for", "hold", "back", "most", "ease"], "lookAt");
      const p = one(this, "lookAt"), b = bones(p, "lookAt"), who = say(p, "lookAt"), head = b.role("head");
      if (!head) throw new Error(who + " needs a bone called head. Bones: " + b.l.map((q) => q.name).join(", "));
      const neck = b.by.get(head.in), most = o.most ?? 70, sets = [{ bones: [...(neck && ["neck", "chest", "upperchest"].includes(plain(neck.role)) ? [[neck.name, plain(neck.role) === "neck" ? 0.35 : 0.15]] : []), [head.name, 1]], most, quick: 1 }], eyes = b.l.filter((q) => /^eye/.test(q.role));
      for (const e of eyes) sets.push({ bones: [[e.name, 1]], most: 28, quick: 0.3 });
      const { at, len } = time(o, who, 0.35);
      add(looks, { p, x: aim(to, who), sets, front: p.world().m[2], at, len, hold: held(o, true), back: o.back ?? 0.35, ease: o.ease });
      return this;
    },
    sway(names, o = {}) {
      K.known(o, ["beat", "damp", "most", "amount"], "sway");
      const p = one(this, "sway"), b = bones(p, "sway");
      for (const n of [].concat(names)) {
        if (!b.by.has(n)) throw new Error(say(p, "sway") + " has no bone " + n + ". Bones: " + b.l.map((q) => q.name).join(", "));
        const chain = [n];
        for (let k = b.kids(n); k.length === 1; k = b.kids(chain.at(-1))) chain.push(k[0].name);
        add(springs, { p, how: { bones: chain, beat: o.beat ?? 2.8, damp: o.damp ?? 0.35, most: o.most ?? 40, weight: o.amount ?? 1 } });
      }
      return this;
    },
  });
  K.lastGoal = () => goals.at(-1);
  K.freezeLast = (t, prey) => { Object.assign(goals.at(-1), { freeze: t, prey }); K.renew(); };
  K.shortfalls = () => goals.filter((g) => g.prey).flatMap((g) => {
    const t = g.freeze, far = V.len(V.sub(K.nowAt(g.p.bone(g.limb.bone), t), K.nowAt(g.x, t))), { lo, hi } = K.box(g.prey), near = Math.min(...V.sub(hi, lo)) * 0.5 + 0.005;
    return far > near ? [t.toFixed(2) + " s: " + g.limb.bone + " of " + g.p.name + " stops " + (far * 100).toFixed(1) + " cm short of " + g.prey.name + ". Bring them closer together, or raise pull toward 1 so the body leans in"] : [];
  });
  Object.assign(K, { bodyBones: bones, handOf, limbOf: limb, whenOf: time });
})();
