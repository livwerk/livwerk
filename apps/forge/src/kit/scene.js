"use strict";
(() => {
  const { V, Fr, Piece, Spot } = K;
  const labels = K.labels = new Map(), below = new Map();
  K.names = () => {
    const out = [];
    labels.clear();
    below.clear();
    const walk = (list, head) => {
      for (const [p, n] of K.named(list)) {
        const label = head + n;
        labels.set(p, label);
        const say = ([id, span, c, nth], rel) => out.push([id + "|" + span + "|" + c + "#" + nth, rel ? label + "." + rel : label]);
        if (p.tags) p.tags.forEach(([ref, rel]) => say(ref, rel));
        else if (p.kind === "group") walk(p.kids, label + ".");
        else (p.refs ?? []).forEach((ref) => say(ref));
      }
    };
    walk(K.roots(), "");
    return out;
  };
  K.label = (p) => {
    for (let q = p; q; q = q.parent) {
      const head = labels.get(q) ?? labels.get(K.inner(q)[0]);
      if (!head) continue;
      if (q === p || !q.tags) return head;
      if (!below.has(q)) below.set(q, K.rels(q));
      const rel = below.get(q).get(p);
      return rel ? head + "." + rel : head;
    }
  };

  const FIELDS = ["ids", "gone", "whole", "shared", "refs", "tags", "gear", "fixed"];
  const trial = K.trial = (fn) => {
    if (K.over) return fn();
    const was = new Map(K.all.map((p) => [p, FIELDS.map((k) => p[k])])), links = [...K.links], temps = [...K.temps], loaded = new Map(K.loaded), turns = K.turnCount, back = K.used(), quiet = K.quiet;
    const spares = K.spares();
    const testing = K.testing;
    K.testing = true;
    engine.call("__hold", "keep");
    K.quiet = true;
    try {
      K.flush();
      return fn();
    } finally {
      K.testing = testing;
      engine.call("__hold", "back");
      K.spares(spares);
      K.all.forEach((p) => FIELDS.forEach((k, j) => { p[k] = was.get(p)?.[j]; }));
      K.links.splice(0, K.links.length, ...links);
      K.temps.splice(0, K.temps.length, ...temps);
      K.loaded = loaded;
      K.turnCount = turns;
      K.quiet = quiet;
      back();
    }
  };
  const named = (x) => {
    if (x === undefined || x === null) return undefined;
    if (Array.isArray(x)) return x.flatMap(named);
    if (x && x.left && x.right && x.each) return [x.left, x.right].flatMap(named);
    if (x instanceof Spot) return named(x.piece);
    if (x instanceof Piece) {
      const l = K.sealed(x) ? [K.label(x)].filter(Boolean) : K.inner(x).map(K.label).filter(Boolean);
      if (!l.length) throw new Error(K.say(x) + " is not in the scene: used as a cutter, hidden or not added yet");
      return l;
    }
    if (typeof x === "string") return x;
    throw new Error("Expected a part or name, got " + String(x));
  };
  const where = (e) => {
    for (const l of String(e?.stack ?? "").split("\n")) {
      const m = /([^\s()]+\.m?[jt]s):(\d+):\d+/.exec(l);
      if (m && !m[1].startsWith("engine:")) return m[1].split(/[\\/]/).slice(-2).join("/") + ":" + m[2];
    }
  };
  K.sites = new Map();
  const site = (name) => {
    const full = name.replace(/ \(\d+ parts\)$|, .*$| and \d+ more$/, "");
    let best = null;
    for (const [p, l] of labels) if ((full === l || full.startsWith(l + ".")) && (!best || l.length > best[1].length)) best = [p, l];
    if (!best) return where(K.sites.get(full.replace(/#.*$/, "").split(".")[0]));
    let p = best[0];
    if (full !== best[1]) for (const [q, rel] of K.rels(p)) if (rel === full.slice(best[1].length + 1)) p = q;
    return where(p.site);
  };
  const lined = () => {
    const l = engine.call("__space", { op: "names" }), out = {};
    for (const n of l) {
      const s = site(n);
      if (s) out[n] = s;
    }
    engine.call("__lines", out);
  };
  K.lined = () => trial(lined);
  const ask = (op, a, more) => trial(() => {
    if (["issues", "intersections", "floating", "picture"].includes(op)) lined();
    return K.tellOff("__space", { op, a: named(a), ...more?.() });
  });
  const fits = (label, q) => {
    const have = label.split("."), want = q.split(".");
    return have.some((_, i) => i + want.length <= have.length && want.every((w, k) => (w.includes("#") ? have[i + k] === w : have[i + k].replace(/#.*$/, "") === w)));
  };
  const pick = (q) => {
    K.names();
    const all = [...labels].filter(([p, l]) => !p.husk && fits(l, q)), top = all.filter(([, l]) => all.every(([, m]) => !l.startsWith(m + ".")));
    if (all.length) return top.map(([p]) => p);
    for (const [root, label] of labels) if (q.startsWith(label + ".")) {
      let p = root;
      for (const name of q.slice(label.length + 1).split(".")) {
        p = p.kind === "group" && K.named(p.kids).find(([, n]) => n === name)?.[0];
        if (!p) break;
      }
      if (p) return [p];
    }
    for (const [p, l] of labels) if (K.sealed(p)) for (const [x, rel] of K.rels(p)) if (rel && fits(l + "." + rel, q)) return [x];
    if (!engine.call("stage.list", {}).objects.some((o) => o.id === q)) throw new Error("No part named " + q + " in the scene");
    const p = API.solid(q);
    p.hidden = true;
    return [p];
  };
  const joints = (who) => {
    const want = who === undefined ? null : [].concat(named(who)), got = (K.joints ?? []).filter((j) => !want || want.some((x) => j.who.startsWith(x + ".") || fits(j.who, x))).map(({ names, ...j }) => ({ ...j, ids: names }));
    if (!got.length) throw new Error((want ? want.join(", ") + ": " : "Scene: ") + "no parts with hinge or rail");
    return got;
  };
  const host = (path) => {
    for (const [p, l] of labels) if (l === path) return p;
    for (const [p, l] of labels) if (K.sealed(p) && path.startsWith(l + ".")) for (const [x, rel] of K.rels(p)) if (l + "." + rel === path) return x;
  };
  const seek = (x) => (typeof x === "string" ? pick(x) : Array.isArray(x) && x.some((y) => typeof y === "string") ? x.flatMap(seek) : x);
  const view = (cam, o) => (typeof cam === "string" ? cam : K.eye({ ...cam, ...(cam?.look === undefined ? {} : { look: seek(cam.look) }) }, o.aspect ?? 16 / 9));
  const left = [], kept = new Set();
  K.tidy = () => {
    if (!K.manual) return;
    const own = new Set([...kept, ...K.all.filter((p) => p.added).flatMap((p) => [K.sealed(p) ? undefined : p.spec?.id, ...(p.ids ?? [])])]), mine = K.all.filter((p) => !p.parent && !p.hidden && !p.added && !p.gone);
    const loose = [...K.sites.keys()].filter((id) => !own.has(id) && !mine.some((p) => p.kind === "mesh" && p.spec.id === id));
    const have = new Set(engine.call("stage.list", {}).objects.map((o) => o.id)), idle = [...(K.crowds ?? [])].filter((c) => !c.added), drop = [...loose, ...idle.flatMap((c) => c.ids), ...mine.filter((p) => p.kind === "mesh").map((p) => p.spec.id)].filter((id) => have.has(id));
    left.push(...mine.map((p) => [p.name, where(p.site)]), ...idle.map((c) => [c.name]), ...loose.filter((id) => have.has(id)).map((id) => [id, where(K.sites.get(id))]));
    if (drop.length) API.livwerk.call("mesh.delete", { ids: drop });
    const many = (l) => [...l.reduce((m, [n, w]) => m.set(n, [(m.get(n)?.[0] ?? 0) + 1, w]), new Map())].map(([n, [k, w]]) => n + (k > 1 ? "×" + k : "") + (w ? "(" + w + ")" : ""));
    engine.call("__placed", { put: K.roots().length + kept.size, names: many([...[...kept].map((n) => [n]), ...K.roots().map((p) => [p.name])]).slice(0, 8), left: many(left) });
  };
  const manual = () => {
    if (K.all.length || K.sites.size) throw new Error("scene.manual() affects the whole script. Call it immediately after imports before building anything");
    K.manual = true;
  };
  const add = (...l) => {
    const all = l.flatMap(function flat(x) { return x?.each ? [x.left, x.right].flatMap(flat) : Array.isArray(x) ? x.flatMap(flat) : [x]; });
    if (!K.manual) throw new Error("Parts are added automatically. To use add explicitly, start with scene.manual()");
    for (const p of all) {
      if (typeof p === "string") {
        if (!engine.call("stage.list", {}).objects.some((o) => o.id === p)) throw new Error("No object named " + p + " on the workbench");
        kept.add(p);
        continue;
      }
      if (K.crowds?.has(p)) {
        p.added = true;
        continue;
      }
      if (!(p instanceof Piece)) throw new Error("scene.add expects a part or object name, got " + String(p));
      if (p.parent) throw new Error(K.say(p) + " already belongs to " + K.say(p.parent) + ". Add that group or use .clone() for a separate copy");
      p.added = true;
    }
    K.epoch++;
    return l.length === 1 ? l[0] : all;
  };
  const data = (o, k) => Object.getOwnPropertyDescriptor(o, k)?.value;
  const short = (s) => typeof s === "string" ? (s.length > 96 ? s.slice(0, 95) + "…" : s) : undefined;
  const scalar = (v) => short(v) ?? (Number.isFinite(v) || typeof v === "boolean" ? v : null);
  const value = (v) => {
    if (Array.isArray(v)) return v.length > 8 ? "[" + v.length + "]" : Array.from({ length: v.length }, (_, i) => scalar(data(v, i)));
    if (v && typeof v === "object") return short(data(v, "color")) ?? short(data(v, "name")) ?? "[object]";
    return typeof v === "function" ? "[function]" : scalar(v);
  };
  const parameter = (d, now) => {
    const out = { type: d.type, value: value(now), default: value(d.value) };
    for (const k of ["min", "max", "step", "unit", "note", "role"]) if (d[k] != null && d[k] !== "") out[k] = scalar(d[k]);
    if (Array.isArray(d.of)) {
      out.of = Array.from({ length: Math.min(16, d.of.length) }, (_, i) => scalar(data(d.of, i)));
      if (d.of.length > 16) out.ofCount = d.of.length;
    }
    return out;
  };
  const boundSummary = (model) => {
    const keys = Object.keys(model.schema);
    const selected = keys.filter(model.locked).concat(keys.filter((k) => !model.locked(k))).slice(0, 16);
    const params = Object.fromEntries(selected.map((k) => {
      const d = parameter(model.schema[k], model.current(k));
      if (model.locked(k)) d.locked = true;
      return [k, d];
    }));
    return { part: short(model.id), derived: model.derived, paramCount: keys.length, params };
  };
  const shape = (p) => {
    const kids = data(p, "kids");
    if (!kids) return;
    const spots = Object.keys(data(p, "spots") ?? {});
    return { spots: spots.slice(0, 32).map(short), spotCount: spots.length, childCount: kids.length,
      children: kids.slice(0, 12).map((q) => {
        const unit = q.unit, provide = K.modelOf(unit)?.provide;
        const child = { name: short(q.name), kind: q.kind, part: short(unit?.id) };
        if (provide) child.provide = short(provide);
        return child;
      }) };
  };
  const shapes = new WeakMap();
  K.rememberShape = (p) => {
    if (shapes.has(p.seal)) return;
    const info = shape(p);
    if (info) shapes.set(p.seal, info);
  };
  const authorSite = (p) => {
    for (const line of String(p.site?.stack ?? "").split("\n")) {
      if (!/^\s*at /.test(line) || /engine:|\beval at |<anonymous>/.test(line)) continue;
      const m = /(?:\(|at (?:async )?)([^()]+\.(?:livwerk|forge)\.[cm]?[jt]s):(\d+):(\d+)\)?$/.exec(line);
      if (!m) continue;
      const file = m[1].split(/[\\/]/).filter(Boolean).slice(-2).join("/");
      if (!file.includes(":") && file.length <= 128) return file + ":" + m[2] + ":" + m[3];
    }
  };
  K.siteOf = authorSite;
  const transparent = (p) => p.kind === "group" && (p.husk || p.name === "pair");
  const ready = (list) => list && list.every((q) => !transparent(q) || ready(data(q, "kids")));
  const piecePath = (p) => {
    if (transparent(p)) return;
    const path = [];
    for (let q = p; q;) {
      let parent = q.parent;
      while (parent && transparent(parent)) parent = parent.parent;
      if (parent && parent.kind !== "group") return;
      const list = parent ? data(parent, "kids") : K.roots();
      if (!ready(list)) return;
      const name = K.named(list).find(([x]) => x === q)?.[1];
      if (!name) return;
      path.push(name);
      q = parent;
    }
    return path.reverse().join(".");
  };
  const slotOf = (p) => {
    for (let child = p; child; child = child.parent) {
      const mark = K.groupSlot(child);
      if (!mark) continue;
      if (!child.parent || data(child.parent, "kids") !== mark.kids || !mark.kids.includes(child)) return;
      for (let q = child.parent; q; q = q.parent) {
        if (!q.unit) {
          if (q.kind !== "group") return;
          continue;
        }
        const model = K.modelOf(q.unit);
        if (!model?.bindings.some(([name]) => name === mark.name)) return;
        const slot = { part: q.unit.id, name: mark.name }, path = piecePath(q);
        if (path) slot.path = path;
        return slot;
      }
      return;
    }
  };
  const sourceOf = (p) => {
    const source = {}, site = authorSite(p), path = piecePath(p);
    if (site) source.site = site;
    if (path) source.path = path;
    for (let q = p; q; q = q.parent) {
      const model = K.modelOf(q.unit);
      if (!model || !Object.keys(model.schema).length) continue;
      const owner = source.owner = { part: q.unit.id };
      if (model.origin) owner.origin = { ...model.origin };
      const at = q === p ? path : piecePath(q);
      if (at) owner.path = at;
      break;
    }
    const slot = slotOf(p);
    if (slot) source.slot = slot;
    return source;
  };
  const describe = (p, filter = {}) => {
    const factory = K.factoryModel(p);
    if (!factory && !(p instanceof Piece)) throw new Error("scene.describe expects a part, imported factory or .derive factory");
    if (!filter || !K.record(filter) || Object.keys(filter).some((k) => k !== "param" && k !== "slot" && (factory || (k !== "source" && k !== "joints"))))
      throw new Error('scene.describe accepts param and slot; parts also accept source: true and joints: true');
    const source = data(filter, "source");
    if (source !== undefined && typeof source !== "boolean") throw new Error("scene.describe source must be boolean");
    const joints = !factory && data(filter, "joints");
    if (joints !== undefined && typeof joints !== "boolean") throw new Error("scene.describe joints must be boolean");
    const model = factory ?? K.modelOf(p.unit);
    const out = factory ? { name: short(factory.id), kind: "factory", derived: factory.derived } : { name: short(p.name), kind: p.kind };
    const keys = Object.keys(model?.schema ?? {}), slots = new Map(model?.bindings);
    const select = (list, key, label, limit) => {
      const name = data(filter, key);
      if (name === undefined) return list.slice(0, limit);
      if (typeof name !== "string") throw new Error("scene.describe " + key + " requires a name string");
      if (!list.includes(name)) throw new Error("Unknown " + label + "“" + short(name) + "”" + (list.length ? ", e.g. " + list.slice(0, 6).map(short).join(", ") : ""));
      return [name];
    };
    const params = select(keys, "param", "parameter ", 48), selected = select([...slots.keys()], "slot", "slot ", 32);
    if (model) {
      const { schema, part, presets, preset } = model, names = Object.keys(presets);
      const current = factory ? factory.current : (k) => data(p.unit.params, k);
      Object.assign(out, { part: short(factory ? factory.id : p.unit.id), title: short(data(part, "name")), note: short(data(part, "note")),
        preset: short(preset), presets: names.slice(0, 32).map(short), presetCount: names.length,
        paramCount: keys.length, params: Object.fromEntries(params.map((k) => [k, parameter(schema[k], current(k))])), slotCount: slots.size });
      if (factory?.derived && typeof factory.locked === "function") {
        for (const k of params) {
          const locked = factory.locked(k);
          if (typeof locked === "boolean") out.params[k].locked = locked;
        }
      }
      if (model.provide) out.provide = short(model.provide);
      if (slots.size) out.slots = Object.fromEntries(selected.map((k) => {
        const d = slots.get(k);
        const child = factory && data(filter, "slot") !== undefined && factory.boundModel(k);
        return [k, { type: short(d.type), note: short(d.note), ...(d.match && { match: { ...d.match } }),
          ...(d.fallback && { fallback: d.fallback }), ...(d.inheritedFrom && { inheritedFrom: d.inheritedFrom }),
          ...(d.replacement !== undefined && { replacement: short(d.replacement), derived: d.derived }),
          ...(child && { bound: boundSummary(child) }) }];
      }));
    }
    if (factory) return out;
    if (source) {
      out.source = sourceOf(p);
      const rules = K.explain(p, piecePath);
      if (rules.length) out.relations = rules;
    }
    if (joints) Object.assign(out, K.describeJoints(p, piecePath, (q) => data(q, "kids")));
    const info = shape(p) ?? shapes.get(p.seal);
    if (!info) return { ...out, deferred: true };
    return { ...out, ...info, spots: [...info.spots], children: info.children.map((c) => ({ ...c })) };
  };
  const relate = (how, who, o = {}) => ask("relate", who, () => ({ how, ...o }));
  const eyeOf = (to) => {
    if (Array.isArray(to) && to.length === 3 && to.every(Number.isFinite)) return to;
    if (to instanceof Piece || to instanceof Spot || typeof to === "string") return (typeof to === "string" ? pick(to)[0] : to instanceof Spot ? to.piece : to).bounds().center;
    return view(to, {}).slice(0, 3);
  };
  const free = (on, { size = [0.1, 0.1, 0.1], gap = 0, count = 4, on: top } = {}) => {
    if (!Array.isArray(size) || size.length !== 3 || !size.every((x) => x > 0)) throw new Error("freeSpace size must specify [width, height, depth] in meters");
    return ask("free", on, () => ({ size, gap, n: count, top: named(top) }));
  };
  Piece.prototype.freeSpace = function (o) {
    return free(this, o);
  };
  API.scene = Object.freeze({
    edit: (edits) => K.editScene(edits),
    describe,
    design: (who) => K.design(who == null ? K.roots() : K.flat(seek(who))),
    dependents: (who, o) => K.dependents(K.flat(seek(who)), o),
    checkDesign: (who, o) => K.verify(who == null ? K.roots() : K.flat(seek(who)), o),
    revise: (edits) => K.revise(edits),
    snapshot: () => K.snapshot(),
    restore: (data) => K.restore(data),
    sync: (data) => K.syncDesign(data),
    graph: (o) => K.graph(o),
    require: (p, spec) => K.requireDesign(p, spec),
    manual,
    add,
    get: (name) => pick(name)[0],
    select: (q) => K.select(q),
    bounds: K.ways.bounds, raycast: K.ways.raycast, closestPoint: K.ways.closestPoint, normalAt: K.ways.normalAt, contains: K.ways.contains, sampleSurface: K.ways.sampleSurface,
    list: (who) => ask("list", who),
    inspect: (who) => ask("inspect", who),
    neighbors: (who, o = {}) => ask("neighbors", who, () => o),
    intersections: (who, o = {}) => ask("intersections", who, () => o),
    floating: (who, o = {}) => ask("floating", who, () => o),
    contour: K.contour,
    between: (a, b, o) => (a instanceof Piece || typeof a === "string" ? relate("between", a, { with: named(b) }) : K.between(a, b, o)),
    nearest: (who, o = {}) => (Array.isArray(who) && who.length === 3 && who.every(Number.isFinite) ? ask("relate", undefined, () => ({ how: "nearest", point: who, ...o })) : relate("nearest", who, o)),
    above: (who, o = {}) => relate("above", who, o),
    below: (who, o = {}) => relate("below", who, o),
    inside: (who) => relate("inside", who),
    touching: (who, o = {}) => relate("touching", who, o),
    facing: (to, { of, within = 60 } = {}) => trial(() => {
      const eye = eyeOf(to), roots = of === undefined ? K.roots() : K.flat(seek(of)), l = of === undefined && roots.length === 1 && roots[0].kind === "group" ? roots[0].kids : roots.length === 1 && of !== undefined && roots[0].kind === "group" ? roots[0].kids : roots;
      return l.filter((p) => K.label(p)).map((p) => {
        const f = p.world(), way = V.sub(eye, Fr.point(f, p.mid)), look = V.norm(Fr.dir(f, [0, 0, 1])), off = API.acosd(API.clamp(V.dot(look, V.norm([way[0], 0, way[2]], look)), -1, 1));
        return { who: K.label(p), off: +off.toFixed(1) };
      }).filter((x) => x.off <= within).sort((a, b) => a.off - b.off);
    }),
    freeSpace: (on, o = {}) => free(on, o),
    emptySpace: (on, o = {}) => free(on, o),
    report: () => ask("report"),
    seam: (a, b) => K.seam(a, b),
    issues: (who, o = {}) => ask("issues", who, () => o),
    section: (o = {}) => ask("section", o.of, () => ({ ...o, of: undefined })),
    visible: (cam, who, o = {}) => ask("visible", who, () => ({ cam: view(cam, o), ...o })),
    picture: (path, o = {}) => ask("picture", o.of, () => ({ path, ...o, of: undefined, from: o.from === undefined ? undefined : K.angles(o.from) })),
    sweep: (who, plan) => trial(() => {
      try {
        return K.sweep(joints(who), plan, { host, named });
      } finally {
        K.clear();
      }
    }),
  });
})();
