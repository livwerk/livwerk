"use strict";
(() => {
  const { V, Fr } = K;
  const six = (v) => +v.toFixed(5);
  const spin = ({ at, axis, slide }, v) => {
    if (slide) return { ...Fr.ID, t: V.mul(axis, v) };
    const m = Fr.ID.m.map((c) => V.turn(c, axis, v));
    return { ...Fr.ID, m, t: V.sub(at, Fr.app(m, at)) };
  };
  const flat = (f) => [...f.m, f.t].flat();

  const rig = (list, { host, named }) => {
    const groups = [], known = new Map(), group = (ids) => { const k = ids.join("|"); if (!known.has(k)) known.set(k, groups.push(ids) - 1); return known.get(k); };
    const asms = new Map(), loose = list.filter((j) => j.asm === undefined).sort((a, b) => b.ids.length - a.ids.length);
    for (const j of list) if (j.asm !== undefined && !asms.has(j.asm)) { const p = K.poser(host(j.asm)); asms.set(j.asm, { ...p, ids: p.pieces.map((k) => named(k)), lines: p.lines.map((l) => ({ ...l, ids: named(l.piece) })) }); }
    const skip = new Set(), gone = (a, b) => V.len(V.sub(a.t, b.t)) > 1e-5 || a.m.some((c, i) => V.len(V.sub(c, b.m[i])) > 1e-5);
    const at = (values, from) => {
      const states = new Map(), move = [], own = new Map();
      for (const [k, p] of asms) {
        const frames = p.at(Object.fromEntries(list.filter((j) => j.asm === k && values.has(j)).map((j) => [j.of, values.get(j)])), from?.get(k) ?? p.frames);
        if (!frames) return null;
        states.set(k, frames);
        for (const l of p.lines) if (l.ends.some((e) => gone(frames[e], p.frames[e]))) l.ids.forEach((n) => skip.add(n));
        p.move(frames).forEach((f, i) => p.ids[i].length && move.push([group(p.ids[i]), flat(f)]));
      }
      for (const j of loose) if (values.has(j)) for (const id of j.ids) own.set(id, Fr.then(own.get(id) ?? Fr.ID, spin(j, values.get(j))));
      for (const [id, f] of own) move.push([group([id]), flat(f)]);
      return { states, move };
    };
    const value = (j) => (j.asm === undefined ? 0 : asms.get(j.asm).value(j.of)), range = (j) => (j.asm === undefined ? j.range : asms.get(j.asm).range(j.of));
    K.clear();
    return { groups, at, value, range, skip, rest: null };
  };

  const chase = (rig, values) => {
    const step = (u, near) => { const s = rig.at(values(u), near?.states); return s && { u, ...s }; };
    const list = [], out = { steps: 0, most: 0, hit: null, end: 1 };
    let last = null, pending = [];
    for (let i = 0; i <= 12; i++) {
      const s = step(i / 12, last);
      if (!s) { Object.assign(out, { end: i / 12, stuck: true }); break; }
      if (last) pending.push([last, s]);
      list.push(last = s);
    }
    let look = [...list];
    for (let round = 0; round < 16 && (pending.length || look.length); round++) {
      const poses = [...new Set([...look, ...pending.flat()])], at = new Map(poses.map((s, i) => [s, i]));
      const got = K.tellOff("__space", { op: "sweep", groups: rig.groups, rest: rig.rest ?? undefined, skip: [...rig.skip], poses: poses.map((s) => s.move), look: look.map((s) => at.get(s)), pairs: pending.map((p) => p.map((s) => at.get(s))) });
      [rig.rest, rig.before] = [got.rest, got.before];
      out.steps += look.length;
      got.met.forEach(({ most, hit }, i) => {
        if (hit && (!out.hit || look[i].u < out.hit.u)) out.hit = { u: look[i].u, ...hit };
        look[i].most = most;
      });
      const wide = pending.filter(([a, b], i) => got.open[i] && a.u < (out.hit?.u ?? Infinity) && b.u - a.u > 1e-5);
      [look, pending] = [[], []];
      for (const [a, b] of wide) {
        const mid = out.steps + look.length < 6000 ? step((a.u + b.u) / 2, a) : (out.rough = true, null);
        if (!mid) continue;
        look.push(mid);
        list.push(mid);
        pending.push([a, mid], [mid, b]);
      }
    }
    if (pending.length) out.rough = true;
    const till = out.hit?.u ?? Infinity;
    out.most = list.reduce((m, s) => (s.u < till && s.most > m ? s.most : m), 0);
    return out;
  };

  const told = ({ hit, most, steps, rough }, rig) => ({ ok: !hit, steps, most: six(most), ...(rough && { rough }), ...(rig.before?.length && { before: rig.before }), ...(rig.skip.size && { unchecked: [...rig.skip] }), ...(hit && { part: hit.part, hits: hit.hits, deep: hit.deep, at: hit.at }) });
  K.sweep = (all, plan, ways) => {
    if (plan === undefined) {
      const led = all.filter((j) => !j.led);
      return (led.length ? led : all).map((j) => {
        const r = rig([j], ways), v0 = r.value(j), [lo, hi] = r.range(j), v = API.clamp(v0, lo, hi), runs = [hi, lo].filter((e) => Math.abs(e - v) > 1e-9).map((e) => ({ e, ...chase(r, (u) => new Map([[j, API.lerp(v, e, u)]])) }));
        const t = (x, u) => API.lerp(v, x.e, u), hit = runs.filter((x) => x.hit).sort((a, b) => Math.abs(t(a, a.hit.u) - v) - Math.abs(t(b, b.hit.u) - v))[0];
        const ends = runs.map((x) => t(x, x.stuck ? x.end : 1)).concat(v);
        return { who: j.who, range: [Math.min(...ends), Math.max(...ends)].map(six), ...told({ hit: hit?.hit, most: Math.max(0, ...runs.map((x) => x.most)), steps: runs.reduce((s, x) => s + x.steps, 0), rough: runs.some((x) => x.rough) }, r), ...(hit && { stops: six(t(hit, hit.hit.u)) }) };
      });
    }
    const names = [...new Set(all.map((j) => j.of))], HOW = "{ hinge: [0, 90], drawer: [0, 0.4, 0.5, 1] }: start and end values, then optional timeline start and end (0 to 1, default: entire timeline)";
    if (!plan || typeof plan !== "object" || Array.isArray(plan) || !Object.keys(plan).length) throw new Error("sweep expects a second argument like " + HOW);
    const moves = Object.entries(plan).map(([n, x]) => {
      const l = all.filter((j) => j.of === n || j.who === n);
      if (l.length !== 1) throw new Error("sweep " + (l.length ? "Multiple joints named " + n + ". Specify the full name: " + l.map((j) => j.who).join(", ") : "No joint named " + n + ". Available: " + names.join(", ")));
      if (!Array.isArray(x) || ![2, 4].includes(x.length) || !x.every(Number.isFinite) || x.length === 4 && !(x[2] >= 0 && x[3] <= 1 && x[2] < x[3])) throw new Error("sweep " + n + " expects " + HOW);
      return { j: l[0], n, from: x[0], to: x[1], a: x[2] ?? 0, b: x[3] ?? 1 };
    });
    const r = rig(moves.map((m) => m.j), ways), at = (m, u) => API.lerp(m.from, m.to, API.clamp((u - m.a) / (m.b - m.a), 0, 1));
    for (const m of moves) {
      const l = r.range(m.j);
      for (const v of [m.from, m.to]) if (l && (v < l[0] - 1e-9 || v > l[1] + 1e-9)) throw new Error("sweep " + m.n + " must be " + l.map(six).join(" … ") + ", got " + v);
    }
    const out = chase(r, (u) => new Map(moves.map((m) => [m.j, at(m, u)]))), stop = out.hit?.u ?? (out.stuck ? out.end : null);
    return { ...told(out, r), ...(stop !== null && { ok: false, stops: six(stop), joints: Object.fromEntries(moves.map((m) => [m.n, six(at(m, stop))])) }), ...(out.stuck && !out.hit && { stuck: "These joint values cannot be satisfied simultaneously" }) };
  };
})();
