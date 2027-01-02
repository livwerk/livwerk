"use strict";
(() => {
  const { V, Fr, Piece, Spot, WORDS, relate } = K;
  const SHAPE = ["kind", "spec", "path", "raw", "pinned", "resetPath", "born", "redo", "own", "asis", "drawn"];
  const PUT = ["gap", "sink", "spin", "left", "right", "up", "down", "front", "back", "u", "v", "depth", "follow"];
  const plain = (x) => x !== null && typeof x === "object" && !Array.isArray(x) && !(x instanceof Piece) && !(x instanceof Spot) && K.plainData(x);
  const forget = (q) => {
    const i = K.all.lastIndexOf(q);
    if (i >= 0) K.all.splice(i, 1);
  };
  const wear = (c, q, keys) => {
    const was = c.spec;
    for (const k of SHAPE) c[k] = q[k];
    c.opts = { ...c.opts, ...Object.fromEntries(keys.filter((k) => k in q.opts).map((k) => [k, q.opts[k]])) };
    if (q.raw) K.pathOf(c, q.raw);
    return was;
  };
  K.reshape = (p, patch) => {
    const c = K.core(p), b = c.born;
    if (!b) throw new Error(K.say(p) + " has no editable dimensions");
    const key = K.first[b.title], [x, more] = b.args, { [key]: main, ...rest } = patch;
    const q = API[b.title](c.name, ...(key ? [main ?? x, { ...more, ...rest }] : [{ ...x, ...patch }])), was = wear(c, q, Object.keys(patch));
    forget(q);
    for (let g = p.stood; g; g = g.stood) if (g.spec === was) Object.assign(g, { spec: c.spec, born: c.born, kind: c.kind });
    K.touch(p);
    return p;
  };

  const usable = (cell) => cell.law.fields.filter((k) => !(cell.data.section && (k === "radius" || k === "top")) && !(cell.data.radius && k === "section") && !(k === "thick" && cell.kind === "fit" && cell.data.thick === undefined) && !(k === "size" && cell.data.size === undefined) && !(["height", "depth", "gap"].includes(k) && cell.kind === "frame" && cell.data.size));
  const tiedBy = (p) => K.relations(p).flatMap((op) => (typeof op.law.tied === "function" ? op.law.tied(op) : op.law.tied ?? []));
  const sizesOf = (p) => {
    const b = p.kind === "group" ? null : K.core(p).born;
    if (!b || b.title === "solid" || p.kind === "mesh" && !p.redo) return null;
    const key = K.first[b.title], all = key ? { [key]: b.args[0], ...b.args[1] } : { ...b.args[0] }, tied = tiedBy(p), mapped = K.relations(p).flatMap((op) => op.law.sizes ?? []);
    const data = Object.fromEntries(Object.entries(all).filter(([k, v]) => !["mat", "key", "tags", "path"].includes(k) && !tied.includes(k) && !mapped.includes(k) && (typeof v === "number" || Array.isArray(v) && v.length <= 4 && v.every(Number.isFinite))));
    return Object.keys(data).length ? data : null;
  };
  const controls = (p) => {
    const part = K.paramsOf(p), own = part && [{ id: "part", kind: "part", fields: Object.keys(part), data: part, change: (patch) => p.update(patch) }];
    if (K.sealed(p)) return own ?? [];
    const out = own ?? [], add = (id, kind, fields, data, change, cell) => { let n = id; for (let i = 2; out.some((c) => c.id === n); i++) n = id + "#" + i; if (fields.length) out.push({ id: n, kind, fields, data, change, cell }); };
    const cells = [...K.relations(p), ...K.originsOf(p).cells];
    for (const c of cells) add(c.law.as ?? c.kind, c.law.as ?? c.kind, usable(c), c.data, (patch) => amend(c, patch), c);
    const at = p.placing;
    if (at) {
      const [x, o = {}] = at.args, point = Array.isArray(x);
      add(at.method, at.method, [...(point ? ["at"] : []), ...PUT], { ...(point && { at: x }), ...o }, (patch) => {
        const { at: to, ...more } = patch;
        p.fixed = null;
        p[at.method](to ?? x, { ...o, ...more });
      });
    }
    for (const kind of ["hinge", "rail"]) if (p.game?.[kind]) {
      const j = p.game[kind];
      add(kind, kind, ["value", "range"], { value: j.value ?? 0, range: j.range }, (patch) => { p[kind](j.side, patch.range ?? j.range, { value: patch.value ?? j.value ?? 0 }); });
    }
    for (const r of p.mated?.rules ?? []) {
      if (r.joint) add(r.name, r.kind, ["value"], { value: p.mated.values[r.name] }, ({ value }) => { p.pose({ [r.name]: value }); });
      else if (r.value !== undefined || r.gap !== undefined) add(r.name ?? r.kind, r.kind, ["value", "gap"].filter((k) => r[k] !== undefined), r, (patch) => { Object.assign(r, patch); K.touch(p); });
    }
    const size = sizesOf(p);
    if (size) add("shape", "shape", Object.keys(size), size, (patch) => K.reshape(p, patch));
    return out;
  };
  K.controlsOf = controls;
  const values = K.valuesOf = (fields, data) => Object.fromEntries(fields.filter((k) => data[k] !== undefined || !PUT.includes(k) || k === "gap" || k === "spin").map((k) => [k, K.jsonOf({ v: data[k] }).v ?? null]));
  K.controls = (p) => Object.fromEntries(controls(p).map(({ id, fields, data }) => [id, values(fields, data)]));
  const amend = (cell, patch, seen = new Set()) => {
    if (seen.has(cell)) return;
    seen.add(cell);
    K.enlist([cell]);
    cell.data = cell.law.merge ? cell.law.merge(cell.data, patch) : { ...cell.data, ...patch };
    for (const [next, more] of cell.law.spread?.(cell, patch) ?? []) amend(K.cellOf(next), more, seen);
  };
  K.amend = amend;
  const allowed = (who, fields, fixed, change) => {
    if (!plain(change) || !Object.keys(change).length) throw new Error(who + ": change must name at least one field: " + fields.join(", "));
    for (const [k, v] of Object.entries(change)) {
      if (fixed?.[k]) throw new Error(who + ": " + k + " sets " + fixed[k] + " and adds or removes parts. Change it in the script and run again");
      if (!fields.includes(k)) throw new Error(who + " does not recognize " + k + ". Editable: " + fields.join(", "));
      if (typeof v === "number" && !Number.isFinite(v)) throw new Error(who + ": " + k + " must be finite");
    }
  };
  const checked = (cell, change) => {
    const { law, data } = cell;
    allowed(law.as ?? cell.kind, usable(cell), law.fixed, change);
    if (change.tracks && (!Array.isArray(change.tracks) || change.tracks.length !== data.tracks?.length)) throw new Error("split: tracks must keep " + (data.tracks?.length ?? "its count of") + " cells. Change the number of cells in the script");
  };
  const names = () => new Map(K.everyPiece(K.roots()).map(([p, path]) => [p, path.join(".")]));
  const report = (updated) => {
    const paths = names();
    const changed = new Set(updated);
    return { updated: [...paths].filter(([p]) => changed.has(p)).map(([, path]) => path), revision: K.tick };
  };
  const driver = (cell) => {
    while (cell && !cell.law.fields.length && (cell.refs.from ?? cell.refs.host ?? cell.refs.region)) cell = K.cellOf(cell.refs.from ?? cell.refs.host ?? cell.refs.region);
    return cell;
  };
  K.reviseCell = (part, change) => {
    const cell = driver(part);
    checked(cell, change);
    return report(K.transact([cell], () => amend(cell, change)).updated);
  };
  const choose = (edit) => {
    K.options(edit, ["path", "target", "relation", "change", "revision"], "revise");
    const { target, relation, change, revision } = edit, p = target ?? K.locate(edit.path, true);
    if (!(p instanceof Piece)) {
      const cell = driver(K.cellOf(p instanceof K.Pattern ? p[0] : p));
      if (!cell) throw new Error("revise requires path, or target: a part, region, pattern or path");
      checked(cell, change);
      return { start: cell, run: () => amend(cell, change) };
    }
    if (revision !== undefined && revision !== (p.revision ?? 0)) throw new Error("Stale design revision for " + K.say(p) + ": now " + (p.revision ?? 0) + ", edit was made for " + revision);
    const all = controls(p), keys = Object.keys(change ?? {});
    const exact = all.filter((c) => c.id === relation), got = relation ? (exact.length ? exact : all.filter((c) => c.kind === relation || c.data.name === relation)) : all.filter((c) => keys.length && keys.every((k) => c.fields.includes(k)));
    const told = all.map((c) => c.id + "(" + c.fields.slice(0, 6).join(", ") + ")").join(", ");
    if (!got.length) throw new Error(K.say(p) + (relation ? " has no relation " + relation : " has no relation with " + (keys.join(", ") || "that change")) + ". Editable: " + (told || "nothing; change the script"));
    if (got.length > 1 && !relation) throw new Error(K.say(p) + ": " + keys.join(", ") + " fits several relations. Add relation: " + got.map((c) => JSON.stringify(c.id)).join(" or "));
    const [c] = got;
    if (c.cell) checked(c.cell, change);
    else allowed(K.say(p) + " " + c.id, c.fields, undefined, change);
    return { start: c.cell ?? p, run: () => c.change(change), piece: p, relation: c.id };
  };
  K.revise = (edits) => {
    const list = [].concat(edits), jobs = list.map(choose);
    if (!jobs.length) throw new Error("revise expects design edits: { path, relation, change }");
    const done = report(K.muted(() => K.transact(jobs.map((j) => j.start), () => jobs.forEach((j) => j.run()))).updated);
    jobs.forEach((j, i) => { if (j.piece && j.relation !== "part") K.noteChange(j.piece, "amend", [j.relation, list[i].change]); });
    return done;
  };
  const direct = K.editScene;
  K.editScene = (edits) => {
    if (!Array.isArray(edits) || !edits.some((e) => e?.change)) return direct(edits);
    if (edits.some((e) => !e?.change)) throw new Error("Use separate lists for design edits (change) and geometry edits (set, shift, color)");
    K.revise(edits);
    engine.call("__unit", { op: "edited", edits: edits.map(({ path, relation, change }) => ({ path, relation, fields: Object.keys(change) })) });
  };

  const swap = (x, map) => {
    if (x instanceof Piece) return map.get(x) ?? x;
    if (x instanceof Spot && x.piece && map.has(x.piece) && !K.cellOf(x)) return Object.assign(Object.create(Object.getPrototypeOf(x)), x, { piece: map.get(x.piece) });
    if (Array.isArray(x) && !(x instanceof K.Pattern)) return x.map((y) => swap(y, map));
    return plain(x) ? Object.fromEntries(Object.entries(x).map(([k, v]) => [k, swap(v, map)])) : x;
  };
  const differs = (p) => { throw new Error(K.say(p) + " changes its parts at this size, so it cannot be resized in place. Change the value in the script and run again"); };
  const inner = (p, top) => (top ? K.relations(p).filter((op) => !op.data.fills) : K.relations(p));
  const pairUp = (a, b, map, parts, top) => {
    if (K.instanceOf(a) && K.instanceOf(b)) return parts.push([a, b]);
    if (a.kind !== b.kind || !top && a.name !== b.name || a.kids.length !== b.kids.length || inner(a, top).length !== K.relations(b).length) differs(a);
    map.set(b, a);
    a.kids.forEach((k, i) => pairUp(k, b.kids[i], map, parts));
  };
  const cellPairs = (a, b, out = new Map()) => {
    const from = [...K.nodesOf(a)], to = [...K.nodesOf(b)];
    from.forEach((x, i) => {
      const y = to[i];
      if (!(x instanceof K.Cell) || !(y instanceof K.Cell) || x === y || out.has(x)) return;
      if (x.kind !== y.kind) throw new Error("This callback builds different relations at the new size. Run the script again");
      out.set(x, y);
      cellPairs(x.refs, y.refs, out);
    });
    return out;
  };
  const reconcile = (p, q) => {
    const map = new Map(), cells = new Map(), parts = [];
    pairUp(p, q, map, parts, true);
    for (const [a, b] of parts) map.set(b, a);
    for (const [fresh, old] of map) if (!parts.some(([, b]) => b === fresh)) {
      const ops = inner(old, old === p), next = K.relations(fresh);
      ops.forEach((op, i) => { cells.set(op, next[i]); cellPairs(op.refs, next[i].refs, cells); });
      if (old.placing && fresh.placing) cellPairs(old.placing.args[0], fresh.placing.args[0], cells);
    }
    K.enlist([...cells.keys(), ...map.values()]);
    for (const [old, fresh] of cells) old.data = fresh.data;
    for (const [old, fresh] of parts) {
      K.follows(old, fresh);
      if (fresh.placing) { const { method, args } = fresh.placing; old[method](...args.map((x) => swap(x, map))); }
      else if (fresh.how) old.how = fresh.how;
      forget(fresh);
      fresh.gone = fresh.hidden = true;
    }
    const open = K.jointsIn(p).filter((j) => !j.joint && !j.driven && !j.endless).map((j) => [j.piece, j.kind, j.open]);
    for (const [fresh, old] of map) for (const kind of ["hinge", "rail"]) if (fresh.game?.[kind] && old.game?.[kind]) old.game = { ...old.game, [kind]: { ...old.game[kind], range: fresh.game[kind].range } };
    const now = K.jointsIn(p);
    for (const [q, kind, share] of open) q.game = { ...q.game, [kind]: { ...q.game[kind], value: K.openValue(now.find((j) => j.piece === q && j.kind === kind), share) } };
    const tools = new Set([...map.values()].flatMap((old) => K.relations(old).map((op) => op.tool)));
    for (const [fresh, old] of map) if (!fresh.gone) {
      if (tools.has(old)) { forget(fresh); fresh.gone = fresh.hidden = true; continue; }
      if (old.kind !== "group" && old.kind !== "csg" && !K.relations(old).some((op) => op.law.apply)) { wear(old, fresh, Object.keys(fresh.opts).filter((k) => k !== "mat")); K.touch(old); }
      if (old !== p && old.placing && fresh.placing) { const { method, args } = fresh.placing; old[method](...args.map((x) => swap(x, map))); }
      else if (old !== p && fresh.how && !fresh.placing && !K.relations(old).some((op) => op.law.pose)) old.how = fresh.how;
      forget(fresh);
      for (const n of K.nodesOf(K.relations(fresh).map((op) => op.refs))) if (n instanceof K.Cell) n.off = true;
      K.relations(fresh).forEach((op) => { op.off = true; });
      fresh.gone = fresh.hidden = true;
    }
  };
  K.refill = (p, op, words) => {
    const own = K.sizeable(p), size = [words.width, words.height, words.depth];
    if (own) return own.data.size.every((x, i) => Math.abs(x - size[i]) < 1e-12) ? undefined : amend(own, { size });
    if (!op.make) throw new Error(K.say(p) + " was restored without the function that built it, so it cannot be resized. Edit it in the original script");
    const from = K.all.length, q = op.make(words);
    if (!(q instanceof Piece)) throw new Error("fit expects a part. If using a function, return the part");
    reconcile(p, q);
    for (const x of K.all.slice(from)) if (!x.parent && !x.gone) x.hidden = x.gone = true;
  };
  const inside = (p) => (K.sealed(p) ? [p] : [p, ...p.kids.flatMap(inside)]);
  K.lawOf("fit").also = (op) => (op.data.fills ? inside(op.piece).flatMap((q) => [q, ...K.relations(q)]).filter((x) => x !== op) : []);

  const copyShape = (c, p) => {
    const q = p.clone(), i = K.all.lastIndexOf(q);
    K.all.splice(i, 1);
    for (const k of [...SHAPE, "stretch", "opts", "soft"]) c[k] = q[k];
    c.kids.forEach((k) => { k.gone = k.hidden = true; });
    c.kids.splice(0, c.kids.length, ...q.kids);
    c.kids.forEach((k) => { k.parent = c; });
    K.touch(c);
  };
  const reflect = (f, across) => {
    const d = WORDS[across], r = (v) => V.sub(v, V.mul(d, 2 * V.dot(v, d)));
    return { m: [V.mul(r(f.m[0]), -1), r(f.m[1]), r(f.m[2])], t: r(f.t), s: f.s, flip: !f.flip };
  };
  const same = { apply: (c, op) => { if (op.ready) copyShape(c, K.sourcesOf(op.refs)[0]); op.ready = true; } };
  K.law("instance", { ...same, plain: true });
  K.law("reflection", { ...same, pose: (me, rough, { data, refs }) => reflect(refs.of.seen(me.parent), data.across), measure: (p, { data, refs }) => {
    const a = p.local(), b = reflect(refs.of.seen(p.parent), data.across), error = V.len(V.sub(a.t, b.t));
    return [{ what: "symmetry", expected: 0, actual: error, error, unit: "m" }];
  } });
  K.reflected = (p, across) => {
    const c = p.clone(p.name);
    K.adoptRules(c, []);
    Object.assign(c, { how: null, nudges: [], flip: false, placing: undefined });
    relate(c, "reflection", { across }, { of: p });
    return c;
  };
  K.law("follow", {
    fields: ["count"],
    tied: ["path"],
    solve: ({ count }, { path }, { space }) => {
      const v = K.pathIn(path, space);
      return { closed: v.closed, points: count && v.at ? Array.from({ length: count }, (_, i) => v.at(i / (count - 1))) : v.points };
    },
    apply: (p, op) => { if (op.ready) K.reshape(p, { path: op.value.points }); op.ready = true; },
    tell: ({ points, closed }) => ({ points: points.length, closed }),
    measure: (p, { value: { points, closed } }) => {
      const c = K.core(p), f = p.local(), l = (c.redo?.[1].path ?? c.path()).map((q) => Fr.point(f, q)), ends = closed ? [0] : [0, -1], error = Math.max(...ends.map((i) => V.len(V.sub(l.at(i), points.at(i)))));
      return [{ what: "path", expected: 0, actual: error, error, unit: "m" }];
    },
  });
  K.runAlong = (name, { section, radius, top, ...style }, path, o = {}) => {
    if (!section) return API.tube(name, { ...style, radius, path, ...o });
    const [w, h] = section;
    return API.sweep(name, { ...style, path, profile: [[-w / 2, -h / 2], [w / 2, -h / 2], [w / 2, h / 2], [-w / 2, h / 2]], ...o });
  };
  K.constructors.push(() => {
    const proto = Piece.prototype, { set, instance } = proto;
    proto.set = function (o) {
      const tied = tiedBy(this), bad = Object.keys(o).find((k) => tied.includes(k)), ops = K.relations(this).filter((op) => op.law.sizes);
      if (bad) throw new Error(K.say(this) + ": " + bad + " follows from its " + K.relations(this).map((op) => op.law.as ?? op.kind).join(", ") + " relation. Change that relation with scene.revise, or the parts it depends on");
      const op = ops.find((x) => Object.keys(o).some((k) => x.law.sizes?.includes(k)));
      if (!op) return set.call(this, o);
      const mine = Object.fromEntries(Object.entries(o).filter(([k]) => op.law.sizes.includes(k))), rest = Object.fromEntries(Object.entries(o).filter(([k]) => !op.law.sizes.includes(k)));
      K.transact([op], () => { amend(op, op.law.take?.(mine) ?? mine); if (Object.keys(rest).length) set.call(this, rest); });
      return this;
    };
    proto.instance = function (name, o) {
      const c = instance.call(this, name, o);
      relate(c, "instance", {}, { of: this });
      return c;
    };
    for (const title of ["tube", "limb", "ribbon", "sweep"]) {
      const make = API[title], { define } = make;
      const fn = API[title] = (...args) => {
        const head = typeof args[0] === "string" ? [args[0]] : [], [x, more] = args.slice(head.length), o = x instanceof K.Path ? { path: x, ...more } : x;
        if (!(o?.path instanceof K.Path)) return make(...args);
        const { path, ...style } = o, v = K.glance(() => K.pathIn(path, null)), ring = v.closed && (title === "sweep" || style.section) ? { loop: true } : {};
        const p = make(...head, { ...style, ...ring, path: v.closed && !ring.loop ? [...v.points, v.points[0]] : v.points, ...(v.smooth || title === "sweep" ? {} : { curve: false }) });
        relate(p, "follow", {}, { path });
        return p;
      };
      if (define) Object.defineProperty(fn, "define", { value: define });
    }
    API.strip = (...args) => {
      const [name, { section, ...style }] = K.specArgs(args, "strip");
      K.dims(section, 2, "strip section");
      return K.markRecipe(Object.freeze({ along: (path, o) => K.runAlong(name, { section, ...style }, path, o) }), { make: API.strip, title: "strip", defaults: { section, ...style } });
    };
  });
})();
