"use strict";
(() => {
  const { Piece, Selection } = K;
  const instances = new WeakMap();
  const REPLAY = ["look", "adjust", "noise", "round", "bevel", "set", "tag", "guide", "collide", "lock", "hinge", "drives", "rail", "wear", "dust", "fade", "bend", "twist", "taper", "subdivide", "melt", "state", "onClick", "shift", "grow", "mirror", "on", "under", "hang", "against", "beside", "inside", "at", "center", "pin", "connect", "frame", "replace", "update", "physics", "button", "anchor", "socket", "amend"];
  const KEPT = ["tag", "lock", "shift", "grow", "mirror", "on", "under", "hang", "against", "beside", "inside", "at", "center", "pin", "connect", "frame", "replace", "update"];
  const STUCK = ["union", "subtract", "intersect", "wrap", "fillet", "quads", "moss"];
  const LAST = ["look", "set"];
  let depth = 0, barrier = null;
  const level = (d, top, fn) => {
    const was = [depth, barrier];
    [depth, barrier] = [d, top];
    try { return fn(); } finally { [depth, barrier] = was; }
  };
  K.authoring = (fn) => level(0, null, fn);
  (K.keyed ??= []).push(Object.assign(instances, { carry() {} }));
  const homeOf = (p) => ({ how: p.how, nudges: p.nudges.length, size: p.size, flip: p.flip, rules: K.ruleCount(p), since: K.relationCount() });
  K.settled = (p, source) => { instances.set(p, { ...source, born: source.options ?? {}, home: homeOf(p), changes: [] }); };
  K.instanceOf = (p) => instances.get(p);
  const climb = (q) => {
    if (!q.parent) return { up: null };
    let up = q.parent;
    const list = up;
    while (up && up.kind === "group" && (up.husk || up.name === "pair")) up = up.parent;
    if (!up || up.kind !== "group") return { up: up ?? null, inside: !!up, list };
    return { up, name: K.named(up.kids).find(([x]) => x === q || x === K.inner(q)[0])?.[1] };
  };
  const record = (p, method, args) => {
    let path = "", cut = false, lift = 0;
    for (let q = p; q.kind === "group" && q.husk && !instances.has(q); q = q.kids[0]) lift++;
    for (let q = p; q && q !== barrier;) {
      const info = instances.get(q);
      if (info && !(path === "" && KEPT.includes(method))) {
        const was = LAST.includes(method) ? info.changes.findLastIndex((c) => c.path === path && !c.cut) : method === "amend" ? info.changes.findLastIndex((c) => c.path === path && !c.cut && c.method === "amend" && c.args[0] === args[0]) : -1;
        const step = { path, method, args, ...(cut && { cut: true }), ...(lift && path && { lift }) };
        if (was >= 0 && info.changes[was].method === method) info.changes[was] = method === "set" ? { ...step, args: [{ ...info.changes[was].args[0], ...args[0] }] } : method === "amend" ? { ...step, args: [args[0], { ...info.changes[was].args[1], ...args[1] }] } : step;
        else info.changes.push(step);
      }
      const { up, name, inside } = climb(q);
      if (inside) cut = true;
      else if (up) path = [name, path].filter(Boolean).join(".");
      q = up;
    }
  };
  const inInstance = (p) => { for (let q = p; q; q = q.parent) if (instances.has(q)) return true; return false; };
  const told = (c) => "." + c.method + " on " + (c.path || "the whole part");
  const mapped = (path, map) => {
    for (const [from, to] of Object.entries(map)) if (path === from || path.startsWith(from + ".")) return to === null ? null : to + path.slice(from.length);
    return path;
  };
  const replay = (p, changes, factory) => {
    for (const c of changes) {
      const { path } = c;
      if (c.cut || STUCK.includes(c.method)) throw new Error(told(c) + " was made with other pieces and cannot be repeated on the new part. Apply it after the replacement");
      const hit = K.pieceAt(p, path);
      if (!hit.piece) throw new Error(told(c) + " has nowhere to go: " + factory + " has no " + hit.missing + (hit.in === p ? "" : " in " + hit.in.name) + ". Available: " + hit.names.slice(0, 12).join(", ") + ". Name the counterpart with map: { " + JSON.stringify(c.path) + ": \"…\" } or drop the change with null");
      let on = hit.piece;
      for (let i = 0; i < (c.lift ?? 0) && on.parent?.kind === "group" && on.parent.husk; i++) on = on.parent;
      try { on[c.method](...c.args); } catch (e) { throw new Error(told(c) + ": " + e.message); }
    }
  };
  const carried = (p, info, factory, strict) => {
    const model = K.factoryModel(factory), out = {}, lost = [];
    for (const [k, v] of Object.entries(info?.options ?? {})) {
      if (k === "slots" && model.bindings.length) {
        const ok = Object.entries(v ?? {}).filter(([name, fn]) => { const d = model.bindings.find(([n]) => n === name)?.[1], fits = d && d.type === K.factoryModel(fn)?.provide; if (!fits) lost.push("slot " + name + (d ? " now takes " + d.type : " is gone")); return fits; });
        if (ok.length) out.slots = Object.fromEntries(ok);
      } else if (k === "preset") v === undefined || Object.hasOwn(model.presets, v) ? out.preset = v : lost.push("preset " + v + " is gone");
      else if (model.locked(k)) continue;
      else if (!model.schema[k]) lost.push("parameter " + k + " (" + K.lit(v) + ") is gone");
      else if (!K.accepts(model.schema[k], v) && !(model.schema[k].type === "look" && typeof v === "string")) lost.push("parameter " + k + " no longer accepts " + K.lit(v) + (model.schema[k].min !== undefined || model.schema[k].max !== undefined ? ", range " + (model.schema[k].min ?? "…") + " … " + (model.schema[k].max ?? "…") : ""));
      else out[k] = v;
    }
    if (lost.length && strict) throw new Error(model.id + ": " + lost.join("; ") + ". Parameters: " + Object.keys(model.schema).join(", "));
    if (lost.length) engine.call("__warn", K.say(p) + " replaced by " + model.id + ": " + lost.join("; "));
    return out;
  };
  const dependents = (p) => K.all.filter((q) => { for (let b = q.base; b; b = b.parent) if (b === p) { for (let u = q; u; u = u.parent) if (u === p) return false; return true; } return false; });
  const swap = ({ piece: p, factory, options, map = {} }, undo) => {
    if (p.ids) throw new Error("already built. Replace parts before rendering or build()");
    const info = instances.get(p), from = K.all.length, links = K.links.length, open = K.sealed(p) ? {} : K.openState(p), name = K.factoryModel(factory)?.id ?? "the new part";
    const next = factory(options);
    if (!(next instanceof Piece)) throw new Error(name + " did not return a part");
    K.graft(p, next, { home: info?.home ?? { ...homeOf(p), nudges: 0, how: undefined }, map, undo, from, links });
    const changes = (info?.changes ?? []).map((c) => ({ ...c, path: mapped(c.path, map) })).filter((c) => c.path !== null);
    instances.set(p, { ...instances.get(p), factory, options, changes });
    level(0, p, () => replay(p, changes, name));
    const moved = Object.entries(open).map(([k, v]) => [mapped(k, map), v]).filter(([k]) => k !== null);
    try { if (moved.length) K.openJoints(p, moved); } catch (e) { throw new Error("its open joints cannot be kept. " + e.message + ". Name the counterpart with map: { \"drawer#2\": \"drawer#1\" }, or null to let it close"); }
    K.glance(() => [p, ...dependents(p)].forEach((q) => q.local()));
    return p;
  };
  const all = (jobs) => {
    const tied = jobs.map((j) => j.piece).filter((p) => p.watched && !p.ids);
    return tied.length || K.changing() ? K.transact(tied, () => every(jobs)).result : every(jobs);
  };
  const every = (jobs) => {
    const undo = [], failed = [];
    for (const job of jobs) {
      const label = K.say(job.piece), mark = undo.length, count = K.all.length, links = K.links.length;
      try { swap(job, undo); } catch (e) {
        undo.splice(mark).reverse().forEach((fn) => fn());
        K.all.length = Math.min(K.all.length, count);
        K.links.length = Math.min(K.links.length, links);
        failed.push(e.message.startsWith(label) ? e.message : label + ": " + e.message);
      }
    }
    if (!failed.length) return jobs.map((j) => j.piece);
    undo.reverse().forEach((fn) => fn());
    K.epoch++;
    throw new Error((jobs.length > 1 ? failed.length + " of " + jobs.length + " parts cannot be replaced; none was changed:\n  " + failed.slice(0, 8).join("\n  ") + (failed.length > 8 ? "\n  and " + (failed.length - 8) + " more" : "") : failed[0] + ". Nothing was changed"));
  };
  const factoryIn = (x, who) => {
    if (K.factoryModel(x)) return x;
    throw new Error(who + " expects an imported part such as Knob or Knob.derive({ … }), not Knob(). For new dimensions of the same part use .update({ width: 1.2 })");
  };
  const jobOf = (p, factory, o = {}, strict) => {
    K.options(o, ["map", "with"], "replace");
    return { piece: p, factory, options: { ...carried(p, instances.get(p), factory, strict), ...o.with }, map: o.map };
  };
  const jobFor = (p, options, o = {}) => {
    K.options(o, ["map"], "update");
    const info = instances.get(p);
    if (!info) throw new Error(K.say(p) + " was not made by an imported part, so it has no parameters to update. Use .set for the size of a basic shape");
    if (!K.isPlain(options) || !Object.keys(options).length) throw new Error(K.say(p) + " update expects parameters: .update({ width: 1.2 })");
    if (options.goals !== undefined) {
      const { goals, ...rest } = options;
      options = { ...rest, ...K.factories.get(info.factory).solve(goals, { with: { ...info.options, ...rest }, fixed: Object.keys(rest) }).params };
    }
    return { piece: p, map: o.map, factory: info.factory, options: { ...info.options, ...options, ...(options.slots && { slots: { ...info.options?.slots, ...options.slots } }) } };
  };
  K.follows = (p, next) => {
    const mine = instances.get(p), other = instances.get(next), now = other?.options ?? {}, was = mine?.born ?? {};
    if (!mine || !other) return false;
    const change = Object.fromEntries(Object.entries(now).filter(([k, v]) => k !== "slots" && JSON.stringify(v) !== JSON.stringify(was[k])));
    const model = K.factoryModel(mine.factory), fits = Object.fromEntries(Object.entries(change).filter(([k]) => model.schema[k] && !model.locked(k)));
    if (Object.keys(fits).length) level(0, null, () => all([jobFor(p, fits)]));
    instances.set(p, { ...instances.get(p), born: now });
    return true;
  };
  K.paramsOf = (p) => {
    const info = instances.get(p), part = info && K.factories.get(info.factory);
    return part && Object.fromEntries(Object.entries({ ...part.defaults, ...info.options }).filter(([k]) => part.schema[k] && !K.factoryModel(info.factory).locked(k)));
  };
  K.muted = (fn) => { depth++; try { return fn(); } finally { depth--; } };
  K.noteChange = (p, method, args) => { if (!depth && inInstance(p)) record(p, method, args); };
  Object.assign(Piece.prototype, {
    amend(relation, change) {
      K.revise([{ target: this, relation, change }]);
      return this;
    },
    replace(factory, o) {
      all([jobOf(this, factoryIn(factory, K.say(this) + " replace"), o)]);
      return this;
    },
    update(options, o) {
      all([jobFor(this, options, o)]);
      return this;
    },
    changes() {
      const info = instances.get(this);
      if (!info) throw new Error(K.say(this) + " was not made by an imported part and keeps no record of changes");
      const plain = (v) => (v instanceof Piece ? { piece: K.label(v) ?? v.name } : v instanceof K.Spot ? { at: K.labelOf(v) } : typeof v === "function" ? { part: K.factoryModel(v)?.id ?? "function" } : Array.isArray(v) ? v.map(plain) : v && typeof v === "object" ? (typeof v.mat === "string" ? { look: v.spec ?? v.mat } : Object.fromEntries(Object.entries(v).map(([k, x]) => [k, plain(x)]))) : v);
      return { part: this.unit.id, params: plain(info.options ?? {}), changes: info.changes.map((c) => ({ path: c.path, [c.method]: plain(c.args.length > 1 ? c.args : c.args[0] ?? true) })), opened: K.openState(this) };
    },
  });
  API.upgrade = (list, factory, o) => {
    const parts = K.flat(list);
    if (!parts.length || !parts.every((p) => p instanceof Piece)) throw new Error("upgrade expects placed parts and the new version: upgrade(chests, Chest2)");
    factoryIn(factory, "upgrade");
    all(parts.map((p) => jobOf(p, factory, o, true)));
    return { part: K.factoryModel(factory).id, upgraded: parts.length, changes: parts.reduce((s, p) => s + instances.get(p).changes.length, 0), opened: parts.reduce((s, p) => s + Object.keys(K.openState(p)).length, 0) };
  };
  K.constructors.push(() => {
    const proto = Piece.prototype, { clone, inner } = proto;
    for (const method of [...REPLAY, ...STUCK]) {
      const fn = proto[method];
      if (typeof fn !== "function") continue;
      proto[method] = function (...args) {
        if (depth || !inInstance(this) || method === "state" && !args.length || ["anchor", "socket"].includes(method) && args.length < 2) return fn.apply(this, args);
        depth++;
        try {
          const out = fn.apply(this, args);
          record(this, method, args);
          return out;
        } finally { depth--; }
      };
    }
    proto.clone = function (...args) {
      const c = clone.apply(this, args), info = instances.get(this);
      if (this.phys) c.phys = this.phys;
      if (info) instances.set(c, { ...info, changes: [...info.changes] });
      return c;
    };
    proto.inner = function (name) {
      const hit = this.kind === "group" && typeof name === "string" && /[.#]/.test(name) ? K.pieceAt(this, name).piece : undefined;
      return hit ?? inner.call(this, name);
    };
    Selection.prototype.physics = function (o) { this.forEach((p) => p.physics(o)); return this; };
    for (const k of ["replace", "update"]) Selection.prototype[k] = function (x, o) {
      if (!this.length) throw new Error("No matches for select. ." + k + " has nothing to change");
      all(this.map((p) => (k === "update" ? jobFor(p, x, o) : jobOf(p, factoryIn(x, "replace"), o))));
      return this;
    };
  });
})();
