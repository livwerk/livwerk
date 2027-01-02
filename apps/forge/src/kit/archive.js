"use strict";
(() => {
  const { Fr, Piece, Spot, Point } = K;
  const FLAGS = ["afloat", "through", "crew", "hidden", "husk", "slight", "asis", "own", "hung", "tagged", "key", "soft", "phys"];
  const keep = (o, keys) => Object.fromEntries(keys.filter((k) => o[k] !== undefined && o[k] !== false && o[k] !== null).map((k) => [k, o[k]]));
  const tidy = (x) => (typeof x === "number" ? (Number.isFinite(x) ? +x.toPrecision(12) : Number.isNaN(x) ? null : { $far: x > 0 ? 1 : -1 }) : x);
  const recorder = (full) => {
    const ids = new Map(), parts = [], cells = new Map(), list = [], notes = [], wait = [];
    const outer = (p) => (p.parent?.kind === "csg" && p.parent.spec.chain && p.parent.kids[0] === p ? p.parent : p);
    const note = (p, why) => { notes.push({ part: p.name, reason: why }); return undefined; };
    const part = (p) => {
      if (!ids.has(p)) {
        ids.set(p, ids.size);
        wait.push(p);
        if (p.parent) part(outer(p.parent));
      }
      return ids.get(p);
    };
    const cell = (c) => {
      if (cells.has(c)) return cells.get(c);
      const id = cells.size, row = { id, kind: c.kind };
      cells.set(c, id);
      if (c.piece) part(c.piece);
      const refs = enc(c.refs), { ready, step, lay, made, style, tool } = c;
      Object.assign(row, { data: enc(c.data), refs, ...(c.owner && { owner: part(c.owner) }), ...(c.piece && { part: part(c.piece) }) }, enc(keep({ ready, step, lay, made, style, tool }, ["ready", "step", "lay", "made", "style", "tool"])));
      if (c.make) row.lost = "builder";
      list.push(row);
      return id;
    };
    const look = (m) => {
      const s = K.stockOf(m);
      if (s) { const c = s.cut ? s.cut() : s; return { $stock: [c.stock.kind, c.stock.spec, c.how, c.finish] }; }
      const id = typeof m === "string" ? m : m.mat, own = K.selfOf(id);
      return own ? { $look: [own[0], own[1]] } : { $mat: id };
    };
    const words = (dirs) => dirs.map((d) => K.sideWord(d));
    const spot = (x) => {
      const c = K.cellOf(x);
      if (c) return { $at: cell(c), index: x.index, off: x.off3 };
      if (x === API.ground) return { $ground: 1 };
      if (x instanceof K.Socket) return { $socket: part(x.piece), name: x.name };
      if (x instanceof K.Line) return x.sides ? { $edge: part(x.piece), sides: words(x.sides), off: x.off } : x.label === "axis" ? { $axis: part(x.piece), off: x.off } : { $hole: part(x.piece), name: x.label, back: x.back };
      if (x instanceof K.Corner) return { $corner: part(x.piece), sides: words(x.dirs) };
      if (x instanceof K.Middle) return { $mid: part(x.piece) };
      if (x instanceof K.RowPoint) return { $between: [enc(x.a), enc(x.b)], t: x.t };
      if (x instanceof K.ContourPoint) return { $place: [x.p, x.m[1], x.m[2]] };
      if (x instanceof K.Inner) return { $inner: part(x.piece), at: x.at };
      if (x instanceof Point) return { $point: [x.p, x.n], ...(x.piece && { part: part(x.piece) }) };
      return { $face: part(x.piece), d: x.d, ...keep({ off: Object.keys(x.off).length ? x.off : undefined, turns: x.turns.length ? x.turns : undefined, end: x.end, sky: x.sky }, ["off", "turns", "end", "sky"]), ...(x.end === 0 && { end: 0 }) };
    };
    const enc = (x) => {
      if (x === null || ["string", "boolean", "number"].includes(typeof x)) return tidy(x);
      if (x === undefined || typeof x === "symbol") return undefined;
      if (x instanceof Piece) return { $part: part(outer(x)) };
      if (x === API.ground || x instanceof Spot || x instanceof Point) return spot(x);
      if (x instanceof K.Cell) return { $cell: cell(x) };
      if (x instanceof K.Room) return { $room: cell(K.cellOf(x)), name: x.name, attach: K.regionData(x).meta.attach };
      if (x instanceof K.Path) return { $path: cell(K.cellOf(x)) };
      if (K.isContour(x)) return { $contour: x.points };
      if (K.stockOf(x) || typeof x.mat === "string") return look(x);
      if (Array.isArray(x)) return Array.from(x, (v) => enc(v) ?? null);
      if (typeof x === "function" || !K.plainData(x)) return undefined;
      return Object.fromEntries(Object.entries(x).map(([k, v]) => [k, enc(v)]).filter(([, v]) => v !== undefined));
    };
    const rest = (p) => {
      const value = p.game?.rail?.value ?? p.game?.hinge?.value, f = p.local(), g = value ? K.jointFrame(p, f, -value) : f;
      return [g.m, g.t, g.s, g.flip ? 1 : 0].map((x) => (Array.isArray(x) ? x.flat().map(tidy) : x));
    };
    const solid = (c) => {
      if (!full || c.kind !== "mesh" || c.redo && (c.redo[0] !== "mesh.kept" || c.redo[1].sheet && !c.redo[1].sheet.edges)) return {};
      const f = c.ids && !c.redo ? c.world() : undefined, from = c.redo ? { key: c.redo[1].key } : { id: c.ids?.[0] ?? c.spec.id, ...(f && { frame: { m: f.m, t: f.t, s: f.s, flip: f.flip }, stretch: c.stretch }) };
      const got = c.shared && !c.redo ? null : K.tellOff("__feel", { op: "pack", ...from }, K.say(c));
      if (!got?.data) note(c, got ? "has too many triangles to save, so only its box is saved" : "has no mesh to save, so only its box is saved");
      else if (!c.redo && c.opts.mat == null) note(c, "keeps its shape, but not the materials it was imported with");
      return got ? { mesh: got.data ?? undefined, box: got.box } : {};
    };
    const body = (c) => ({ kind: c.kind, spec: enc({ ...c.spec, box: undefined, steps: undefined, chain: undefined }), opts: enc({ ...c.opts, mat: undefined }), ...(c.stretch.some((k) => k !== 1) && { stretch: c.stretch }), ...(c.raw ? { raw: enc(c.raw) } : c.path && !c.raw ? { path: c.path() } : {}), ...(c.redo && { redo: enc(c.redo) }), ...(c.born && { born: { title: c.born.title, args: enc(c.born.args), own: c.born.own } }), ...keep(c, ["own", "asis", "drawn"].filter((k) => typeof c[k] === "boolean")), ...solid(c) });
    const surface = (p, stock = p.stock) => (stock && p.opts.mat != null ? look(stock) : p.opts.mat != null ? look(p.opts.mat) : undefined);
    const record = (p) => {
      const kids = p.kids, at = p.placing, moves = p.nudges.map((n) => n.data), stepped = p.kind === "csg", chain = stepped && p.spec.chain, core = chain ? K.core(p) : p, out = { id: ids.get(p), name: p.name, ...keep(p, FLAGS), ...(p.size !== 1 && { size: p.size }), ...(p.flip && { flip: true }), frame: rest(p), ...(p.parent && { parent: part(outer(p.parent)) }), ...(chain && core.husk && { husk: true }) };
      const cutter = p.parent?.kind === "csg";
      if (at && !cutter && !(p.stood?.how ?? p.how)?.op && !moves.some((m) => m === undefined)) Object.assign(out, { placing: { method: at.method, args: at.args.slice(0, at.args.findLastIndex((x) => x !== undefined) + 1).map(enc) }, ...(moves.length && { moves: enc(moves) }) });
      else if (p.nudges.length && !cutter) note(p, "was nudged by a function, so its position is saved as a fixed frame");
      out.body = p.kind === "group" ? { kind: "group", opts: enc({ ...p.opts, mat: undefined }) } : chain ? body(core) : stepped ? { kind: "csg", opts: enc({ ...p.opts, mat: undefined }) } : body(p);
      const mat = surface(p), inner = chain ? surface(core, core.stock ?? p.stock) : undefined, extents = p.kind === "mesh" ? p.extent : undefined;
      if (mat) out.mat = mat;
      if (inner) out.coreMat = inner;
      if (extents) out.extent = extents;
      if (stepped) out.steps = p.spec.steps.map((s) => enc(s));
      const ids2 = (l) => l.filter((k) => !k.gone).map(part);
      if (kids.length) out.kids = ids2(chain ? kids.slice(1) : kids);
      if (chain && core.kids.length) out.coreKids = ids2(core.kids);
      if (p.game) out.game = enc(p.game);
      if (p.gauges) out.gauges = enc(p.gauges);
      for (const why of K.losses(p)) note(p, why);
      const slots = kids.map((k) => [K.groupSlot(k)?.name, k]).filter(([n, k]) => n && k.parent === p);
      if (slots.length) out.slots = Object.fromEntries(slots.map(([n, k]) => [n, part(k)]));
      if (p.spots) out.spots = Object.fromEntries(Object.entries(p.spots).map(([k, s]) => [k, s instanceof K.Socket ? { $how: enc({ ...s.how, at: s.how.at }) } : enc(s)]));
      const ports = K.portsOf(p);
      if (ports.length) out.ports = ports.map(({ owner, ...x }) => enc(x));
      const rooms = [...K.openingsOf(p)];
      if (rooms.length) out.openings = rooms.map(([name, r]) => [name, cell(K.cellOf(r))]);
      if (p.mated) {
        if (p.mated.rules.some(K.planned)) note(p, "uses stairs, a roof or a route, so its joints are saved as fixed frames");
        else out.mated = p.mated.rules.map(({ kind, ends, joint, name, value, ...more }) => enc({ [kind]: kind === "fix" ? [ends] : ends, ...(name && { name }), ...more, ...(joint ? { value: p.mated.values[name] } : value !== undefined && { value }) }));
      }
      if (p.states || p.clicks) note(p, "has click states, which are not saved");
      if (p.unit) out.unit = { id: p.unit.id, params: enc(p.unit.params), error: p.unit.error, game: enc(p.unit.game) };
      const rulesOf = K.relations(p);
      if (rulesOf.length) out.rules = rulesOf.map(cell);
      const at2 = K.memberOf(p);
      if (at2) out.member = { cell: cell(at2.cell), index: at2.index, count: at2.count };
      parts.push(out);
    };
    return { part, run() { while (wait.length) record(wait.pop()); return { parts: parts.sort((a, b) => a.id - b.id), cells: list.sort((a, b) => a.id - b.id), notes }; }, ids, cells };
  };
  const taken = (full) => K.glance(() => {
    const r = recorder(full), roots = K.roots();
    roots.forEach(r.part);
    return { r, roots, data: r.run() };
  });
  K.snapshot = (full = true) => {
    const { r, roots, data } = taken(full);
    return JSON.parse(JSON.stringify({ format: "livwerk.design", version: 1, tick: K.tick, roots: roots.map((p) => r.ids.get(p)), ...data, notes: [...data.notes, ...K.unsaved()] }));
  };

  const ROLE = { region: "region space bounds inset side slice avoid split cell between extrude", pattern: "ring corners-of grid line moved mirrored projected crossed stations matched", path: "parabola arc polyline centerline border offset rounded stretch reversed", position: "point foot-of" };
  const roleOf = (kind) => Object.keys(ROLE).find((k) => ROLE[k].split(" ").includes(kind)) ?? "relation";
  K.graph = (o = {}) => {
    K.options(o, ["only"], "graph");
    const only = o.only === undefined ? null : [].concat(o.only), roles = ["piece", "region", "pattern", "path", "position", "relation", "joint", "port"];
    if (only?.some((k) => !roles.includes(k))) throw new Error("graph only accepts " + roles.join(", "));
    const { r } = taken(), nodes = [], edges = [], name = new Map(), paths = new Map(K.everyPiece(K.roots()).map(([p, at]) => [p, at.join(".")])), idOf = (x) => (x instanceof K.Cell ? "#" + r.cells.get(x) : name.get(x) ?? "part:" + r.ids.get(x));
    for (const p of r.ids.keys()) name.set(p, paths.get(K.inner(p)[0] ?? p) ?? "part:" + r.ids.get(p));
    K.glance(() => {
      for (const p of r.ids.keys()) {
        const id = name.get(p), c = K.sealed(p) ? p : K.core(p);
        if (nodes.some((n) => n.id === id)) continue;
        nodes.push({ id, kind: "piece", shape: p.kind === "group" ? "group" : c.born?.title ?? c.kind, recipe: p.unit?.id, revision: p.revision ?? 0, editable: K.controls(p) });
        if (p.parent && name.get(p.parent) !== id) edges.push({ from: name.get(p.parent), to: id, kind: "contains" });
        for (const q of K.followed(p)) edges.push({ from: idOf(q), to: id, kind: "places", how: p.placing?.method });
        for (const port of K.portsOf(p)) { nodes.push({ id: id + ":" + port.name, kind: "port", type: port.type }); edges.push({ from: id, to: id + ":" + port.name, kind: "offers" }); }
        for (const [kind, j] of Object.entries(p.game ?? {})) if (kind !== "collide") { nodes.push({ id: id + "/" + kind, kind: "joint", type: kind, range: j.range, value: j.value }); edges.push({ from: id + "/" + kind, to: id, kind: "moves" }); }
        for (const rule of p.mated?.rules ?? []) {
          const ends = rule.ends.map((x) => (x instanceof Piece ? x : x?.piece)).filter(Boolean).map((q) => name.get(q) ?? q.name), jid = id + "/" + (rule.name ?? K.toldRule(rule));
          nodes.push({ id: jid, kind: "joint", type: rule.kind, range: rule.range, value: p.mated.values[rule.name] });
          ends.forEach((e) => edges.push({ from: jid, to: e, kind: "joins" }));
        }
      }
      for (const c of r.cells.keys()) {
        nodes.push({ id: idOf(c), kind: roleOf(c.kind), type: c.law.as ?? c.kind, of: c.owner && name.get(c.owner), data: K.tellCell(c), editable: c.law.fields.length ? K.valuesOf(c.law.fields, c.data) : undefined });
        for (const n of K.nodesOf(c.refs)) edges.push({ from: idOf(n), to: idOf(c), kind: "drives" });
        if (c.piece) edges.push({ from: idOf(c), to: name.get(c.piece), kind: "shapes" });
      }
      for (const p of r.ids.keys()) { const at = K.memberOf(p); if (at) edges.push({ from: idOf(at.cell), to: name.get(p), kind: "member", index: at.index }); }
    });
    const shown = only ? nodes.filter((n) => only.includes(n.kind)) : nodes, ids = new Set(shown.map((n) => n.id));
    return { version: 2, nodes: shown, edges: edges.filter((e) => ids.has(e.from) && ids.has(e.to)) };
  };
  K.frameOf = ([m, t, s, flip]) => ({ ...Fr.ID, m: [m.slice(0, 3), m.slice(3, 6), m.slice(6, 9)], t: [...t], s, flip: !!flip });
})();
