"use strict";
(() => {
  const { Fr, V } = K;
  K.Piece.prototype.freeze = function () {
    if (this.ids) throw new Error(K.say(this) + " is already built; freeze it before rendering");
    K.touch(this.parent);
    this.frozen = true;
    return this;
  };
  const paths = new WeakMap();
  const index = K.indexPaths = (roots, head = "") => {
    for (const [p, n] of K.named(roots)) {
      const path = head + n;
      paths.set(p, path);
      if (p.kind === "group" && !K.sealed(p)) index(p.kids, path + ".");
    }
  };
  const pathOf = (p) => {
    for (let q = p.real ?? p; q; q = q.parent) if (paths.has(q)) return paths.get(q);
  };
  K.traceOf = (p, pose, list) => {
    if (!K.tracing || K.feeling || K.baring) return {};
    const path = pathOf(p);
    if (!path) return {};
    const part = [];
    for (let q = p.real ?? p; q && !paths.has(q) && q.parent; q = q.parent) part.unshift(q.parent.kids.indexOf(q));
    return { path, kind: p.kind, pose, operand: part.length ? part : undefined, paths: list?.length > 1 ? list.slice(0, 64).map(pathOf) : undefined };
  };
  const locate = (path, loose) => {
    let kids = K.roots(), p;
    for (const name of path.split(".")) {
      if (p) {
        if (p.kind !== "group") throw new Error("Cannot descend into " + K.say(p) + " in " + path);
        kids = p.kids;
      }
      const match = K.named(kids).find(([, label]) => label === name);
      if (!match) throw new Error("Unknown edit path: " + path + " (missing " + name + ")");
      p = match[0];
      if (!loose && p.key === undefined && name.includes("#")) throw new Error("Unstable edit path: " + path + ". Assign a key to same-named siblings");
      if (p.ids) throw new Error("Already built: " + path + ". Apply edits before build or rendering");
    }
    return p;
  };
  K.locate = locate;
  const fields = ["set", "color", "look", "shift", "spin", "scale"];
  K.editScene = (edits) => {
    if (!Array.isArray(edits)) throw new Error("Expected edits: [{ path, set, color, shift, spin, scale }]");
    const seen = new Set();
    const targets = edits.map((o) => {
      if (!K.isPlain(o) || typeof o.path !== "string" || !o.path || seen.has(o.path)) throw new Error("Each edit needs a unique path");
      const { path, kind, part, ...delta } = o, keys = Object.keys(delta);
      seen.add(path);
      const p = locate(path);
      if (kind !== undefined && p.kind !== kind || part !== undefined && p.unit?.id !== part) throw new Error("Edit target changed: " + path);
      const bad = keys.find((k) => !fields.includes(k));
      if (!keys.length || bad || keys.includes("color") && keys.includes("look")) throw new Error("Invalid edit at " + path + ": " + (bad ?? "use one of color or look"));
      if (keys.includes("shift") && (!K.isPlain(o.shift) || !Object.values(o.shift).every(Number.isFinite))) throw new Error(path + ": shift expects directions in meters");
      if (keys.includes("spin") && !Number.isFinite(o.spin) || keys.includes("scale") && !(Number.isFinite(o.scale) && o.scale > 0)) throw new Error(path + ": expected spin in degrees and positive scale");
      if (keys.includes("set")) {
        const b = K.core(p).born;
        if (!K.isPlain(o.set) || !Object.keys(o.set).length || !b || !["ball", "box", "cyl", "cone", "torus", "lathe", "plate", "limb", "tube", "rod", "ribbon"].includes(b.title) || p.kind === "mesh" || p.kind === "csg") throw new Error("Unsupported dimension edit at " + path);
        for (const k of Object.keys(o.set)) if (![K.first[b.title], ...b.own, "round", "segs", "crease"].includes(k) || k === "over" || k === "section") throw new Error(path + ": unsupported dimension " + k);
      }
      if (keys.includes("color") && !(/^#[0-9a-f]{6}$/i.test(String(o.color)) || Array.isArray(o.color) && o.color.length === 3 && o.color.every(Number.isFinite))) throw new Error(path + ": color expects #rrggbb or [r,g,b]");
      if (keys.includes("look") && !K.skin(o.look)) throw new Error(path + ": look expects numeric material settings");
      if (keys.some((k) => ["shift", "spin", "set", "scale"].includes(k))) p.open("edit " + path);
      return { p, delta, path, keys };
    });
    for (const { p, delta: o } of targets) {
      if (o.set) p.set(o.set);
      if (o.look) p.look(o.look);
      if (o.color !== undefined) p.adjust({ color: o.color });
      if (o.scale !== undefined) p.grow(o.scale);
      if (o.spin !== undefined) {
        K.touch(p.parent);
        const degrees = o.spin;
        p.nudges.push(Object.assign((f) => ({ ...f, m: f.m.map((v) => V.turn(v, K.Y, degrees)) }), { data: { spin: degrees } }));
      }
      if (o.shift) p.shift(o.shift);
    }
    engine.call("__unit", { op: "edited", edits: targets.map(({ path, keys }) => ({ path, fields: keys })) });
  };
  if (engine.call("__asked", null).plain) K.shading = false;
  const down = (p) => (p.whole ? [p] : p.kids.length && p.kind === "group" ? p.kids.flatMap(down) : [p]);
  const every = (p, top = p) => [p, ...(p !== top && K.sealed(p) ? [] : p.kids.flatMap((k) => every(k, top)))];
  K.unit = (p) => {
    let top = p;
    for (let q = p; q; q = q.parent) {
      if (q.unit || q.frozen) return q;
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
  const safe = (p) => {
    if (K.sealed(p)) return true;
    if (p.stock || p.sim || p.scan || p.redo?.[2] || ["mesh.plane", "mesh.text"].includes(p.redo?.[0])) return false;
    return p.kind !== "mesh" || !!p.redo;
  };
  const fit = (p) => !apart && (p.unit || p.frozen || p.twin && p.kind === "group" || K.crowded && !K.home && many(p)) && !p.hidden && free(p) && (K.fixed(p) ? !p.ids : every(p).every((q) => safe(q) && !q.ids && (q === p || !K.stirs(q, p))));
  const tell = (u, how) => {
    const mats = new Set(), objs = [];
    const cutting = how === "cut";
    let mono = cutting;
    const dress = (name) => {
      mats.add(name);
      return name;
    };
    const one = (p, f) => {
      if (p !== u || p.kind !== "csg") p.local();
      const key = p === u ? undefined : p.key;
      if (!cutting && K.fixed(p)) {
        Object.keys(K.sizes(p)).forEach(dress);
        return { key, seal: p.seal.key, slight: p.slight, game: p.game, f: p === u ? 0 : [f.m, f.t, f.s, f.flip], n: p === u ? "" : p.name };
      }
      const { mat, over, path, ...opts } = p.opts, { box, id, ...spec } = p.spec;
      if (p.kind === "mesh") {
        mono = false;
        if (!p.redo) objs.push(id);
      }
      for (const step of p.spec.steps ?? []) {
        if (step.skin) dress(K.paint(step.skin));
        if (step.how?.skin) dress(step.how.skin);
        if (step.skin || step.how?.skin || step.blend || K.work[step.op]) mono = false;
      }
      if (K.organic(p)) mono = false;
      const m = p.kids.length ? undefined : dress(K.matOf(p));
      if (m !== undefined && p.redo?.[1].cut !== undefined) dress(K.cutOf(p, m));
      return {
        k: p.kind, n: p === u ? "" : p.name, s: spec, o: opts, z: p.stretch, f: [f.m, f.t, f.s, f.flip], b: p.soft, g: p.redo, w: p.own && p.scan ? id : p.own, h: p !== u && !!p.how, l: p.husk, j: K.hinged(p) ? K.jointed(p).map(({ mine, base, ...j }) => j) : p.game,
        m, key, frozen: p.frozen, hidden: p.hidden, lay: m !== undefined ? K.layOf(p) : undefined, twin: !!p.twin,
        p: p.path ? p.path() : undefined,
        u: p.unit && [p.unit.id, p.unit.error, p.unit.game, K.bindingHash(p.unit)],
        y: p.slight,
        c: p.kids.map((k) => one(k, Fr.then(f, k.local()))),
      };
    };
    const d = one(u, Fr.ID), names = [...mats];
    const tint = mono && names.length === 1 && !K.grained(names[0]) && !K.pictured(names[0]) ? names[0] : undefined;
    const erase = (n) => { delete n.m; n.c.forEach(erase); };
    if (tint) erase(d);
    const looks = tint ? "mono" : names.map((m) => [m, K.grained(m), K.fitted(m), K.footAt(m), K.runs(m), K.pictured(m), K.speckled(m), K.specOf(m)]);
    const core = toArgs([d, looks, K.detail, K.facets]);
    return { core, tint, desc: core + toArgs([K.shading !== false, !!K.live, !!K.feeling, K.gaming(), K.moves(u), how || !u.parent || u.unit || u.frozen ? 0 : K.slackOf(u)]), mats: names, objs };
  };
  K.tagsOf = (p) => {
    const out = [];
    for (const [q, n] of K.rels(p)) if (q.kind !== "group" || q.tags) for (const [ref, rel] of q.tags ?? (q.refs ?? []).map((r) => [r, ""])) out.push([ref, [n, rel].filter(Boolean).join(".")]);
    return out;
  };

  K.leaf = (p) => p.kind !== "group" || !!p.whole && K.sealed(p);

  const within = (p) => (Object.getOwnPropertyDescriptor(p, "kids")?.get ? [] : p.kids.flatMap((k) => [k, ...within(k)]));
  let depth = 0;
  K.raise = (p, end) => {
    const keep = p.world, was = K.home, h = K.hands;
    p.world = () => Fr.ID;
    K.home = { top: p, tag: "_" + (K.sealed(p) ? p.seal.key.slice(0, 10) : "u" + ++depth) + "." };
    try {
      return K.scope(() => K.alone(p, () => {
        if (K.tracing && p.kind === "group" && paths.has(p) && K.sealed(p)) index(p.kids, paths.get(p) + ".");
        const singles = K.wholes(p.kids);
        h.twins(down(p).filter((q) => !q.ids));
        const ids = [...new Set(h.build(p))];
        return end({ ids, singles, tags: K.tagsOf(p) });
      }));
    } finally {
      p.world = keep;
      within(p).forEach((q) => Object.assign(q, { ids: null, gone: undefined, whole: undefined, shared: undefined, refs: undefined, tags: undefined, gear: undefined }));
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
  const lay = ({ list: l, t }) => {
    const h = K.hands, found = engine.call("__unit", { op: "find", id: l[0].unit?.id ?? l[0].name, ...t, ...K.traceOf(l[0], K.tracing && !K.feeling ? l[0].local() : undefined, l), frozen: !!l[0].frozen || K.fixed(l[0]) });
    const { key, names, map: raw } = found.names ? found : make(l[0], found.key), map = JSON.parse(raw);
    const one = l.length < 2 || K.moves(l[0]) || map.gear?.joints.length > 0 || K.gaming() && new Set(l.map(K.movers())).size > 1, out = [];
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
        if (!by.has(key)) by.set(key, { list: [], t: d });
        by.get(key).list.push(p);
      } else if (!p.hidden && !p.ids) {
        if (K.tracing && (p.frozen || p.unit)) {
          const reason = apart ? "apart" : !free(p) ? "operand" : every(p).some((q) => !safe(q)) ? "external-or-stateful" : "moving-or-built";
          engine.call("__unit", { op: "bypass", reason, ...K.traceOf(p) });
        }
        if (p.kind === "group") p.kids.forEach(seek);
      }
    };
    roots.forEach(seek);
    return [...by.values()].flatMap(lay);
  };

  K.finish = (roots, singles) => {
    const game = K.gaming();
    const ids = [...new Set(roots.flatMap(down).filter((q) => !q.whole && !q.scan).flatMap((q) => q.ids ?? []))];
    if (!K.feeling) roots.forEach((p) => K.courses(down(p).filter((q) => !q.whole && !q.scan)));
    if (K.shading !== false && !K.live) {
      const { skip: slight = [] } = thin(roots.flatMap((p) => p.whole && K.sealed(p) ? [p] : every(p))), skip = [...slight, ...K.unplaced()];
      if (ids.length) K.shade({ ids, sparse: true, among: game ? ids : undefined, skip });
      if (singles.length && !game) engine.call("stage.contact", { units: singles.filter((l) => !skip.includes(l[0])), skip });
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
