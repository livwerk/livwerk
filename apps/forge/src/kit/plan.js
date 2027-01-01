"use strict";
(() => {
  const { V, Fr, X, Y, Z, WORDS, Piece, Spot, Line } = K;
  const neg = (v) => V.mul(v, -1), cm = (v) => +(v * 100).toFixed(1) + " cm", m2 = (v) => +v.toFixed(2) + " m", spot = (p) => "[" + p.map((x) => +x.toFixed(3)).join(", ") + "]";
  const bad = (asm, r, t) => { throw new Error(K.say(asm) + " " + K.toldRule(r) + ": " + t); };
  const num = (asm, r, k, dflt, least = 0) => {
    const v = r[k] ?? dflt;
    if (!Number.isFinite(v) || v < least) bad(asm, r, k + " requires a " + (least > 0 ? "positive " : "") + "number, got " + r[k]);
    return v;
  };

  Object.assign(K, { badRule: bad, numOf: num });

  const slot = (asm, r) => {
    const x = r.ends[1], q = x instanceof Line ? x.line() : null;
    if (!q?.mouth) bad(asm, r, "Second endpoint must be a hole made by subtract, e.g. wall.hole(\"window\")");
    const up = Math.abs(q.out[1]) > 0.9, ax = up ? [X, Z] : [V.norm(V.cross(Y, q.out)), Y], round = q.size[0] === q.size[1] && q.r > 0;
    const size = ax.map((a) => { const i = q.ways.findIndex((w) => Math.abs(V.dot(w, a)) > 0.999); return round ? q.size[0] : i < 0 ? bad(asm, r, "fit requires an axis-aligned hole, not a slanted cut") : q.size[i]; });
    const out = up ? (q.out[1] > 0 ? "top" : "bottom") : "front", pairs = up ? [["left", "right"], ["front", "back"]] : [["left", "right"], ["top", "bottom"]], deep = up ? (q.out[1] > 0 ? ["top", "bottom"] : ["bottom", "top"]) : ["front", "back"];
    const g = r.gap ?? 0, some = typeof g === "object", words = [...pairs.flat(), ...deep], odd = some && Object.keys(g).find((k) => !words.includes(k));
    if (odd) bad(asm, r, "Unknown gap key " + odd + ". For this hole use " + words.join(", ") + " (relative to the inserted part)");
    return { q, up, ax, size, out, pairs, deep, some, g, of: (w) => (some ? g[w] : pairs.flat().includes(w) ? g : undefined) };
  };
  K.fitMade = (asm, r) => {
    const s = slot(asm, r), k = r.ends[1].piece.size, room = s.size.map((v, i) => (v - s.pairs[i].reduce((t, w) => t + (s.of(w) ?? 0), 0)) * k), deep = (s.q.depth - s.deep.reduce((t, w) => t + (s.of(w) ?? 0), 0)) * k;
    if (Math.min(...room, deep) <= 0) bad(asm, r, "Gaps exceed the hole size");
    const p = r.ends[0](s.up ? { width: room[0], depth: room[1], height: deep } : { width: room[0], height: room[1], depth: deep });
    if (!(p instanceof Piece)) bad(asm, r, "A function as the first argument must return a part: ({ width, height, depth }) => …");
    return p;
  };
  K.fitSeat = (asm, r, body, rough) => {
    const s = slot(asm, r), p = r.ends[0], host = body(asm, r.ends[1].piece), me = body(asm, p), g = p.seen(me), f = r.ends[1].piece.seen(host), k = p.size * (me === p ? 1 : me.size), big = me === p ? me.size : me.size * g.s, unit = f.s * host.size;
    const wide = (d) => (p.sup(d) + p.sup(neg(d))) * big, near = 5e-4;
    const off = s.size.map((z, i) => {
      const [a, b] = s.pairs[i], e = wide(WORDS[a]), all = z * unit, [ga, gb] = [s.of(a), s.of(b)], what = i ? (s.up ? "depth" : "height") : "width", free = all - e - (ga ?? 0) - (gb ?? 0);
      if (free < -near) bad(asm, r, "Part does not fit: " + p.name + " " + what + " " + cm(e) + ", opening " + cm(all) + (ga || gb ? ", available after both gaps " + cm(all - (ga ?? 0) - (gb ?? 0)) : "") + ", excess " + cm(-free));
      if (s.some && ga !== undefined && gb !== undefined && free > near) bad(asm, r, "Inconsistent gaps: " + a + " gap " + cm(ga) + ", " + b + " gap " + cm(gb) + " leaves " + cm(free) + " unused. Set the " + what + " to " + cm(e + free) + " or specify only one side");
      return !s.some || ga === undefined && gb === undefined ? 0 : ga !== undefined ? all / 2 - ga - e / 2 : gb + e / 2 - all / 2;
    });
    const thick = wide(WORDS[s.out]), hole = s.q.depth * unit, [fa, fb] = s.deep.map((w) => (s.some ? s.g[w] : undefined)), set = fa !== undefined ? fa : fb !== undefined ? hole - fb - thick : s.q.through ? (hole - thick) / 2 : 0;
    if (!s.q.through && set + thick > hole + near) bad(asm, r, "Too deep: " + p.name + " depth " + cm(thick) + (set ? ", inset " + cm(set) : "") + ", hole depth only " + cm(hole));
    const d = WORDS[s.out], face = V.add(p.mid, V.mul(d, p.sup(d) - V.dot(p.mid, d))), at = s.ax.reduce((t, a, i) => V.add(t, V.mul(a, off[i] / unit)), V.add(s.q.mouth, V.mul(s.q.out, -set / unit)));
    const put = (b, h, pt, dir) => { const w = rough(b), l = Fr.point(h, pt); return { body: asm.kids.indexOf(b), kind: "face", p: Fr.point(w, l), d: V.norm(Fr.dir(w, Fr.dir(h, dir))), r: 0 }; };
    return [put(me, g, face, d), put(host, f, at, s.q.out)];
  };

  const ending = (asm, r, x, other) => {
    if (typeof x === "string") {
      const l = [...K.named(asm.kids)], [head, kid] = l.map(([p, n]) => [n, p]).filter(([n]) => x.startsWith(n + ".")).sort((a, b) => b[0].length - a[0].length)[0] ?? [];
      if (!kid) bad(asm, r, "No such endpoint: " + x + ". Use \"roof.drain\" (part name and port name). Parts: " + l.map(([, n]) => n).join(", "));
      const tail = x.slice(head.length + 1), have = Object.keys(kid.spots ?? {}).filter((n) => n === tail || n.replace(/#.*$/, "") === tail), got = have.length ? have.map((n) => kid.spot(n)) : WORDS[tail] ? [kid[tail]] : [];
      if (!got.length) bad(asm, r, head + " has no port named " + tail + (kid.spots ? ". Available: " + Object.keys(kid.spots).join(", ") : ""));
      const ends = got.map((s) => ending(asm, r, s)), to = typeof other === "string" ? null : ending(asm, r, other).p;
      return to ? ends.sort((a, b) => V.len(V.sub(a.p, to)) - V.len(V.sub(b.p, to)))[0] : ends[0];
    }
    if (Array.isArray(x)) return { p: x, name: spot(x) };
    if (x instanceof Piece || !(x instanceof Spot || x?.find)) bad(asm, r, "Specify a connection point: tank.hole(\"outlet\"), tank.top, .spot(name) or [x, y, z]");
    const a = x.find(asm);
    let q = x.piece;
    while (q && q.parent !== asm) q = q.parent;
    return { p: a.p, d: a.n, own: q, name: K.labelOf(x) };
  };
  const route = (asm, r) => {
    const [a, b] = [ending(asm, r, r.ends[0], r.ends[1]), ending(asm, r, r.ends[1], r.ends[0])], radius = num(asm, r, "radius", 0.01, 1e-4), bend = num(asm, r, "bend", radius * 3), clear = num(asm, r, "clear", 0.01), name = r.name ?? "管";
    if (bend < radius) bad(asm, r, "bend (bend radius) cannot be smaller than radius");
    r.tied = [a.own, b.own].filter(Boolean);
    const list = [...asm.kids.filter((k) => !k.hidden), ...K.flat(r.avoid)], lines = [[], [], []];
    const on = list.map((k) => { const f = k.seen(asm); return { key: K.bodyOf(k).key, frame: { m: f.m, t: f.t, s: f.s, flip: f.flip } }; });
    for (const k of list) for (const h of k.holes()) {
      const f = k.seen(asm), l = h.line(), at = Fr.point(f, l.p), d = Fr.dir(f, l.out), i = d.findIndex((v) => Math.abs(v) > 0.999);
      if (i >= 0) at.forEach((v, j) => { if (j !== i) lines[j].push(v); });
    }
    const out = K.tellOff("__feel", { op: "route", on, r: radius, bend, clear, loose: r.loose === true, lines, ends: [a, b].map(({ p, d, own }) => ({ p, d, own: own ? list.indexOf(own) : undefined })) }), who = (i) => list[i]?.name ?? "nearby object", both = radius * 2 + clear * 2;
    if (out.why === "buried") bad(asm, r, [a, b][out.end].name + " endpoint is buried in " + who(out.who));
    if (out.why === "mouth") bad(asm, r, "Outlet too close: after " + cm(out.have) + " the pipe hits " + who(out.who) + "(" + spot(out.at) + "). Straight run required: " + cm(out.want) + " before turning");
    if (out.why === "bend") bad(asm, r, "Cannot bend at " + spot(out.at) + ". Maximum radius " + cm(out.have) + ", required " + cm(out.want) + ", short by " + cm(out.want - out.have));
    if (out.why === "narrow") bad(asm, r, "Cannot pass: narrowest point at " + spot(out.at) + ", " + (out.with === null || out.with === undefined || out.with === out.who ? who(out.who) + ": " : who(out.who) + " and " + who(out.with) + ": ") + "clear width " + cm(out.have) + ", required " + cm(both) + " (pipe diameter " + cm(radius * 2) + ", clearance per side " + cm(clear) + "), short by " + cm(both - out.have));
    if (out.why) bad(asm, r, "Route blocked: from " + a.name + " the closest reachable point is " + spot(out.at) + ", distance to " + b.name + " is " + m2(out.have) + ", blocked by " + who(out.who));
    const s = { name, points: out.path, radius, mat: r.mat ?? { color: "#b9c0c4", metal: 0.9, rough: 0.35 } };
    return { piece: r.make ? r.make(s) : API.tube(name, out.path, { radius, curve: false, mat: s.mat }), frame: Fr.ID, told: [], note: "length " + m2(out.long) + "," + out.bends + " bends" + (out.least === null || out.least === undefined ? "" : ", minimum clearance " + cm(out.least) + "(" + who(out.who) + ")") };
  };

  const MAKE = { stair: K.stair, roof: K.roof, route };
  K.planned = (r) => !!MAKE[r.kind];
  K.plan = (asm, quiet) => {
    const m = asm.mated, l = m.rules.filter(K.planned);
    for (const [, k] of m.made) {
      asm.kids.splice(asm.kids.indexOf(k), 1);
      m.fixed.delete(k);
      const gone = (p) => { K.all.splice(K.all.indexOf(p), 1); p.kids.forEach(gone); };
      gone(k);
    }
    m.made.clear();
    for (const r of [...l.filter((r) => r.kind !== "route"), ...l.filter((r) => r.kind === "route")]) {
      const { piece, frame, told, note } = K.glance(() => MAKE[r.kind](asm, r));
      if (!(piece instanceof Piece)) bad(asm, r, "make must return a part");
      asm.adopt([piece], "assemble");
      if (r.kind === "route") piece.afloat = true;
      Object.assign(piece, { held: asm, first: { how: () => frame, nudges: [] }, nudges: [] });
      piece.how = () => frame;
      m.fixed.add(piece);
      m.made.set(r, piece);
      r.note = note;
      if (!quiet) for (const t of told) engine.call("__warn", K.say(asm) + " " + K.toldRule(r) + ": " + t);
      K.touch(asm);
    }
  };
})();
