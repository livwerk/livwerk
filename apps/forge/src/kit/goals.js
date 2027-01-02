"use strict";
(() => {
  const { V, Fr, Piece, Spot } = K;
  const num = (x) => typeof x === "number" && Number.isFinite(x), EPS = 1e-6, WANT = ["min", "max", "equal"];
  const tidy = (x) => +x.toFixed(6);
  const said = (x, unit = "m") => (unit === "m" ? (Math.abs(x) < 1 ? +(x * 1000).toFixed(2) + " mm" : +x.toFixed(4) + " m") : +x.toFixed(4) + (unit ? " " + unit : ""));
  const face = (p, s) => {
    const a = s.find(p);
    if (!s.piece || !s.d || s.turns?.length || Object.keys(s.off ?? {}).length || s.sky || s.end !== undefined) return a;
    const f = s.piece.seen(p), n = V.norm(Fr.dir(f, s.d));
    return V.dot(a.n, n) > 0.9999 ? { n, p: V.add(a.p, V.mul(n, V.dot(f.t, n) + f.s * s.piece.sup(s.d) - V.dot(a.p, n))) } : a;
  };
  const across = (p, a, b) => {
    const [x, y] = [a, b].map((s) => face(p, s)), d = V.sub(y.p, x.p), flat = Math.abs(V.dot(x.n, y.n)) > 0.9;
    return (flat ? Math.abs(V.dot(d, x.n)) : V.len(d)) * p.size;
  };
  Piece.prototype.measure = function (name, a, b) {
    const who = K.say(this) + " measure";
    if (typeof name !== "string" || !name.trim()) throw new Error(who + " expects a name first: .measure(\"inner width\", left.right, right.left)");
    if (a === undefined) {
      const g = this.gauges?.[name];
      if (!g) throw new Error(K.say(this) + " measures nothing called " + name + (this.gauges ? ". Available: " + Object.keys(this.gauges).join(", ") : ". Define it in the part with .measure(\"" + name + "\", faceA, faceB)"));
      const v = typeof g === "number" ? g * this.size : K.glance(() => across(this, ...g));
      return tidy(v);
    }
    if (!num(a) && !(a instanceof Spot && b instanceof Spot)) throw new Error(who + " " + name + " expects two faces such as left.right and right.left, or a number of meters");
    this.gauges = { ...this.gauges, [name]: num(a) ? a : [a, b] };
    return this;
  };
  K.goalCard = (goals, schema, who) => {
    if (goals === undefined) return null;
    if (!goals || !K.record(goals)) throw new Error(who + '.goals expects { innerWidth: { by: "width", note: "clear width of a drawer" } }');
    return Object.fromEntries(Object.entries(goals).map(([name, g]) => {
      const at = who + ".goals." + name, d = typeof g === "string" || Array.isArray(g) ? { by: g } : g;
      if (!d || typeof d !== "object" || d.by === undefined) throw new Error(at + ' needs by: the parameter that changes it, e.g. by: "width"');
      const odd = Object.keys(d).find((k) => !["by", "note", "unit"].includes(k)), by = [].concat(d.by);
      if (odd) throw new Error(at + " does not recognize " + odd + ". Options: by, note, unit");
      for (const k of by) {
        if (!schema[k]) throw new Error(at + ".by names unknown parameter " + k + ". Parameters: " + Object.keys(schema).join(", "));
        if (!["number", "int"].includes(schema[k].type) && !(schema[k].type === "enum" && schema[k].of.every(num))) throw new Error(at + ".by: " + k + " is " + schema[k].type + "; a goal needs a numeric parameter");
      }
      return [name, { by, unit: d.unit ?? "m", ...(d.note && { note: d.note }) }];
    }));
  };
  const wish = (x, at) => {
    const w = num(x) ? { equal: x } : x;
    if (!w || typeof w !== "object" || !Object.keys(w).length || Object.keys(w).some((k) => !WANT.includes(k) || !num(w[k])) || w.equal !== undefined && Object.keys(w).length > 1 || w.min > w.max) throw new Error(at + " expects { min: 0.4 }, { max: 0.6 }, { min, max } or a number");
    return w.equal !== undefined ? { min: w.equal, max: w.equal, exact: true } : { min: w.min ?? -Infinity, max: w.max ?? Infinity };
  };
  const miss = (w, y) => (y < w.min - w.near ? y - w.min : y > w.max + w.near ? y - w.max : 0);
  const spoken = (w, unit) => (w.exact ? said(w.min, unit) : w.min > -Infinity && w.max < Infinity ? said(w.min, unit) + " … " + said(w.max, unit) : w.min > -Infinity ? "at least " + said(w.min, unit) : "at most " + said(w.max, unit));

  const study = (build, names) => {
    const kept = new Map();
    return (params) => {
      const key = JSON.stringify(params);
      if (kept.has(key)) return kept.get(key);
      const from = K.all.length, links = K.links.length;
      let out;
      try {
        const p = build(params);
        out = { at: Object.fromEntries(names.map((n) => [n, p.measure(n)])) };
      } catch (e) { out = { error: e.message }; } finally {
        K.all.length = Math.min(from, K.all.length);
        K.links.length = Math.min(links, K.links.length);
      }
      kept.set(key, out);
      return out;
    };
  };
  const grid = (d) => (d.type === "enum" ? [...d.of].sort((a, b) => a - b) : d.type === "int" && d.min !== undefined && d.max !== undefined ? Array.from({ length: Math.floor((d.max - d.min) / d.step + 1e-9) + 1 }, (_, i) => d.min + i * d.step) : null);
  const onGrid = (values, x0, w, at) => {
    const near = [...values].sort((a, b) => Math.abs(a - x0) - Math.abs(b - x0)), tried = near.map((x) => ({ x, y: at(x) })).filter((t) => t.y !== undefined);
    const good = tried.find((t) => !miss(w, t.y));
    if (good) return { ...good, ok: true };
    const [best, next] = tried.sort((a, b) => Math.abs(miss(w, a.y)) - Math.abs(miss(w, b.y)));
    return best && { ...best, steps: [best, next].filter(Boolean) };
  };
  const edge = (x0, end, at) => {
    if (at(end) !== undefined) return end;
    let [a, b] = [x0, end];
    for (let i = 0; i < 24; i++) { const m = (a + b) / 2; if (at(m) === undefined) b = m; else a = m; }
    return a;
  };
  const onLine = (d, x0, w, at) => {
    const y0 = at(x0);
    if (y0 === undefined) return undefined;
    const ends = [d.min, d.max].map((v, i) => v ?? (x0 ? x0 * (i ? 10 : 0.1) : i ? 10 : 0)).map((e) => edge(x0, e, at)), goal = miss(w, y0) < 0 ? w.min : w.max;
    const tries = ends.map((x) => ({ x, y: at(x) })), far = tries.filter((t) => (t.y - goal) * (y0 - goal) <= 0 || !miss(w, t.y)).sort((a, b) => Math.abs(a.x - x0) - Math.abs(b.x - x0))[0];
    if (!far) return [...tries, { x: x0, y: y0 }].sort((a, b) => Math.abs(miss(w, a.y)) - Math.abs(miss(w, b.y)))[0];
    let a = { x: x0, y: y0 }, b = far;
    for (let i = 0; i < 60 && Math.abs(b.x - a.x) > 1e-9; i++) {
      const slope = b.y - a.y, k = i % 3 === 2 || Math.abs(slope) < 1e-15 ? 0.5 : API.clamp((goal - a.y) / slope, 0, 1), x = a.x + (b.x - a.x) * k, y = at(x);
      if (y === undefined) break;
      if (Math.abs(y - goal) < 1e-9) { a = b = { x, y }; break; }
      if ((y - goal) * (a.y - goal) > 0) a = { x, y }; else b = { x, y };
      if (Math.abs(a.y - goal) < 1e-9) { b = a; break; }
    }
    const step = d.step > 0 ? d.step : 1e-6, base = d.step > 0 ? d.min ?? 0 : 0, raw = (b.x - base) / step;
    for (const n of [Math.round(raw), Math.floor(raw), Math.ceil(raw)]) {
      const x = tidy(API.clamp(base + n * step, d.min ?? -Infinity, d.max ?? Infinity)), y = at(x);
      if (y !== undefined && !miss(w, y)) return { x, y, ok: true };
    }
    return { x: tidy(b.x), y: b.y, ok: !miss(w, b.y) };
  };

  K.solveGoals = ({ id, goals: card, schema, build, from, fixed, locked }, wanted) => {
    if (!card) throw new Error("Part " + id + " declares no goals. Add goals: { innerWidth: { by: \"width\" } } to its card and .measure(\"innerWidth\", faceA, faceB) to the piece it returns");
    if (!wanted || !K.isPlain(wanted) || !Object.keys(wanted).length) throw new Error("Part " + id + " goals expects { " + Object.keys(card)[0] + ": { min: 0.4 } }");
    const list = Object.entries(wanted).map(([name, x]) => {
      if (!card[name]) throw new Error("Part " + id + " has no goal " + name + ". Goals: " + Object.keys(card).join(", "));
      return { name, ...card[name], want: { ...wish(x, "Part " + id + " goal " + name), near: card[name].unit === "m" ? EPS : 1e-3 } };
    });
    const ask = study(build, list.map((g) => g.name)), now = { ...from }, first = ask(now), ends = (d, x) => (d.type === "enum" ? "its only fitting choice" : x >= (d.max ?? Infinity) - 1e-9 ? "its maximum" : x <= (d.min ?? -Infinity) + 1e-9 ? "its minimum" : null);
    if (first.error) throw new Error("Part " + id + " cannot be built before solving: " + first.error);
    const limits = new Map();
    for (let round = 0; round < 6; round++) {
      let moved = false;
      for (const g of list) {
        const why = [];
        for (const k of g.by) {
          const y = ask(now).at[g.name];
          if (!miss(g.want, y)) break;
          const d = schema[k];
          if (fixed.includes(k) || locked(k)) { why.push(k + " is set to " + now[k] + (locked(k) ? " by the slot" : "; leave it out to let the goal choose it")); continue; }
          let broke = "";
          const at = (x) => { const r = ask({ ...now, [k]: x }); if (r.error) broke ||= r.error; return r.at?.[g.name]; }, values = grid(d);
          const got = values ? onGrid(values, now[k], g.want, at) : onLine(d, now[k], g.want, at);
          if (!got) { why.push(k + ": " + broke); continue; }
          if (Math.abs(got.x - now[k]) > 1e-12) { now[k] = got.x; moved = true; }
          if (got.steps) why.push(got.steps.map((s) => k + " " + s.x + " gives " + said(s.y, g.unit)).join(", "));
          else if (!got.ok) why.push(Math.abs(got.y - y) < EPS && Math.abs(got.x - from[k]) < 1e-12 ? k + " does not change it" : k + " = " + got.x + (ends(d, got.x) ? ", " + ends(d, got.x) : broke ? ", further " + broke : ", nearest step"));
        }
        limits.set(g.name, why);
      }
      if (!moved) break;
    }
    const last = ask(now), bad = list.filter((g) => miss(g.want, last.at[g.name]));
    if (bad.length) throw new Error("Part " + id + " cannot reach " + bad.map((g) => {
      const y = last.at[g.name], why = limits.get(g.name);
      return g.name + " " + spoken(g.want, g.unit) + ". Closest: " + said(y, g.unit) + ", " + said(Math.abs(miss(g.want, y)), g.unit) + (miss(g.want, y) < 0 ? " short" : " too much") + (why.length ? ", limited by " + why.join("; ") : ". Another goal pulls " + g.by.join(" and ") + " the other way");
    }).join(". "));
    const params = Object.fromEntries([...new Set(list.flatMap((g) => g.by))].filter((k) => Math.abs(now[k] - from[k]) > 1e-12).map((k) => [k, now[k]]));
    return { params, reached: Object.fromEntries(list.map((g) => [g.name, { was: first.at[g.name], now: last.at[g.name], by: g.by }])) };
  };
})();
