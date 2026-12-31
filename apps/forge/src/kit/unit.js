"use strict";
(() => {
  const K = globalThis.__kit;
  const { Fr } = K;
  if (engine.call("__asked", null).plain) K.shading = false;
  const down = (p) => (p.whole ? [p] : p.kids.length && p.kind === "group" ? p.kids.flatMap(down) : [p]);
  const every = (p, top = p) => [p, ...(p !== top && K.sealed(p) ? [] : p.kids.flatMap((k) => every(k, top)))];
  K.unit = (p) => {
    let top = p;
    for (let q = p; q; q = q.parent) {
      if (q.unit) return q;
      top = q;
    }
    return top;
  };
  K.alone = (p, fn) => {
    const was = K.turnCount;
    K.turnCount = 1;
    try {
      return fn();
    } finally {
      K.turnCount = was;
    }
  };

  const free = (p) => {
    for (let q = p.parent; q; q = q.parent) if (q.kind !== "group") return false;
    return true;
  };
  const many = (p) => p.kind === "group" && p.kids.some((k) => k.kind === "group" || p.kids.length > 2);
  const apart = engine.call("__asked", null).apart === true;
  const fit = (p) => !apart && (p.unit || p.twin && p.kind === "group" || K.crowded && !K.home && many(p)) && !p.hidden && free(p) && (K.fixed(p) ? !p.ids : every(p).every((q) => !q.ids && (q === p || !K.stirs(q, p))));
  const tell = (u) => {
    const mats = new Set(), objs = [];
    const dress = (name) => {
      mats.add(name);
      return name;
    };
    const one = (p, f) => {
      if (p !== u || p.kind !== "csg") p.local();
      if (K.fixed(p)) {
        Object.keys(K.sizes(p)).forEach(dress);
        return { seal: p.seal.key, f: p === u ? 0 : [f.m, f.t, f.s, f.flip], n: p === u ? "" : p.name };
      }
      const { mat, over, path, ...opts } = p.opts, { box, id, ...spec } = p.spec;
      if (p.kind === "mesh" && (!p.own || p.taken)) objs.push(id);
      (p.spec.steps ?? []).forEach((s) => s.skin && dress(K.paint(s.skin)));
      return {
        k: p.kind, n: p === u ? "" : p.name, s: spec, o: opts, z: p.stretch, f: [f.m, f.t, f.s, f.flip], b: p.soft, g: p.redo, w: p.own && p.scan ? id : p.own, h: p !== u && !!p.how, l: p.shell, j: K.hinged(p) ? K.jointed(p).map(({ mine, base, ...j }) => j) : p.game,
        m: p.kids.length ? undefined : dress(K.matOf(p)),
        p: p.path ? p.path() : undefined,
        u: p.unit && [p.unit.id, p.unit.error],
        y: p.slight,
        c: p.kids.map((k) => one(k, Fr.then(f, k.local()))),
      };
    };
    const d = one(u, Fr.ID), core = JSON.stringify([d, [...mats].map((m) => [m, K.grained(m), K.fitted(m), K.footAt(m)]), K.detail, K.facets]);
    return { core, desc: core + JSON.stringify([K.shading !== false, K.gaming(), K.moves(u)]), mats: [...mats], objs };
  };
  K.tagsOf = (p) => {
    const out = [];
    for (const [q, n] of K.rels(p)) if (q.kind !== "group" || q.tags) for (const [ref, rel] of q.tags ?? (q.refs ?? []).map((r) => [r, ""])) out.push([ref, [n, rel].filter(Boolean).join(".")]);
    return out;
  };

  K.leaf = (p) => p.kind !== "group" || !!p.whole && K.sealed(p);

  let depth = 0;
  K.raise = (p, end) => {
    const keep = p.world, was = K.home, h = K.hands;
    p.world = () => Fr.ID;
    K.home = { top: p, tag: "_" + (K.sealed(p) ? p.seal.key.slice(0, 10) : "u" + ++depth) + "." };
    try {
      return K.scope(() => K.alone(p, () => {
        const singles = K.wholes(p.kids);
        h.twins(down(p).filter((q) => !q.ids));
        const ids = [...new Set(h.build(p))];
        return end({ ids, singles, tags: K.tagsOf(p) });
      }));
    } finally {
      p.world = keep;
      if (K.sealed(p)) every(p).slice(1).forEach((q) => Object.assign(q, { ids: null, gone: undefined, whole: undefined, shared: undefined, refs: undefined, tags: undefined, gear: undefined }));
      K.home = was;
      depth = was ? depth : 0;
    }
  };
  const thin = (l) => { const s = [...new Set(l.filter((q) => q.slight).flatMap((q) => q.ids ?? []))]; return s.length ? { skip: s } : {}; };
  const make = (p, key) => K.raise(p, ({ ids, singles, tags }) => {
    const l = every(p), skip = thin(l), own = [...new Set(down(p).filter((q) => !q.whole).flatMap((q) => q.ids))];
    if (!K.feeling) K.courses(down(p).filter((q) => !q.whole));
    if (K.shading !== false && !K.live && own.length) K.shade({ ids: own, among: ids, slack: K.slackOf(p), ...skip });
    if (K.shading !== false && singles.length && !K.gaming()) engine.call("stage.contact", { units: singles, among: ids, ...skip });
    const names = ids.map((id) => {
      const k = l.findIndex((q) => q.kind === "mesh" && !q.own && q.spec.id === id);
      return k < 0 ? id.slice(K.home.tag.length) : "=" + k;
    });
    const at = new Map(ids.map((id, i) => [id, i])), ref = ([id, ...r]) => [at.get(id), ...r];
    const map = { each: K.fixed(p) ? [] : l.map((q) => [(q.ids ?? []).map((id) => at.get(id)), (q.refs ?? []).map(ref)]), tags: tags.filter(([r]) => at.has(r[0])).map(([r, rel]) => [...ref(r), rel]) };
    if (K.gaming()) {
      const gear = K.gearOf(p, tags), part = (id) => at.get(id);
      gear.solids.forEach((s) => { s.id = part(s.id); });
      gear.joints.forEach((j) => { [j.ids, j.with] = [j.ids.map(part), part(j.with)]; });
      Object.assign(map, { gear, note: K.noteOf(p) });
    }
    return engine.call("__unit", { op: "keep", key, ids, names, map: JSON.stringify(map) });
  });
  const loose = (p) => (K.fixed(p) ? [] : every(p).filter((q) => q.kind === "mesh" && !q.own).map((q) => q.spec.id));
  const settle = (p, map, ids, names, at, nth) => {
    const shared = at !== undefined;
    const ref = ([i, s, c, n]) => (!shared ? [ids[i], s, c, n] : at[i][1] ? [at[i][0], names[i] + s.replace(/^@+/, ""), c + n, nth] : [at[i][0], s, c, nth * at[i][2] + n]);
    p.tags = map.tags.map((t) => [ref(t), t[4]]);
    if (map.gear && !shared) p.gear = { acts: map.gear.acts, solids: map.gear.solids.map((s) => ({ ...s, id: ids[s.id] })), joints: map.gear.joints.map((j) => ({ ...j, ids: j.ids.map((i) => ids[i]), with: ids[j.with] })) };
    if (K.fixed(p)) return Object.assign(p, { ids, whole: true, shared: shared || undefined });
    every(p).forEach((q, k) => {
      const [own, refs] = map.each[k];
      Object.assign(q, { ids: !own.length ? null : shared ? ids : own.map((i) => ids[i]), whole: true, shared: shared || undefined, refs: refs.map(ref) });
    });
    return p;
  };
  const lay = (l) => {
    const h = K.hands, t = tell(l[0]), found = engine.call("__unit", { op: "find", id: l[0].unit?.id ?? l[0].name, ...t });
    const { key, names, map: raw } = found.names ? found : make(l[0], found.key), map = JSON.parse(raw);
    if (K.sealed(l[0]) && K.shading !== false && l[0].seal.unit !== key) {
      l[0].seal.unit = key;
      K.dirty(l[0].seal);
    }
    const one = l.length < 2 || K.moves(l[0]) || map.gear?.joints.length > 0, out = [];
    const put = (more) => engine.call("__unit", { op: "put", key, ...more });
    const note = (p, ids) => {
      const n = p.unit || map.note ? { ...map.note, ...(p.unit ? K.noteOf({ unit: { ...p.unit, error: undefined, game: undefined }, kind: "" }) : {}), ...p.unit?.game } : null;
      if (n) K.bindNote(n, one || l.every((q) => K.bindingHash(q.unit) === K.bindingHash(p.unit)) ? p.unit : undefined);
      if (n && ids.length && !K.home) engine.call("stage.note", { id: ids[0], note: { ...n, ids: ids.length > 1 ? ids : undefined } });
    };
    for (const p of one ? l : []) {
      const full = h.nameOf(p), own = K.fixed(p) ? [] : every(p), root = names.some((n) => n[0] === "@") && K.unique(full);
      const ids = put({ drop: loose(p), names: names.map((n) => (n[0] === "=" ? own[n.slice(1)].spec.id : n[0] === "@" ? root + n.slice(1) : K.unique(full + (full ? "." : "") + n))), list: [Fr.placed(p.world())] }).ids;
      settle(p, map, ids, names);
      note(p, ids);
      out.push(ids);
    }
    if (!one) {
      const { ids, at } = put({ id: K.unique(h.nameOf(l[0]) || l[0].name), drop: l.flatMap(loose), list: l.map((p) => Fr.placed(p.world())) });
      l.forEach((p, i) => settle(p, map, ids, names, at, i));
      note(l[0], ids);
    }
    return out;
  };
  K.tell = tell;
  K.wholes = (roots) => {
    const by = new Map();
    const seek = (p) => {
      if (fit(p)) {
        const d = tell(p);
        const key = JSON.stringify([d.desc, d.objs.length ? engine.call("__marks", d.objs) : 0]);
        by.set(key, [...(by.get(key) ?? []), p]);
      } else if (p.kind === "group" && !p.hidden && !p.ids) p.kids.forEach(seek);
    };
    roots.forEach(seek);
    return [...by.values()].flatMap(lay);
  };

  K.finish = (roots, singles) => {
    const game = K.gaming();
    const ids = [...new Set(roots.flatMap(down).filter((q) => !q.whole && !q.scan).flatMap((q) => q.ids ?? []))];
    if (!K.feeling) roots.forEach((p) => K.courses(down(p).filter((q) => !q.whole && !q.scan)));
    if (K.shading !== false && !K.live) {
      const skip = thin(roots.flatMap((p) => every(p)));
      if (ids.length) K.shade({ ids, sparse: true, among: game ? ids : undefined, ...skip });
      if (singles.length && !game) engine.call("stage.contact", { units: singles, ...skip });
    }
    K.joints = [];
    if (game) K.gears(K.roots());
    const tell = (p) => {
      if (p.whole) return;
      const n = p.unit || !p.parent ? K.noteOf(p) : null, own = [...new Set(down(p).flatMap((q) => q.ids ?? []))];
      if (n) K.bindNote(n, p.unit);
      if (n && own.length) engine.call("stage.note", { id: own[0], note: { ...n, ids: own.length > 1 ? own : undefined } });
      if (p.kind === "group") p.kids.forEach(tell);
    };
    roots.forEach(tell);
  };
})();
