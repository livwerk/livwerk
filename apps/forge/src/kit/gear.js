"use strict";
(() => {
  const { V, Fr, X, Y, Z } = K;
  const neg = (v) => V.mul(v, -1);
  const SHAPE = { ball: "sphere", box: "box", cylinder: "cylinder", csg: "mesh" };
  const six = (x) => Math.round(x * 1e5) / 1e5;
  const acts = (q) => q.game && (q.game.hinge || q.game.rail || q.game.collide !== undefined);
  const deep = (p) => (p.kind === "group" ? [p, ...p.kids.flatMap(deep)] : [p]);
  const down = (p) => (p.kids.length && p.kind === "group" ? p.kids.flatMap(down) : [p]);
  const flat = (f) => f.m.every((c) => c.filter((x) => Math.abs(x) > 1e-4).length === 1);

  const collider = (p, root) => {
    const own = p.game?.collide;
    if (own === false) return null;
    const { at, rot } = Fr.placed(p.seen(root)), size = p.extent, mid = Fr.point(p.seen(root), p.mid);
    const shape = typeof own === "string" ? own : SHAPE[p.kind] ?? "hull";
    return { shape, at: (p.mid.some((x) => Math.abs(x) > 1e-9) ? mid : at).map(six), rot: rot.map(six), size: size.map(six) };
  };
  const aimed = (f, { axis, slide }) => V.mul(V.norm(Fr.dir(f, axis)), f.flip && !slide ? -1 : 1).map(six);
  const localJoint = (p, what) => {
    const { side } = p.game[what], slide = what === "rail";
    if (side === "axis") {
      const { p: at, d: axis } = K.axisOf(p);
      return { at, axis, slide };
    }
    const d = K.WORDS[side];
    const at = slide ? p.mid : V.add(V.add(V.flat(V.flat(p.mid, d), Z), V.mul(d, p.sup(d))), V.mul(Z, p.sup(Z)));
    const axis = slide ? d : { left: Y, right: neg(Y), top: neg(X), bottom: X }[side];
    return { at, axis, slide };
  };
  K.jointFrame = (p, f, value, kind) => {
    if (p.held || p.guest || p.mated) throw new Error(K.say(p) + ": initial joint positions cannot be set on assembled or borrowed parts");
    if (!value) return f;
    if (kind ? kind === "rail" : p.game.rail) return Fr.then(f, { ...Fr.ID, t: V.mul(K.WORDS[p.game.rail.side], value) });
    const { at, axis } = localJoint(p, "hinge");
    const m = Fr.ID.m.map((c) => V.turn(c, axis, value));
    return Fr.then(f, { ...Fr.ID, m, t: V.sub(at, Fr.app(m, at)) });
  };
  const turn = (p, root, what) => {
    const joint = p.game[what], f = p.seen(root), { at, axis, slide } = localJoint(p, what);
    const range = joint.endless ? [-180, 180] : joint.value === undefined ? joint.range : joint.range.map((x) => x - joint.value);
    const now = joint.value ?? API.clamp(0, ...joint.range);
    return { of: p.name, now: slide ? six(now * f.s) : now, press: joint.press, endless: joint.endless, at: Fr.point(f, at).map(six), axis: aimed(f, { axis, slide }), range: slide ? range.map((x) => six(x * f.s)) : range, slide: slide || undefined };
  };
  const turns = (l) => l.flatMap((q) => ["hinge", "rail"].filter((w) => q.game?.[w]).map((w) => [q, w]));
  K.describeJoints = (p, pathOf, children) => {
    const joints = [];
    let jointCount = 0, jointsDeferred = false;
    const collect = (q) => {
      if (!q.game) return;
      for (const [, kind] of turns([q])) {
        jointCount++;
        if (joints.length >= 32) continue;
        const { side, range, value } = q.game[kind];
        joints.push({ path: pathOf(q) ?? null, kind, side, range: [range[0], range[1]], ...(value !== undefined && { value }), unit: kind === "rail" ? "m" : "deg", space: "local" });
      }
    };
    for (let q = p; q; q = q.parent) collect(q);
    const pending = [p];
    while (pending.length) {
      const q = pending.pop();
      if (q !== p) collect(q);
      if (q.kind !== "group") continue;
      const kids = children(q);
      if (!kids) jointsDeferred = true;
      else for (let i = kids.length - 1; i >= 0; i--) pending.push(kids[i]);
    }
    return { joints, jointCount, jointsDeferred };
  };
  const mated = (l, root) => l.filter(K.hinged).flatMap((q) => { const f = q.seen(root); return K.jointed(q).map((j) => ({ ...j, now: j.slide ? six(j.now * f.s) : j.now, asm: q, at: Fr.point(f, j.at).map(six), axis: aimed(f, j), range: j.slide ? j.range.map((x) => six(x * f.s)) : j.range.map(six) })); });
  const riding = (p, on) => {
    for (let q = K.carrier(p), i = 0; q && i < 64; q = K.carrier(q), i++) if (q === on) return true;
    return false;
  };
  const has = (p) => !!p.game || (K.sealed(p) ? p.seal.game : K.hinged(p) || p.kind === "group" && p.kids.some(has));
  K.games = has;
  K.gaming = () => K.all.some((p) => p.game || p.unit?.game || (K.sealed(p) ? p.seal.game : K.hinged(p)));

  K.bindNote = (note, unit) => {
    const hash = K.bindingHash(unit);
    if (hash) note.bindingHash = hash;
    else delete note.bindingHash;
  };
  K.noteOf = (p) => {
    const wants = p.unit?.game || p.unit?.error || has(p);
    if (!p.unit && !wants) return null;
    const out = {};
    if (p.unit) Object.assign(out, { part: p.unit.id, params: p.unit.params, hash: K.short(JSON.stringify([p.unit.id, p.unit.src, p.unit.params, p.unit.game])) }, p.unit.game);
    if (wants) {
      const l = deep(p), h = turns(l).map(([q, w]) => ({ ...turn(q, p, w), rides: l.filter((x) => x !== q && riding(x, q)).map((x) => x.name) })).concat(mated(l, p).map(({ name, mine, base, asm, ...j }) => ({ of: name, ...j, rides: mine.map((x) => x.name) })));
      out.colliders = down(p).map((q) => collider(q, p)).filter(Boolean);
      if (h.length) out.axes = h;
    }
    return JSON.parse(JSON.stringify(out));
  };

  K.gearOf = (p, tags) => {
    const ids = new Map(), names = K.rels(p), l = deep(p);
    for (const [[id], rel] of tags) ids.set(rel, [...(ids.get(rel) ?? []), id]);
    const own = (q) => (names.has(q) && ids.has(names.get(q)) ? ids.get(names.get(q)) : q.kind === "group" ? q.kids.flatMap(own) : []), called = (q) => (names.has(q) ? [names.get(q)] : q.kids.flatMap(called));
    const solids = l.filter((q) => q.kind !== "group" && q.game?.collide !== false && own(q).length).map((q) => ({ id: own(q)[0], own: typeof q.game?.collide === "string" ? q.game.collide : undefined, kind: q.kind, m: q.seen(p).m, phys: K.physicsSet(q) }));
    const joints = turns(l).map(([q, w]) => {
      const crew = [q, ...l.filter((x) => riding(x, q))], mine = new Set(crew.flatMap(own)), base = [K.carrier(q), ...l].find((x) => x && own(x).length && !own(x).some((id) => mine.has(id)));
      const lead = q.game[w].lead;
      return { ...turn(q, p, w), ...(lead && { led: true, lead: { joint: called(lead.piece)[0], ratio: lead.ratio } }), ids: [...mine], with: base && own(base)[0], who: called(q)[0], names: [...new Set(crew.flatMap(called))] };
    });
    joints.push(...mated(l, p).map(({ name, mine, base, asm, ...j }) => ({ ...j, of: name, ids: [...new Set(mine.flatMap(own))], with: base.flatMap(own)[0], who: [names.get(asm), name].filter(Boolean).join("."), names: [...new Set(mine.flatMap(called))], asm: names.get(asm) ?? "" })));
    return { solids, joints, acts: l.some(acts) || joints.length > 0 };
  };
  const join = (p, n) => [K.label(p), n].filter(Boolean).join(".");
  K.placedGear = (p) => {
    const f = p.world(), g = p.gear;
    return {
      acts: g.acts,
      solids: g.solids.map(({ id, own, kind, m, phys }) => {
        const w = Fr.then(f, { ...Fr.ID, m });
        return { id, shape: own ?? (kind === "ball" || kind === "csg" || flat(w) && (kind !== "cylinder" || Math.abs(w.m[1][1]) > 0.99) ? SHAPE[kind] : undefined) ?? "hull", phys: phys ?? K.physicsSet(p) };
      }),
      joints: g.joints.map((j) => ({ ...j, now: j.slide ? six(j.now * f.s) : j.now, lead: j.lead && { ...j.lead, joint: join(p, [j.asm, j.lead.joint].filter(Boolean).join(".")) }, who: join(p, j.who), names: j.names.map((n) => join(p, n)), asm: j.asm === undefined ? undefined : join(p, j.asm), at: Fr.point(f, j.at).map(six), axis: aimed(f, j), range: j.slide ? j.range.map((x) => six(x * f.s)) : j.range })),
    };
  };
  const climb = function* (p) {
    for (let q = p, i = 0; q && i < 64; q = K.carrier(q), i++) yield q;
  };
  K.movers = () => {
    const seen = new Map(), crews = new Map(), id = (p) => (seen.has(p) || seen.set(p, seen.size), seen.get(p));
    return (p) => {
      for (const q of climb(p)) {
        if (q === K.home?.top) break;
        if (turns([q]).length) return "p" + id(q);
        const asm = q.parent;
        if (!asm || !K.hinged(asm)) continue;
        if (!crews.has(asm)) crews.set(asm, K.jointed(asm).map((j) => new Set(j.mine)));
        const on = crews.get(asm).flatMap((s, i) => (s.has(q) ? [i] : []));
        if (on.length) return "a" + id(asm) + ":" + on;
      }
      return "";
    };
  };
  const built = (p) => {
    const down = (q) => (q.ids?.length ? q.ids : q.kids.flatMap(down));
    for (let top = p; top; top = top.parent) if (top.ids?.length) {
      if (top === p) return p.ids;
      const rel = K.rels(top).get(p), own = (top.tags ?? []).filter(([, n]) => rel && (n === rel || n.startsWith(rel + "."))).map(([[id]]) => id);
      return own.length ? own : top.ids;
    }
    return down(p);
  };
  const across = (moving) => {
    const crew = new Map(moving.map(([q]) => [q, []]));
    if (crew.size) for (const x of K.all) if (!x.hidden) for (const q of climb(x)) if (q !== x) crew.get(q)?.push(x);
    return moving.map(([q, j]) => {
      const ids = new Set([...j.ids, ...crew.get(q).flatMap(built)]);
      const host = (p) => (p.base ? built(p.base).find((id) => !ids.has(id)) : undefined), above = (p) => p && (host(p) ?? above(p.parent));
      return Object.assign(j, { ids: [...ids], with: host(q) ?? j.with ?? above(q.parent), names: [...new Set([...j.names, ...crew.get(q).map(K.label).filter(Boolean)])] });
    });
  };
  K.joints = [];
  K.gears = (roots) => {
    const all = roots.map((r) => {
      const laid = [], loose = [];
      const seek = (p) => {
        if (p.whole) { if (p.gear && !p.shared) laid.push(p); }
        else if (p.kind === "group") {
          if (turns([p]).length || K.hinged(p)) loose.push(p);
          p.kids.forEach(seek);
        } else loose.push(p);
      };
      seek(r);
      if (!loose.length) return laid.map((p) => [p, K.placedGear(p)]);
      const tags = K.tagsOf(r), g = K.gearOf(r, tags);
      r.gear = g;
      return [[r, K.placedGear(r)]];
    });
    const moving = all.flat().flatMap(([p, g]) => turns(K.sealed(p) ? [p] : deep(p)).map(([q], i) => [q, g.joints[i]]).filter(([, j]) => j));
    const used = new Set(across(moving).flatMap((j) => [...j.ids, j.with]));
    for (const [q, j] of moving) if (K.weighed(q)) j.mass = K.weightOf(q);
    const kept = all.filter((l) => l.some(([, g]) => g.acts || g.solids.some((s) => used.has(s.id)))).flat().map(([, g]) => g);
    const solids = kept.flatMap((g) => g.solids), joints = kept.flatMap((g) => g.joints);
    if (solids.length || joints.length) engine.call("stage.gear", { joints: joints.map(({ who, names, asm, led, ...j }) => ({ ...j, name: who })).sort((a, b) => a.ids.length - b.ids.length), solids });
    K.joints = joints;
  };
})();
