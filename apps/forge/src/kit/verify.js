"use strict";
(() => {
  const { V, Fr, Piece, Spot, Y, relate } = K;
  const SIZES = ["width", "height", "depth"], ENDS = [["left", "right"], ["top", "bottom"], ["front", "back"]];
  const NEAR = 1e-6, TOUCH = 1e-4;
  const restOf = (p) => {
    const value = p.game?.rail?.value ?? p.game?.hinge?.value;
    return value ? K.jointFrame(p, p.local(), -value) : p.local();
  };
  const solid = K.solidOf = (p) => (p.kind === "csg" && p.spec.chain ? K.core(p) : p);
  K.roomChecks = (p, f, size, exact, gap = 0) => {
    const [body, own] = K.bodyIn(p), at = Fr.then(Fr.then(Fr.inv(f), restOf(p)), own), q = solid(body), reach = (d) => V.dot(at.t, d) + at.s * q.sup(Fr.dirBack(at, d)), axes = Fr.ID.m.map((d) => [reach(d), reach(V.mul(d, -1))]);
    if (exact) return axes.flatMap(([a, b], i) => {
      const actual = a + b, shift = (a - b) / 2;
      return [{ what: SIZES[i], expected: size[i], actual, error: Math.abs(actual - size[i]), unit: "m" }, { what: SIZES[i] + " position", expected: 0, actual: shift, error: Math.abs(shift), unit: "m" }];
    });
    const sides = axes.flatMap((l, i) => l.map((far, k) => {
      const side = ENDS[i][k], need = typeof gap === "number" ? gap : gap[side] ?? 0, actual = size[i] / 2 - far;
      return { what: "clearance " + side, expected: need, actual, error: Math.max(0, need - actual), least: true, unit: "m" };
    })), worst = sides.reduce((a, b) => (b.actual - b.expected < a.actual - a.expected ? b : a));
    return [...new Set([worst, ...sides.filter((c) => c.error > NEAR)])];
  };
  K.sizeChecks = (p, size, axes = [0, 1, 2]) => {
    const now = K.core(p).kind === "box" ? V.had(K.core(p).spec.size, K.core(p).stretch) : p.extent;
    return axes.map((i) => ({ what: SIZES[i], expected: size[i], actual: now[i], error: Math.abs(now[i] - size[i]), unit: "m" }));
  };
  const TOUCHES = ["on", "under", "hang", "against", "beside", "connect"];
  const touching = (p) => {
    const kind = p.wiring ? "connect" : p.placement;
    if (!p.base || !TOUCHES.includes(kind)) return null;
    const more = { kind, sources: [p.base] };
    if (p.through) return { ...more, reason: "passes through" };
    if (p.nudges.length) return { ...more, reason: "moved after ." + kind };
    if (p.game?.rail?.value || p.game?.hinge?.value) return { ...more, reason: "opened along its joint" };
    const { gap = 0 } = p.placementData ?? {};
    return { ...more, checks: () => {
      const { distance } = p.distanceTo(p.base), least = Math.max(0, gap), facets = [p, p.base].reduce((s, q) => s + (K.sealed(q) ? 0 : K.slackOf(q)), 0);
      return [{ what: "contact", expected: least, actual: distance, error: Math.max(0, distance - least, least ? least - distance : 0), tolerance: TOUCH + least * 0.02 + facets * 2, unit: "m" }];
    } };
  };
  const shown = (v, unit) => {
    if (typeof v !== "number") return String(v);
    if (unit !== "m") return +v.toPrecision(4) + (unit ? " " + unit : "");
    return Math.abs(v) < 1 ? +(v * 1000).toFixed(3) + " mm" : +v.toFixed(4) + " m";
  };
  const say = (path, relation, c, sources) => path + " · " + relation + ": " + c.what + " should be " + (c.least ? "at least " : c.most ? "at most " : "") + shown(c.expected, c.unit) + ", is " + shown(c.actual, c.unit) + " (off by " + shown(c.error, c.unit) + ")" + (sources.length ? "; follows " + sources.join(", ") : "");
  K.verify = (roots, o = {}) => {
    K.options(o, ["tolerance", "contact", "limit"], "checkDesign");
    const { tolerance = NEAR, contact = true, limit = 200 } = o, issues = [], pending = [], count = { satisfied: 0, violated: 0, unchecked: 0, unresolved: 0 };
    if (!(tolerance >= 0)) throw new Error("checkDesign tolerance must be nonnegative meters");
    K.visitParts(roots, (p, name) => {
      if (K.sealed(p)) return;
      const path = name(p), resolve = (l) => [...new Set(l.filter((q) => q !== p).map((q) => name(K.inner(q)[0] ?? q) ?? q.name))];
      const judge = (relation, sources, checks, from, idle = "nothing to measure at this size") => {
        let list;
        try { list = [].concat(checks()); } catch (e) {
          count.unresolved++;
          return issues.push({ path, relation, kind: relation, status: "unresolved", reason: String(e.message ?? e), sources });
        }
        if (!list.length) return wait(relation, idle, sources);
        const bad = list.filter((c) => !Number.isFinite(c.error) || c.error > Math.max(tolerance, c.tolerance ?? 0));
        count[bad.length ? "violated" : "satisfied"]++;
        const edit = bad.length && from ? K.controlsOf(p).filter((c) => c.cell === from || sources.length && c.cell && !c.cell.piece).map((c) => [c.id, K.valuesOf(c.fields, c.data)]) : [];
        for (const c of bad) issues.push({ path, relation, kind: relation, status: "violated", what: c.what, expected: c.expected, actual: c.actual, error: c.error, tolerance: Math.max(tolerance, c.tolerance ?? 0), unit: c.unit, sources, ...(edit.length && { editable: Object.fromEntries(edit) }), message: say(path, relation, c, sources) });
      };
      const wait = (relation, reason, sources = []) => { count.unchecked++; pending.push({ path, relation, reason, sources }); };
      for (const op of K.relations(p)) {
        const { law } = op, kind = law.as ?? op.kind, sources = resolve(K.sourcesOf(op.refs));
        if (law.measure) judge(op.data.name && kind === "require" ? "require " + op.data.name : kind, sources, () => law.measure(p, op), op);
        else if (!law.plain) wait(kind, "no measurement for this relation", sources);
      }
      const met = touching(p);
      if (met) {
        if (met.reason) wait(met.kind, met.reason, resolve(met.sources));
        else if (!contact) wait(met.kind, "contact checks are off", resolve(met.sources));
        else judge(met.kind, resolve(met.sources), met.checks);
      }
      for (const kind of ["hinge", "rail"]) if (p.game?.[kind]) {
        const { range: [lo, hi], value = API.clamp(0, lo, hi) } = p.game[kind];
        judge(kind, [], () => rangeCheck(value, lo, hi, kind === "rail" ? "m" : "deg"));
      }
      if (p.mated) for (const { rule, checks } of K.mateChecks(p)) judge(rule.name ?? K.toldRule(rule), resolve(rule.ends.flatMap((x) => (x instanceof Piece ? [x] : x?.piece ? [x.piece] : []))), checks, undefined, "only the joint solver checks this rule");
    });
    return { ok: !count.violated && !count.unresolved, checked: count.satisfied + count.violated, ...count, issues: issues.slice(0, limit), pending: pending.slice(0, limit) };
  };
  const rangeCheck = K.rangeCheck = (value, lo, hi, unit) => (value < lo ? { what: "joint value", expected: lo, actual: value, error: lo - value, least: true, unit } : { what: "joint value", expected: hi, actual: value, error: Math.max(0, value - hi), most: true, unit });

  const bound = (what, actual, want, unit) => {
    const [lo, hi] = Array.isArray(want) ? want : [want, want];
    return [...(lo !== undefined && lo !== null ? [{ what, expected: lo, actual, error: Math.max(0, lo - actual), least: lo !== hi, unit }] : []), ...(hi !== undefined && hi !== null && hi !== lo ? [{ what, expected: hi, actual, error: Math.max(0, actual - hi), most: true, unit }] : lo === hi ? [{ what, expected: hi, actual, error: Math.abs(actual - hi), unit }] : [])];
  };
  const axisOf = (p, d) => V.norm(Fr.dir(p.world(), d));
  const CHECKS = {
    clearance: (p, { to, min, max }) => [].concat(to).flatMap((q) => bound("clearance to " + q.name, p.distanceTo(q).distance, [min, max], "m")),
    contact: (p, to) => [].concat(to).map((q) => { const { distance } = p.distanceTo(q); return { what: "contact with " + (q.name ?? "ground"), expected: 0, actual: distance, error: distance, tolerance: TOUCH, unit: "m" }; }),
    size: (p, want) => Object.entries(want).flatMap(([k, v]) => bound(k, K.glance(() => p.extent[SIZES.indexOf(k)]) * K.scaleOf(p), v, "m")),
    level: (p, most) => { const a = API.acosd(API.clamp(V.dot(axisOf(p, Y), Y), -1, 1)), limit = most === true ? 0 : most; return [{ what: "tilt", expected: limit, actual: a, error: Math.max(0, a - limit), most: true, unit: "deg", tolerance: 1e-4 }]; },
    flush: (p, [a, b]) => { const [x, y] = [a, b].map((s) => K.glance(() => s.find(null))), gap = V.dot(V.sub(x.p, y.p), V.norm(y.n)); return [{ what: "flush offset", expected: 0, actual: gap, error: Math.abs(gap), unit: "m" }]; },
    inside: (p, box) => { const r = box instanceof Piece ? API.region(box) : box; return K.glance(() => { const { f, size } = K.roomIn(r, p.parent); return K.roomChecks(p, f, size, false); }); },
    test: (p, fn) => { const r = fn(p); return typeof r === "boolean" ? [{ what: "test", expected: true, actual: r, error: r ? 0 : 1 }] : [{ what: "test", error: Math.abs((r.actual ?? 0) - (r.expected ?? 0)), ...r }]; },
  };
  K.law("require", { measure: (p, { data, refs }) => Object.keys(refs).flatMap((k) => CHECKS[k](p, refs[k])).map((c) => ({ ...c, tolerance: data.tolerance ?? c.tolerance })), tell: (_, { refs }) => K.jsonOf(refs) });
  const needs = [];
  K.requireDesign = (who, spec) => {
    const list = K.flat(typeof who === "string" ? API.scene.get(who) : who), { name, tolerance, ...refs } = spec ?? {};
    if (!list.length || !list.every((p) => p instanceof Piece)) throw new Error("scene.require expects a part, then what must hold: scene.require(drawer, { clearance: { to: side, min: mm(2) } })");
    K.options(refs, Object.keys(CHECKS), "scene.require");
    if (!Object.keys(refs).length) throw new Error("scene.require needs at least one of " + Object.keys(CHECKS).join(", "));
    if (refs.size) for (const k of Object.keys(refs.size)) if (!SIZES.includes(k)) throw new Error("scene.require size accepts width, height and depth");
    if (refs.flush && !(Array.isArray(refs.flush) && refs.flush.length === 2 && refs.flush.every((x) => x instanceof Spot))) throw new Error("scene.require flush expects two faces");
    list.forEach((p) => { relate(p, "require", { name, tolerance }, refs); needs.push(p); });
    return who;
  };
  const join = (a, b) => ({ lo: a.lo.map((v, i) => Math.min(v, b.lo[i])), hi: a.hi.map((v, i) => Math.max(v, b.hi[i])) }), wide = (b) => V.len(V.sub(b.hi, b.lo));
  const swallows = (p, mid) => {
    const [h] = K.castOn(p, [[...V.had(Fr.pointBack(p.world(), mid), p.stretch.map((k) => 1 / k)), 0, -1, 0]]);
    return h && h.n[1] < 0 && K.matsOf(p).map(K.specOf).every((s) => !(s?.clear > 0.05) && (s?.alpha ?? 1) === 1);
  };
  K.outsized = (skip = () => false) => {
    const all = K.roots().flatMap(K.leavesOf), l = all.filter((p) => !skip(p)).map((p) => { const b = K.box(p); return { p, b, size: wide(b) }; }).sort((a, b) => b.size - a.size), rest = [];
    for (let i = l.length - 1; i > 0; i--) rest[i] = rest[i + 1] ? join(rest[i + 1], l[i].b) : l[i].b;
    for (let k = 1; k < l.length && k <= all.length / 2; k++) {
      const r = rest[k], whole = wide(r), big = l.slice(0, k), mid = V.mul(V.add(r.lo, r.hi), 0.5);
      if (!(l[k - 1].size > whole * 12) || !big.every(({ p, b }) => !p.afloat && !p.through && [0, 1, 2].every((i) => b.lo[i] < r.hi[i] && b.hi[i] > r.lo[i]) && swallows(p, mid))) continue;
      const { p, size } = big[0], e = new Error(K.say(p) + " is " + +size.toPrecision(3) + " m across, but the other " + (all.length - k) + " pieces together only " + +whole.toPrecision(3) + " m. Check its numbers, they are in meters");
      throw Object.assign(e, { sited: true, stack: e + p.site.stack.slice(p.site.stack.indexOf("\n")) });
    }
  };
  K.tellNeeds = () => {
    if (!needs.length) return;
    const { issues } = K.verify([...new Set(needs)], { contact: false });
    for (const c of issues) if (c.relation.startsWith("require")) engine.call("__warn", c.message ?? c.path + " · " + c.relation + ": " + c.reason);
  };
})();
