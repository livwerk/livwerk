"use strict";
(() => {
  const { V, Fr, ONE } = K, { point, then } = K.affine;
  const moves = new Map(), solved = new Map(), STEP = 1 / 30;
  const own = (p) => p.game?.hinge ?? p.game?.rail;
  const slides = (p) => !p.game?.hinge;
  const inside = function* (p, head = "") {
    if (p.kind !== "group") return;
    for (const [q, n] of K.named(p.kids)) yield* found(q, head + n);
  };
  const found = function* (q, path) {
    if (own(q)) yield { who: q, name: path, range: own(q).range, slide: slides(q), start: own(q).value ?? 0 };
    if (K.hinged(q)) yield* mated(q, path);
    yield* inside(q, path + ".");
  };
  const mated = function* (asm, path) {
    const now = K.glance(() => asm.joints());
    for (const r of asm.mated.rules) if (r.joint) yield { who: asm, key: r.name, name: [path, r.name].filter(Boolean).join("."), range: r.range, slide: r.kind === "rail" || r.kind === "fit", start: now[r.name] };
  };
  const list = (p) => [...(own(p) ? [{ who: p, name: p.name, range: own(p).range, slide: slides(p), start: own(p).value ?? 0, self: true }] : []), ...(K.hinged(p) ? mated(p, "") : []), ...inside(p)];
  const unit = (j) => (j.slide ? " m" : " degrees");
  const named = (p, want) => {
    const l = list(p), have = l.map((j) => j.name).join(", ");
    if (!l.length) throw new Error(K.say(p) + " has no joints. Add .hinge(\"left\", [0, 100]) or .rail(\"front\", [0, 0.3]), or build it with assemble");
    if (typeof want === "number") {
      const mine = l.filter((j) => j.self), only = mine.length === 1 ? mine : l;
      if (only.length !== 1) throw new Error(K.say(p) + " has " + l.length + " joints; say which one: joint: { " + l[0].name + ": " + want + " }. Available: " + have);
      return [[only[0], want]];
    }
    if (!K.isPlain(want)) throw new Error(K.say(p) + " joint expects a value, or values by joint name: joint: { elbow: 80 }. Available: " + have);
    return Object.entries(want).map(([n, v]) => {
      const hit = l.filter((j) => j.name === n), near = hit.length ? hit : l.filter((j) => j.name.endsWith("." + n) || j.name.replace(/#\d+$/, "") === n);
      if (near.length !== 1) throw new Error(K.say(p) + (near.length ? " has several joints called " + n + ": " + near.map((j) => j.name).join(", ") : " has no joint named " + n + ". Available: " + have));
      return [near[0], v];
    });
  };
  const fits = (j, v, at) => {
    if (!Number.isFinite(v) || j.range && (v < j.range[0] - 1e-6 || v > j.range[1] + 1e-6)) throw new Error("Joint " + j.name + " goes from " + (j.range ?? ["any"]).join(" to ") + unit(j) + ", got " + v + (at === undefined ? "" : " at " + +at.toFixed(3) + " s"));
    return v;
  };
  const put = (j, x) => {
    const p = j.who;
    if (p.flip || p.held && !j.key || p.guest) throw new Error(K.say(p) + " is mirrored, assembled or borrowed, so its hinge cannot be animated here. Animate the assembly instead: go(lamp, { joint: { " + j.name + ": 30 } })");
    K.touch(p);
    const at = moves.get(p) ?? new Map();
    at.set(j.key ?? "", { j, l: [...(at.get(j.key ?? "")?.l ?? []), x].sort((a, b) => a.at - b.at) });
    moves.set(p, at);
    solved.delete(p);
    K.turnover();
  };
  K.jointGo = (p, want, a) => named(p, want).forEach(([j, v]) => put(j, { at: a.at, len: a.len, every: a.every, ease: a.ease, to: fits(j, v) }));
  K.jointKeys = (p, want, ease) => {
    for (const [j, l] of Array.isArray(want) ? named(p, 0).map(([j]) => [j, want]) : named(p, want)) {
      const f = K.ramp(l, "Joint " + j.name, ease, Number);
      l.forEach(([t, v]) => fits(j, v, t));
      put(j, { at: f.from, len: f.to - f.from, keys: f });
    }
  };
  const value = ({ j, l }, t) => l.reduce((v, x) => {
    if (x.keys) return t < x.at ? v : x.keys(t);
    if (t < x.at) return v;
    if (x.every) return v + (x.to - v) * (0.5 - 0.5 * API.cosd(360 * Math.min(t - x.at, x.len) / x.every));
    return v + (x.to - v) * x.ease(Math.min(1, (t - x.at) / x.len));
  }, j.start);
  const clamp = (m, t) => { const v = value(m, t), r = m.j.range; return r ? API.clamp(v, r[0], r[1]) : v; };
  const same = (a, b) => Object.keys(a).every((k) => Math.abs(a[k] - b[k]) < 1e-7);
  const frames = (asm, t) => {
    if (!solved.has(asm)) { const poser = K.glance(() => K.poser(asm)); solved.set(asm, { poser, steps: [{ values: null, frames: poser.frames }] }); }
    const s = solved.get(asm), now = (q) => Object.fromEntries([...moves.get(asm)].map(([k, m]) => [k, clamp(m, q)]));
    const solve = (values, from, q) => {
      if (from.values && same(values, from.values)) return from;
      const got = K.glance(() => s.poser.at(values, from.frames));
      if (!got) throw new Error(K.say(asm) + " cannot take these joint values together at " + q.toFixed(3) + " s: " + Object.entries(values).map(([k, v]) => k + " " + +v.toFixed(3)).join(", ") + ". Change one of them or move the joints one after another");
      return { values, frames: got };
    };
    const n = Math.max(0, Math.floor(t / STEP + 1e-6));
    while (s.steps.length <= n + 1) s.steps.push(solve(now((s.steps.length - 1) * STEP), s.steps.at(-1), (s.steps.length - 1) * STEP));
    return solve(now(t), s.steps[n + 1], t);
  };
  const shift = new WeakMap();
  const asmAt = (asm, t) => {
    const f = frames(asm, t);
    if (!shift.has(f)) shift.set(f, solved.get(asm).poser.move(f.frames));
    return shift.get(f);
  };
  K.jointMoves = (q) => moves.has(q) && !!own(q) || !!q.parent && moves.has(q.parent) && K.hinged(q.parent);
  K.jointAt = (p, t) => {
    let out = ONE;
    const asm = p.parent;
    if (asm && moves.has(asm) && K.hinged(asm)) { const f = asmAt(asm, t)[asm.kids.indexOf(p)]; out = { m: f.m, t: f.t }; }
    const m = own(p) && moves.get(p)?.get("");
    if (!m) return out;
    const f = p.world(), { at, axis, slide } = K.localJoint(p, slides(p) ? "rail" : "hinge"), v = clamp(m, t) - m.j.start, d = V.norm(Fr.dir(f, axis)), c = Fr.point(f, at);
    if (slide) return then(out, { m: ONE.m, t: V.mul(d, v * f.s) });
    const turn = ONE.m.map((x) => V.turn(x, d, v));
    return then(out, { m: turn, t: V.sub(c, Fr.app(turn, c)) });
  };
  K.jointNow = (p, t) => Object.fromEntries(list(p).map((j) => { const m = moves.get(j.who)?.get(j.key ?? ""); return [j.name, m ? clamp(m, t) : j.start]; }));
  K.jointEnd = () => [...moves.values()].flatMap((m) => [...m.values()]).flatMap((m) => m.l).reduce((m, x) => Math.max(m, Number.isFinite(x.len) ? x.at + x.len : x.at + x.every), 0);
})();
