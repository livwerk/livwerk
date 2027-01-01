"use strict";
(() => {
  const { V, Fr, X, Y, WORDS, Piece, Spot, Line } = K;
  const neg = (v) => V.mul(v, -1), cm = (v) => +(v * 100).toFixed(1) + " cm", m2 = (v) => +v.toFixed(2) + " m";
  const WOOD = { color: "#a67c4f", rough: 0.55 }, WALL = { color: "#e6dfd2", rough: 0.85 }, IRON = { color: "#8f979c", metal: 0.9, rough: 0.4 };
  const lie = (p, at = [0, 0, 0], m) => Object.assign(p, { how: (_, f) => ({ ...f, t: at, ...(m && { m }) }) });
  const CLEAR = 0.9, TALL = 2, GAP = 0.06;

  const flight = (n, { riser: h, tread: g, width: w, guard, body, top }) => {
    const rise = n * h, t = 0.035, nose = 0.02, thick = 0.13, slope = h / g, low = rise - h - t, drop = low - thick * Math.sqrt(1 + slope * slope), saw = [];
    if (n < 2) return [];
    for (let i = 0; i < n - 1; i++) saw.push([i * g, low - i * h], [(i + 1) * g, low - i * h]);
    const foot = drop / slope, end = (n - 1) * g, line = [...saw, [end, 0], ...(foot > 0 ? [[Math.min(foot, end), 0], [0, drop]] : [[0, 0]])];
    const parts = [lie(API.plate("梯段", line, { depth: w, round: 0 }).look(body)), ...Array.from({ length: n - 1 }, (_, i) => lie(API.box("踏板", [g + nose, t, w]).look(top), [i * g + (g + nose) / 2, rise - (i + 1) * h - t / 2, 0]))];
    for (const s of !guard ? [] : guard === "both" ? [1, -1] : [guard === "left" ? 1 : -1]) {
      const z = s * (w / 2 - 0.045), up = 0.88, at = (i) => [(i + 0.5) * g, rise - (i + 1) * h, z];
      parts.push(...Array.from({ length: n - 1 }, (_, i) => lie(API.rod("栏杆", { radius: 0.009, height: up }).look(IRON), at(i))));
      parts.push(lie(API.tube("扶手", [V.add(at(n - 1.6), [0, up, 0]), V.add(at(-0.4), [0, up, 0])], { radius: 0.024 }).look(top)));
    }
    return parts;
  };
  const facing = ([x, z]) => [[x, 0, z], Y, [-z, 0, x]];
  K.stairs = ({ name, plan, riser, tread, width, guard, mat = [WALL, WOOD] }) => {
    const [body, top] = [].concat(mat, mat), how = { riser, tread, width, guard, body, top };
    if (!plan.landing) return API.group(name, flight(plan.flights[0].n, how));
    const l = plan.landing, thick = riser + 0.13, parts = plan.flights.map((f, i) => lie(API.group(i ? "下段" : "上段", flight(f.n, how)), [f.at[0], f.top - f.n * riser, f.at[1]], facing(f.dir)));
    const posts = l.posts.map(([x, z]) => lie(API.box("柱", [0.09, l.y - thick, 0.09], { round: 0.004 }).look(body), [x, (l.y - thick) / 2, z]));
    return API.group(name, [...parts, lie(API.box("平台", [l.size[0], thick - 0.035, l.size[1]], { round: 0 }).look(body), [l.at[0], l.y - 0.035 - (thick - 0.035) / 2, l.at[1]]), lie(API.box("平台面", [l.size[0], 0.035, l.size[1]], { round: 0 }).look(top), [l.at[0], l.y - 0.0175, l.at[1]]), ...(l.y > thick + 0.05 ? posts : [])]);
  };

  const draw = ({ kind, n, up = n, h, g, w, side = 1, z = 0 }) => {
    const low = n - up, run = (up - 1) * g, y = low * h, one = [{ at: [0, z], dir: [1, 0], n: up, top: n * h }];
    if (kind === "直") return { kind, flights: one, foot: { at: [run, z], dir: [1, 0] } };
    if (kind === "L") return { kind, flights: [...one, { at: [run + w / 2, z + side * w / 2], dir: [0, side], n: low, top: y }], landing: { at: [run + w / 2, z], size: [w, w], y, posts: [[run + w - 0.05, z - side * (w / 2 - 0.05)], [run + 0.05, z - side * (w / 2 - 0.05)]] }, foot: { at: [run + w / 2, z + side * (w / 2 + (low - 1) * g)], dir: [0, side] } };
    const off = w + GAP;
    return { kind, flights: [...one, { at: [run, z + side * off], dir: [-1, 0], n: low, top: y }], landing: { at: [run + w / 2, z + side * off / 2], size: [w, w * 2 + GAP], y, posts: [[run + w - 0.05, z - side * (w / 2 - 0.05)], [run + w - 0.05, z + side * (off + w / 2 - 0.05)]] }, foot: { at: [run - (low - 1) * g, z + side * off], dir: [-1, 0] } };
  };
  const zonesOf = (p, { n, h, g, w, z = 0 }) => {
    const out = [];
    let k = n;
    for (const f of p.flights) {
      for (let i = 0; i < f.n - 1; i++) out.push({ what: "Step " + (k - 1 - i), up: true, at: [f.at[0] + f.dir[0] * (i + 0.5) * g, f.at[1] + f.dir[1] * (i + 0.5) * g], y: f.top - (i + 1) * h, size: [w, TALL, g], mid: true, dir: f.dir });
      k -= f.n;
    }
    if (p.landing) out.push({ what: "landing", up: true, at: p.landing.at, y: p.landing.y, size: [p.landing.size[1], TALL, p.landing.size[0]], mid: true, dir: [1, 0] });
    out.push({ what: "before first step", at: p.foot.at, y: 0, size: [w, TALL, CLEAR], dir: p.foot.dir }, { what: "after last step", at: [0, z], y: n * h, size: [w, TALL, CLEAR], dir: [-1, 0] });
    return out.map(({ mid, dir, at, y, ...o }) => ({ ...o, m: [[dir[1], 0, -dir[0]], Y, [dir[0], 0, dir[1]]], t: mid ? [at[0] - dir[0] * o.size[2] / 2, y, at[1] - dir[1] * o.size[2] / 2] : [at[0], y, at[1]] }));
  };

  const highOf = (asm, r, x) => {
    if (x === API.ground) return 0;
    if (Array.isArray(x)) return x[1];
    const p = x instanceof Piece ? x : x instanceof Spot && x.d === WORDS.top && !x.turns.length ? x.piece : null;
    if (p) { const f = p.seen(asm); return f.t[1] + f.s * p.sup(Fr.dirBack(f, Y)); }
    if (x instanceof Spot) return x.find(asm).p[1];
    K.badRule(asm, r, "First endpoint must be the lower floor, its .top or ground");
  };
  const spread = (asm, x) => {
    const p = x instanceof Piece ? x : x instanceof Spot ? x.piece : null, f = p?.seen(asm);
    return f && ((d) => V.dot(f.t, d) + f.s * p.sup(Fr.dirBack(f, d)));
  };

  const ends = (asm, r) => {
    const [, b] = r.ends, bad = (t) => K.badRule(asm, r, t);
    if (!(b instanceof Line)) bad("Second endpoint must be an upper floor stairwell like upper.hole(\"stairwell\") or an edge like upper.edge(\"top\", \"front\")");
    const g = b.piece.seen(asm), l = b.line();
    if (!l.mouth) {
      const d = (b.sides ?? []).map((s) => V.norm(Fr.dir(g, s))), out = d.find((s) => Math.abs(s[1]) < 0.01);
      if (!out || !d.some((s) => s[1] > 0.99)) bad("Use the upper edge: .edge(\"top\", \"front\")");
      return [{ at: Fr.point(g, l.p), u: out }];
    }
    if (Math.abs(Fr.dir(g, l.out)[1]) < 0.99) bad("The stairwell must cut vertically through the floor");
    const ways = l.ways.map((w) => V.norm(Fr.dir(g, w))), size = l.size.map((v) => v * g.s), side = r.side === undefined ? null : WORDS[r.side], top = [l.mouth, l.other].map((p) => Fr.point(g, p)).sort((p, q) => q[1] - p[1])[0];
    if (r.side !== undefined && (!side || side[1])) bad("side specifies the arrival side: left, right, front or back");
    if (side && !ways.some((w) => Math.abs(V.dot(w, side)) > 0.99)) bad("side must be parallel to a stairwell edge");
    const long = size[0] >= size[1] ? 0 : 1;
    return (side ? [side] : [ways[long], neg(ways[long]), ways[1 - long], neg(ways[1 - long])]).map((s) => { const i = ways.findIndex((w) => Math.abs(V.dot(w, s)) > 0.99); return { at: V.add(top, V.mul(s, size[i] / 2)), u: neg(s), across: size[1 - i], long: size[i] }; });
  };

  K.stair = (asm, r) => {
    const bad = (t) => K.badRule(asm, r, t), num = (k, dflt, least) => K.numOf(asm, r, k, dflt, least), low = highOf(asm, r, r.ends[0]), name = r.name ?? "楼梯", rims = ends(asm, r), rise = rims[0].at[1] - low, floor = spread(asm, r.ends[0]);
    if (rise < 0.25) bad("Rise is only " + cm(rise) + ". No stairs needed. Specify the lower floor first and upper floor second");
    if (r.turn !== undefined && !["none", "L", "U"].includes(r.turn)) bad("turn must be \"L\" (one turn), \"U\" (switchback) or \"none\" (straight). Omit for automatic selection");
    const cross = Math.min(...rims.map((x) => x.across ?? Infinity)), width = num("width", cross === Infinity || cross >= 1.86 ? 0.9 : Math.min(cross - 0.04, 1.2), 0.2);
    if (rims.every((x) => width > (x.across ?? Infinity) + 1e-6)) bad("Stair width " + cm(width) + " exceeds stairwell width " + cm(Math.max(...rims.map((x) => x.across))));
    const best = Math.max(2, Math.round(rise / 0.17)), counts = r.steps ? [r.steps] : [best, best - 1, best - 2].filter((n) => n > 1 && rise / n <= 0.19 + 1e-6 || n === best), kinds = r.turn === "none" ? ["直"] : r.turn ? [r.turn] : ["直", "L", "U"];
    const kids = asm.kids.filter((k) => !k.hidden), on = kids.map((k) => { const f = k.seen(asm); return { key: K.bodyOf(k).key, frame: { m: f.m, t: f.t, s: f.s, flip: f.flip } }; });
    const tries = [];
    for (const [ri, rim] of rims.entries()) if (!(width > rim.across + 1e-6)) for (const [ni, n] of counts.entries()) {
      const h = rise / n, easy = API.clamp(0.63 - 2 * h, 0.24, 0.32);
      for (const kind of kinds) {
        const slack = Math.max(0, ((rim.across ?? width) - width) / 2 - 0.02), shifts = kind === "直" || slack < 0.05 ? [0] : [slack, -slack];
        if (n < 6 && kind !== "直") continue;
        for (const g of r.run ? [r.run / (n - 1)] : (kind === "直" ? [0, 0.25, 0.5, 0.75, 1] : [0, 1]).map((k) => API.lerp(easy, 0.24, k)).filter((v, i, l) => !i || l[i - 1] - v > 0.004)) for (const z of shifts) for (const side of kind === "直" ? [1] : [1, -1]) {
          const ups = kind === "直" ? [n] : kind === "U" ? [Math.floor(n / 2), Math.ceil(n / 2) + 1] : Array.from({ length: n - 5 }, (_, i) => i + 3);
          for (const up of ups) tries.push({ rim, kind, n, up, h, g, w: width, side, z, cost: ri * 0.05 + ni * 0.04 + { 直: 0, U: 0.3, L: 0.38 }[kind] + (easy - g) * 2 + Math.abs(up - n / 2) * 0.004 });
        }
      }
    }
    const frame = ({ rim }) => ({ ...Fr.ID, m: [rim.u, Y, V.cross(rim.u, Y)], t: [rim.at[0], low, rim.at[2]] });
    const weigh = (l) => {
      for (const t of l) {
        const f = frame(t);
        t.plan = draw(t);
        t.zones = zonesOf(t.plan, t).map((z) => K.zoned(f, z, ""));
        t.out = floor ? Math.max(0, Math.max(0, ...t.zones.filter((z) => z.what !== "after last step").flatMap((z) => [-1, 1].flatMap((s) => [0.02, z.size[2] - 0.02].map((d) => { const p = V.add(V.add(z.t, V.mul(z.m[0], s * (z.size[0] / 2 - 0.02))), V.mul(z.m[2], z.what === "before first step" ? Math.min(d, 0.3) : d)); return Math.max(...[X, [0, 0, 1], neg(X), [0, 0, -1]].map((q) => V.dot(p, q) - floor(q))); })))) - 0.02) : 0;
      }
      if (l.some((t) => !t.out)) l = l.filter((t) => !t.out);
      const sets = l.map((t) => t.zones), got = K.tellOff("__feel", { op: "room", on, zones: sets.flat() });
      let k = 0;
      l.forEach((t, i) => {
        t.stops = sets[i].map((z) => [z, got[k++]]);
        t.score = t.cost + (t.out > 0 ? 9 + t.out * 8 : 0) + t.stops.reduce((s, [z, g]) => s + (g ? 1 + (z.up ? TALL - g[0] : CLEAR - g[0]) : 0), 0);
      });
      return l;
    };
    const first = tries.filter((t) => t.kind === kinds[0]), clean = (l) => l.filter((t) => t.score < 1).sort((a, b) => a.score - b.score)[0], all = weigh(first);
    const pick = clean(all) ?? (kinds.length > 1 ? clean(weigh(tries.filter((t) => t.kind !== kinds[0]))) : null) ?? tries.filter((t) => t.score !== undefined).sort((a, b) => a.score - b.score || a.cost - b.cost)[0];
    const { n: steps, h: riser, g: tread, kind, plan, up } = pick, run = plan.flights.reduce((s, f) => s + (f.n - 1) * tread, 0), told = [], straight = all[0], block = (t) => t.stops.find(([, g]) => g);
    if (kind !== "直" && !r.turn) { const [z, g] = block(straight) ?? []; told.push("A straight flight requires a horizontal run of " + m2((straight.n - 1) * straight.g) + "; " + (z ? z.what + " is blocked by " + kids[g[1]].name : "it extends beyond " + K.labelOf(r.ends[0])) + ". Switched to " + kind + " shape: upper flight " + (up - 1) + " steps, landing, lower flight " + (steps - up - 1) + " steps"); }
    if (pick.out > 0) told.push("Stair foot extends beyond " + K.labelOf(r.ends[0]) + " " + m2(pick.out + 0.02) + ". Set run, change side to the opposite end or let turn be selected automatically");
    if (riser > 0.2) told.push("Riser height " + cm(riser) + " exceeds the 20 cm step limit. Use at least " + Math.ceil(rise / 0.2) + " steps");
    if (riser < 0.12) told.push("Riser height is only " + cm(riser) + ", a trip hazard. Use at most " + Math.floor(rise / 0.12) + " steps");
    if (tread < 0.22) told.push("Tread depth " + cm(tread) + " leaves too little footing. Minimum horizontal run: " + m2(0.22 * (steps - 1)));
    if (tread > 0.36) told.push("Tread depth " + cm(tread) + " is too long for one step. Maximum horizontal run: " + m2(0.36 * (steps - 1)));
    const s = { name, plan, rise, run, width, steps, riser, tread, turn: kind === "直" ? "none" : kind, guard: r.guard, ...(r.mat && { mat: r.mat }) }, piece = r.make ? r.make(s) : K.stairs(s);
    if (piece instanceof Piece) piece.zones = zonesOf(plan, pick);
    return { piece, frame: frame(pick), told, note: (kind === "直" ? "" : kind + " shape, ") + steps + " steps, rise " + cm(riser) + ", tread depth " + cm(tread) + ", horizontal run " + m2(run) };
  };
})();
