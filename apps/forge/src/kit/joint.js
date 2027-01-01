"use strict";
(() => {
  const { ONE } = K, { then } = K.affine;
  const moves = new Map(), solved = new Map(), STEP = 1 / 30;
  const named = (p, want) => {
    const l = K.jointsIn(p), names = l.map((j) => j.name).join(", ");
    if (!l.length) throw new Error(K.say(p) + " has no joints. Add .hinge(\"left\", [0, 100]) or .rail(\"front\", [0, 0.3]), or build it with assemble");
    if (K.isPlain(want)) return Object.entries(want).flatMap(([n, v]) => K.pickJoints(p, l, n).map((j) => [j, v]));
    const mine = l.filter((j) => j.piece === p && j.joint === undefined), only = mine.length === 1 ? mine : l.filter((j) => !j.driven);
    if (only.length !== 1) throw new Error(K.say(p) + " has " + l.length + " joints. Say which one: joint: { " + l[0].name + ": " + JSON.stringify(want) + " }. Available: " + names);
    return [[only[0], want]];
  };
  const fits = (j, v, at) => {
    if (!Number.isFinite(v) || v < j.range[0] - 1e-6 || v > j.range[1] + 1e-6) throw new Error("Joint " + j.name + " goes from " + j.range.join(" to ") + " " + j.unit + ", got " + v + (at === undefined ? "" : " at " + +at.toFixed(3) + " s"));
    return v;
  };
  const put = (j, x) => {
    const p = j.piece, key = j.joint ?? "." + j.kind;
    K.touch(p);
    const at = moves.get(p) ?? new Map();
    at.set(key, { j, l: [...(at.get(key)?.l ?? []), x].sort((a, b) => a.at - b.at) });
    moves.set(p, at);
    solved.delete(p);
    K.turnover();
    for (const [q, ratio] of j.joint === undefined ? K.followers(p) : []) {
      const { keys } = x;
      put({ piece: q, name: q.name, kind: "hinge", value: q.game.hinge.value ?? 0, range: [-Infinity, Infinity] }, { ...x, ...(x.to !== undefined && { to: x.to * ratio }), ...(keys && { keys: (t) => keys(t) * ratio }) });
    }
  };
  K.jointGo = (p, want, a) => named(p, want).forEach(([j, v]) => put(j, { at: a.at, len: a.len, every: a.every, ease: a.ease, to: fits(j, v) }));
  K.jointOpen = (p, want, a) => {
    const list = K.isPlain(want) ? named(p, want) : K.jointsIn(p).filter((j) => !j.driven && !j.press).map((j) => [j, want]);
    if (!list.length) named(p, want);
    for (const [j, share] of list) {
      if (!Number.isFinite(share) || share < -1 || share > 1) throw new Error(K.say(p) + " open expects a share from 0 (closed) to 1 (fully open), got " + share + ". For " + j.unit + " use joint: { " + JSON.stringify(j.name) + ": " + share + " }");
      put(j, { at: a.at, len: a.len, every: a.every, ease: a.ease, to: K.openValue(j, share) });
    }
  };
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
  }, j.value);
  const clamp = (m, t) => API.clamp(value(m, t), ...m.j.range);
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
  K.swings = (q) => moves.has(q) && !K.hinged(q) || !!q.parent && moves.has(q.parent) && K.hinged(q.parent);
  K.jointAt = (p, t) => {
    let out = ONE;
    const asm = p.parent;
    if (asm && moves.has(asm) && K.hinged(asm)) { const f = asmAt(asm, t)[asm.kids.indexOf(p)]; out = { m: f.m, t: f.t }; }
    for (const [key, m] of moves.get(p) ?? []) {
      if (key !== m.j.joint) for (const [, d] of K.jointMoves(m.j, clamp(m, t))) out = then(out, d);
    }
    return out;
  };
  K.jointNow = (p, t) => Object.fromEntries(K.jointsIn(p).map((j) => { const m = moves.get(j.piece)?.get(j.joint ?? "." + j.kind); return [j.name, m ? clamp(m, t) : j.value]; }));
  K.jointEnd = () => [...moves.values()].flatMap((m) => [...m.values()]).flatMap((m) => m.l).reduce((m, x) => Math.max(m, Number.isFinite(x.len) ? x.at + x.len : x.at + x.every), 0);
})();
