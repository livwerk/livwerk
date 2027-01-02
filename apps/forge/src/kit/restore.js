"use strict";
(() => {
  const { V, Fr, Spot, Point } = K;
  const SHAPES = ["ball", "box", "cylinder", "torus", "lathe", "extrude", "limb"];
  const builder = (data) => {
    const rows = new Map(data.parts.map((p) => [p.id, p])), cellRows = new Map(data.cells.map((c) => [c.id, c])), parts = new Map(), cells = new Map(), notes = [];
    const part = (id) => {
      const p = parts.get(id);
      if (!p) throw new Error("This design refers to a missing part " + id);
      return p;
    };
    const spot = (x) => {
      if ("$at" in x) return new K.Anchor(cell(x.$at), x.index, x.off);
      if ("$ground" in x) return API.ground;
      if ("$socket" in x) return part(x.$socket).socket(x.name);
      if ("$edge" in x) return Object.assign(part(x.$edge).edge(...x.sides), { off: x.off });
      if ("$axis" in x) return Object.assign(part(x.$axis).axis, { off: x.off });
      if ("$hole" in x) { const h = part(x.$hole).hole(x.name); return x.back ? h.far : h; }
      if ("$corner" in x) return part(x.$corner).corner(...x.sides);
      if ("$mid" in x) return part(x.$mid).mid0;
      if ("$between" in x) return new K.RowPoint(...x.$between.map(dec), x.t);
      if ("$place" in x) return new K.ContourPoint(...x.$place);
      if ("$inner" in x) return new K.Inner(part(x.$inner), x.at);
      if ("$point" in x) return x.part === undefined ? new Point(...x.$point) : K.spot({ point: x.$point[0], of: { piece: part(x.part), p: x.$point[0], n: x.$point[1] } });
      if ("$face" in x) return new Spot(part(x.$face), x.d, { off: x.off ?? {}, turns: x.turns ?? [], ...(x.end !== undefined && { end: x.end }), ...(x.sky && { sky: true }) });
    };
    const look = (x) => {
      if (x.$look) return K.surface(x.$look[0], x.$look[1] ?? undefined);
      if (x.$stock) { const [kind, spec, how, finish] = x.$stock; return Object.entries(finish).reduce((c, [k, v]) => c[k](v), Object.assign(API[kind](spec).cut(), { how })); }
      notes.push({ part: "", reason: "material " + x.$mat + " is a photographic asset and was left out" });
      return undefined;
    };
    const dec = (x) => {
      if (x === null || typeof x !== "object") return x;
      if (Array.isArray(x)) return x.map(dec);
      const tag = Object.keys(x)[0];
      if (tag === "$far") return x.$far * Infinity;
      if (tag?.[0] !== "$") return Object.fromEntries(Object.entries(x).map(([k, v]) => [k, dec(v)]));
      if (tag === "$part") return part(x.$part);
      if (tag === "$cell") return cell(x.$cell);
      if (tag === "$room") return K.room(cell(x.$room), { name: x.name, attach: x.attach });
      if (tag === "$path") return Object.freeze(K.bindCell(new K.Path(), cell(x.$path)));
      if (tag === "$contour") return K.contour(x.$contour);
      if (["$look", "$stock", "$mat"].includes(tag)) return look(x);
      return spot(x);
    };
    const cell = (id) => {
      if (cells.has(id)) return cells.get(id);
      const c = cellRows.get(id);
      if (!c) throw new Error("This design refers to a missing relation " + id);
      if (!K.lawOf(c.kind)) throw new Error("This build does not know the relation " + c.kind + ". Update Livwerk");
      const { ready, step, lay, made, style, tool } = c, made2 = new K.Cell(c.kind, dec(c.data), dec(c.refs), { ...(c.owner !== undefined && { owner: part(c.owner) }), ...(c.part !== undefined && { piece: part(c.part) }), ...(ready && { ready }), ...(step !== undefined && { step }), ...(lay && { lay: dec(lay) }), ...(made && { made }), ...(style && { style: dec(style) }), ...(tool && { tool: part(tool.$part) }), ...(c.lost && { lost: true }) });
      cells.set(id, made2);
      return made2;
    };
    const CORNERS = [0, 1, 2, 3, 4, 5, 6, 7].map((k) => [k & 1, k >> 1 & 1, k >> 2]), SIDES = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]].flatMap(([a, b, c, d]) => [a, b, c, a, c, d]);
    const redone = (row, body) => {
      const [make, how] = body.redo ?? [];
      if (body.mesh) {
        const got = K.tellOff("__feel", { op: "unpack", data: body.mesh }, "“" + row.name + "”");
        return { spec: { id: K.fresh("_back"), box: got.box }, redo: ["mesh.kept", { key: got.key, ...(how?.cut !== undefined && { cut: dec(how.cut) }) }, ...(body.redo?.[2] ? [true] : [])] };
      }
      if (body.box) {
        notes.push({ part: row.name, reason: "was saved as a box" });
        return { spec: { id: K.fresh("_back"), box: body.box }, redo: ["mesh.raw", { pos: CORNERS.map((c) => c.map((k, i) => body.box[k][i])), tris: SIDES }] };
      }
      if (make === "mesh.kept" && how.sheet) {
        const { sheet } = how, { thick } = body.opts, got = K.tellOff("__feel", { op: "sheet", sheet, thick, coarse: K.detail > 1 ? K.detail : undefined });
        return { spec: { id: K.fresh("_sheet"), box: got.box }, redo: [make, { ...how, key: got.key }, ...(body.redo[2] ? [true] : [])] };
      }
      return make && make !== "mesh.kept" ? { spec: { ...body.spec, id: K.fresh("_back") }, redo: body.redo } : null;
    };
    const shape = (row) => {
      const { body } = row, opts = dec(body.opts ?? {});
      if (body.kind === "group") return K.make(row.name, "group", {}, opts);
      if (body.kind === "csg") return K.make(row.name, "csg", { steps: [] }, opts);
      const again = body.kind === "mesh" ? redone(row, body) : null;
      if (body.kind === "mesh" && !again || !SHAPES.includes(body.kind) && body.kind !== "mesh") {
        notes.push({ part: row.name, reason: "could not be rebuilt and stands in as a box" });
        return K.make(row.name, "box", { size: (row.extent ?? [0.1, 0.1, 0.1]).map((x) => Math.max(x, 1e-4)) }, {});
      }
      const p = K.make(row.name, body.kind, again?.spec ?? body.spec, opts);
      for (const k of ["own", "asis", "drawn"]) if (body[k]) p[k] = true;
      if (again) Object.assign(p, { redo: again.redo, own: true });
      if (body.stretch) p.stretch = body.stretch;
      if (body.path) { const l = body.path; p.path = () => l; }
      return p;
    };
    const wire = (row) => {
      const p = part(row.id), { body } = row;
      if (body.raw) { const l = body.raw.map(dec); K.pathOf(p, l); }
      if (body.born) p.born = { ...body.born, args: dec(body.born.args) };
    };
    const open = (row) => {
      const p = part(row.id);
      for (const k of ["afloat", "through", "crew", "hidden", "husk", "slight", "hung", "tagged", "key", "soft", "phys"]) if (row[k] !== undefined) p[k] = row[k];
      if (row.size) p.size = row.size;
      if (row.flip) p.flip = true;
      if (row.coreMat) K.wear(p, look(row.coreMat));
      if (row.mat && !row.steps) K.wear(p, look(row.mat));
      if (row.game) p.game = dec(row.game);
      if (row.gauges) p.gauges = dec(row.gauges);
    };
    const carve = (row) => {
      const p = part(row.id), tools = (row.kids ?? []).map(part), steps = dec(row.steps);
      if (row.body.kind !== "csg") K.hold(p);
      for (const t of tools) { t.parent = p; p.kids.push(t); }
      p.spec = { ...p.spec, steps };
      if (row.mat) K.wear(p, look(row.mat));
      K.touch(p);
    };
    const fixed = (row) => {
      const p = part(row.id), f = K.frameOf(row.frame);
      Object.assign(p, { how: () => f, rest: f.s, nudges: [] });
      if ((row.rules ?? []).some((id) => ["span", "support"].includes(cellRows.get(id).kind) && cellRows.get(id).data.section)) K.longBoxes.add(p);
    };
    const place = (row) => {
      const p = part(row.id), f = K.frameOf(row.frame), still = () => { p.how = () => f; p.rest = f.s; p.nudges = []; };
      if (!row.placing || row.mated) return;
      const was = p.placement, { method, args } = row.placing;
      if (method === "connect") return still(), void notes.push({ part: p.name, reason: "its connection is saved as a fixed position" });
      try {
        const to = args.map(dec);
        p.how = null;
        p.rest = undefined;
        p[method](...to);
        for (const m of dec(row.moves ?? [])) m.shift ? p.shift(m.shift) : p.nudges.push((g) => ({ ...g, m: g.m.map((v) => V.turn(v, K.Y, m.spin)) }));
        return () => {
          const g = K.glance(() => { const now = p.local(), v = p.game?.rail?.value ?? p.game?.hinge?.value; return v ? K.jointFrame(p, now, -v) : now; });
          if (V.len(V.sub(g.t, f.t)) > 1e-5 || g.m.some((c, i) => V.len(V.sub(c, f.m[i])) > 1e-6)) { still(); notes.push({ part: p.name, reason: "its ." + method + " position could not be repeated exactly and is fixed in place" }); }
        };
      } catch (e) {
        still();
        p.placement = was;
        notes.push({ part: p.name, reason: "its position is fixed: " + e.message });
      }
    };
    const relate = (row) => {
      const p = part(row.id), ops = (row.rules ?? []).map(cell).filter((op) => op.kind !== "port");
      K.adoptRules(p, ops);
      for (const op of ops) {
        if (op.kind === "span" || op.kind === "support") if (op.data.section) K.longBoxes.add(p).add(K.core(p));
        if (op.law.pose && !(op.kind === "frame" && op.data.size) && !(op.kind === "reflection" && !op.refs.of)) p.how = Object.assign((me, rough) => op.law.pose(me, rough, op), { op });
        if (["frame", "layout", "shell"].includes(op.kind)) K.openSpaces(p, op);
        if (op.tool) { const { tool } = op; tool.how = (me) => Fr.then(p.seen(me.parent ?? null), op.lay); }
      }
      if (ops.some((op) => op.kind === "frame")) Object.defineProperty(p, "walls", { configurable: true, value: Object.freeze(Object.fromEntries(p.kids.flatMap((k) => { const w = K.relations(k).find((op) => op.kind === "wall") ?? (rows.get(idOf(k))?.rules ?? []).map(cell).find((op) => op.kind === "wall"); return w ? [[w.data.side, k]] : []; }))) });
    };
    const idOf = (p) => [...parts].find(([, q]) => q === p)?.[0];
    const finish = (row) => {
      const p = part(row.id);
      for (const [name, s] of Object.entries(row.spots ?? {})) {
        if (s.$how) { const { at, way, ...more } = dec(s.$how); p.socket(name, { ...more, at, ...(way && { facing: way }) }); } else if (s.$inner !== undefined) K.hooks(p, { [name]: s.at });
        else K.hooks(p, { [name]: dec(s) });
      }
      for (const { name, ...x } of row.ports ?? []) p.port(name, dec(x));
      for (const [name, id] of row.openings ?? []) K.keepOpening(p, name, K.room(cell(id), { name }));
      if (row.member) K.joinPattern(p, { cell: cell(row.member.cell), index: row.member.index, count: row.member.count });
    };
    return { notes, parts, run() {
      const order = [...data.parts].sort((a, b) => a.id - b.id), from = K.all.length;
      for (const row of order) parts.set(row.id, shape(row));
      for (const row of order) if (row.body.kind === "group") {
        const p = part(row.id), slots = row.slots && Object.fromEntries(Object.entries(row.slots).map(([k, id]) => [k, part(id)]));
        p.adopt((row.coreKids ?? row.kids ?? []).map(part), "restore");
        if (slots) K.slotGroup(p, slots);
      }
      order.forEach(wire);
      order.forEach(open);
      order.forEach(fixed);
      const checks = order.map(place);
      order.forEach(finish);
      for (const row of order) if (row.steps) carve(row);
      order.forEach(relate);
      for (const row of order) if (row.mated) K.assembleOn(part(row.id), row.mated.map(dec));
      K.tick++;
      K.epoch++;
      checks.forEach((check) => check?.());
      K.all.slice(from).forEach((p) => { p.fixed = null; });
      return data.roots.map(part);
    } };
  };
  const valid = (data) => {
    if (data?.format !== "livwerk.design" || data.version !== 1 || !Array.isArray(data.parts) || !Array.isArray(data.cells) || !Array.isArray(data.roots)) throw new Error("Expected a design saved by scene.snapshot()");
    return data;
  };
  K.restore = (saved) => {
    const from = K.all.length, links = K.links.length, job = builder(valid(saved));
    try {
      const roots = job.run();
      return { roots, parts: Object.fromEntries(K.everyPiece(roots).map(([p, at]) => [at.join("."), p])), notes: [...saved.notes, ...job.notes] };
    } catch (e) {
      K.all.length = from;
      K.links.length = links;
      throw e;
    }
  };
  const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
  K.syncDesign = (saved) => {
    valid(saved);
    const now = K.snapshot(false), pathsOf = (d) => { const rows = new Map(d.parts.map((p) => [p.id, p])), at = new Map(); const walk = (list, head) => { const count = new Map(); list.forEach((id) => { const { name } = rows.get(id); count.set(name, (count.get(name) ?? 0) + 1); }); const nth = new Map(); for (const id of list) { const row = rows.get(id), k = (nth.get(row.name) ?? 0) + 1; nth.set(row.name, k); const path = head + row.name + (row.key !== undefined ? "#" + row.key : count.get(row.name) > 1 ? "#" + k : ""); at.set(path, row); if (row.kids) walk(row.kids, path + "."); } }; walk(d.roots, ""); return at; };
    const [old, mine] = [saved, now].map(pathsOf), cellOf = (d) => new Map(d.cells.map((c) => [c.id, c])), [oldCells, newCells] = [saved, now].map(cellOf), live = new Map(K.everyPiece(K.roots()).map(([p, at]) => [at.join("."), p])), edits = [], missing = [];
    for (const [path, row] of old) {
      const here = mine.get(path), p = live.get(path);
      if (!here || !p) { missing.push(path); continue; }
      (row.rules ?? []).forEach((id, i) => {
        const a = oldCells.get(id), b = newCells.get(here.rules?.[i]), op = K.relations(p)[i];
        if (!a || !b || a.kind !== b.kind || !op) return missing.push(path + " " + (a?.kind ?? "relation"));
        const change = Object.fromEntries(op.law.fields.filter((k) => !same(a.data[k], b.data[k]) && a.data[k] !== undefined).map((k) => [k, a.data[k]]));
        if (Object.keys(change).length) edits.push({ cell: op, change });
      });
    }
    if (!edits.length) return { updated: [], missing };
    const { updated } = K.transact(edits.map((e) => e.cell), () => edits.forEach((e) => K.amend(e.cell, e.change))), names = new Set(updated);
    return { updated: [...live].filter(([, p]) => names.has(p)).map(([path]) => path), missing };
  };
})();
