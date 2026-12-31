"use strict";
(() => {
  const API = globalThis.__kit.api;
  const K = globalThis.__kit;
  const { V, Fr, X, Y, Z, WORDS, Piece } = K;
  const plain = (x) => !!x && K.record(x) && !(x instanceof Piece);
  const VIEW = { top: [Z, X, Y], bottom: [X, Z, V.mul(Y, -1)], front: [X, Y, Z], back: [Y, X, V.mul(Z, -1)], left: [Y, Z, X], right: [Z, Y, V.mul(X, -1)] };
  const WRITE = { top: "[x, z]", bottom: "[x, z]", front: "[x, y]", back: "[x, y]", left: "[z, y]", right: "[z, y]" };
  const TURNED = ["top", "back", "left"];
  const LINE = ["from", "line", "at", "curve", "both", "gap", "hem", "round", "lip", "duct", "through"], OWN = ["inside", "outside", "gap", "hem", "round", "lip", "rim", "thick", "skin"];

  const spline = (p, shut) => {
    const n = p.length, t = [0], m = shut ? n + 6 : n, q = Array.from({ length: m }, (_, i) => p[(i + (shut ? n * 3 - 3 : 0)) % n]);
    for (let i = 1; i < m; i++) t.push(t[i - 1] + Math.max(1e-9, Math.hypot(q[i][0] - q[i - 1][0], q[i][1] - q[i - 1][1])));
    const bend = [0, 1].map((k) => {
      const c = Array(m).fill(0), d = Array(m).fill(0), b = Array(m).fill(0);
      for (let i = 1; i < m - 1; i++) {
        const h = t[i] - t[i - 1], g = t[i + 1] - t[i], w = 2 * (h + g) - h * c[i - 1];
        c[i] = g / w;
        d[i] = (6 * ((q[i + 1][k] - q[i][k]) / g - (q[i][k] - q[i - 1][k]) / h) - h * d[i - 1]) / w;
      }
      for (let i = m - 2; i > 0; i--) b[i] = d[i] - c[i] * b[i + 1];
      return b;
    });
    const out = [], [from, to] = shut ? [3, n + 3] : [0, m - 1];
    for (let i = from; i < to; i++) {
      const h = t[i + 1] - t[i], many = 24;
      for (let j = 0; j < many; j++) {
        const b = j / many, a = 1 - b;
        out.push([0, 1].map((k) => a * q[i][k] + b * q[i + 1][k] + ((a ** 3 - a) * bend[k][i] + (b ** 3 - b) * bend[k][i + 1]) * h * h / 6));
      }
    }
    return shut ? out : [...out, q[m - 1]];
  };
  const curved = (line, who) => {
    if (!Array.isArray(line) || line.length < 3) throw new Error(who + ":curve 要一圈至少 3 个点");
    const at = (p) => (Array.isArray(p) ? p : p.at), stops = line.map((p, i) => (Array.isArray(p) ? -1 : i)).filter((i) => i >= 0);
    if (!stops.length) return spline(line.map(at), true);
    const run = stops.map((s, k) => { const e = stops[(k + 1) % stops.length], n = (e - s + line.length - 1) % line.length + 1; return spline(Array.from({ length: n + 1 }, (_, i) => at(line[(s + i) % line.length])), false); });
    const far = (p, q) => Math.hypot(p[0] - q[0], p[1] - q[1]), unit = (p, q) => [0, 1].map((k) => (q[k] - p[k]) / far(p, q));
    const clip = (r, l) => {
      let i = 1;
      while (i < r.length - 2 && l > far(r[i - 1], r[i])) l -= far(r[i - 1], r[i++]);
      const t = Math.min(1, l / far(r[i - 1], r[i]));
      return [[0, 1].map((k) => r[i - 1][k] + (r[i][k] - r[i - 1][k]) * t), ...r.slice(i)];
    };
    const turn = run.map((r, k) => {
      const last = run[(k + run.length - 1) % run.length], c = r[0], u = unit(c, last.at(-2)), v = unit(c, r[1]), half = Math.acos(Math.max(-1, Math.min(1, u[0] * v[0] + u[1] * v[1]))) / 2;
      return { c, half, cut: (line[stops[k]].round ?? 0) / Math.tan(half) };
    });
    return run.flatMap((r, k) => {
      const end = turn[(k + 1) % run.length].cut, whole = r.reduce((s, p, i) => (i ? s + far(p, r[i - 1]) : 0), 0);
      if (turn[k].cut + end > whole) throw new Error(who + ":圆角太大,两个拐角之间放不下");
      const body = clip(clip(r, turn[k].cut).reverse(), end).reverse(), last = run[(k + run.length - 1) % run.length], from = clip([...last].reverse(), turn[k].cut)[0], w = Math.sin(turn[k].half);
      const arc = turn[k].cut > 0 ? Array.from({ length: 11 }, (_, i) => { const t = (i + 1) / 12, a = (1 - t) ** 2, b = 2 * t * (1 - t) * w, d = t * t; return [0, 1].map((q) => (a * from[q] + b * turn[k].c[q] + d * body[0][q]) / (a + b + d)); }) : [];
      return [...arc, ...body.slice(0, turn[(k + 1) % run.length].cut > 0 ? undefined : -1)];
    });
  };
  const ring = (l, who) => {
    const got = l.curve ? curved(l.line, who) : K.ring(l.line, who);
    if (Array.isArray(got) && Array.isArray(got[0])) return got.map((p) => [p[0] + (l.at?.[0] ?? 0), p[1] + (l.at?.[1] ?? 0)]);
    if (!Array.isArray(l.at) || l.at.length !== 2) throw new Error(who + " 的 line 写半径时要给圆心 at: " + WRITE[l.from]);
    const [a, b] = [].concat(got), n = 180;
    return Array.from({ length: n }, (_, i) => [l.at[0] + a * Math.cos(2 * Math.PI * i / n), l.at[1] + (b ?? a) * Math.sin(2 * Math.PI * i / n)]);
  };
  const cuts = (l, o, inside, who) => [].concat(l ?? []).flatMap((c, i) => {
    const name = who + " 的 " + (inside ? "inside" : "outside") + " 第 " + (i + 1) + " 条线", odd = plain(c) ? Object.keys(c).find((k) => !LINE.includes(k)) : "";
    if (odd !== undefined) throw new Error(name + (odd ? " 不认识 " + odd + ":有 " + LINE.join("、") : ":写成 { from: \"top\", line: [[x, z], …] }"));
    if (!VIEW[c.from]) throw new Error(name + " 的 from 写从哪边看:" + Object.keys(VIEW).join("、"));
    const own = ring(c, name), side = c.from === "left" || c.from === "right", flat = (r) => (TURNED.includes(c.from) ? r.map(([a, b]) => [b, a]) : r), d = c.duct;
    if (inside && c.both && side) throw new Error(name + ":侧面的 inside 不能 both,切好一边再 .clone(\"右\").mirror()");
    if (d && (!plain(d) || !Array.isArray(d.to))) throw new Error(name + " 的 duct 写成 { to: [x, y, z] 或 [点, …], scale: 0.8 }");
    const over = (r) => r.map(([a, b]) => [-a, b]), turn = (d, k) => d && { to: (Array.isArray(d.to[0]) ? d.to : [d.to]).map((p) => [p[0] * k, p[1], p[2]]), scale: d.scale };
    const one = (from, rings, k) => ({ axes: VIEW[from], rings: rings.map(flat), inside, gap: c.gap ?? o.gap, hem: c.hem ?? o.hem, lip: c.lip ?? o.lip, round: c.round ?? o.round, through: c.through, duct: turn(d, k) });
    if (!c.both) return [one(c.from, [own], 1)];
    if (side) return [one(c.from, [own], 1), { ...one(c.from, [own], -1), axes: VIEW[c.from === "left" ? "right" : "left"], rings: [TURNED.includes(c.from) ? own : own.map(([a, b]) => [b, a])] }];
    return inside ? [one(c.from, [own, over(own)], 1)] : [one(c.from, [own], 1), one(c.from, [over(own)], -1)];
  });

  const JOIN = { open: -1, 0: 0, 1: 1, 2: 2 };
  const under = (base) => {
    const { key, frame } = K.bodyOf(base);
    base.guide();
    return { key, frame, mesh: base.redo?.[0] === "mesh.kept" && base.stretch.every((k) => k === 1) ? base.redo[1].key : undefined };
  };
  const middle = (l) => {
    const far = l.map((p, i) => (i ? Math.hypot(p[0] - l[i - 1][0], p[1] - l[i - 1][1]) : 0)), all = far.reduce((a, b) => a + b, 0);
    let left = all / 2;
    for (let i = 1; i < l.length; left -= far[i++]) if (left <= far[i]) return [0, 1].map((k) => l[i - 1][k] + (l[i][k] - l[i - 1][k]) * left / far[i]);
  };
  API.dent = (...l) => {
    const [name, base, o = {}] = typeof l[0] === "string" ? l : ["dent", ...l], who = "dent “" + name + "”";
    if (!(base instanceof Piece) || !VIEW[o.from] || !Array.isArray(o.edges) || o.edges.length < 2) throw new Error(who + " 写成 dent(\"凹面\", 底面, { from: \"left\", edges: [{ line: [[z, y], …], join: 2 }, …], depth: 0.06 }):几条边首尾相连围成一圈,join 2、1 光顺接上,0 折一道棱,\"open\" 断开");
    K.allowed("dent", name, o, ["from", "edges", "depth", "both"]);
    const sides = o.edges.map((e, i) => {
      const own = who + " 第 " + (i + 1) + " 条边";
      if (!plain(e) || !(String(e.join ?? 2) in JOIN) || !Array.isArray(e.line) || e.line.length < 2 || !e.line.every((p) => Array.isArray(p) && p.length === 2 && p.every(Number.isFinite))) throw new Error(own + " 写成 { line: [" + WRITE[o.from] + ", …], join: 2 | 1 | 0 | \"open\" }");
      return { line: e.line.length > 2 ? spline(e.line, false) : e.line, join: JOIN[e.join ?? 2] };
    });
    sides.forEach((s, i) => {
      const n = sides[(i + 1) % sides.length], a = s.line.at(-1), b = n.line[0], gap = Math.hypot(a[0] - b[0], a[1] - b[1]);
      if (gap > 0.002) throw new Error(who + " 第 " + (i + 1) + " 条边的尾和下一条的头差 " + (gap * 1000).toFixed(1) + " 毫米:按顺序首尾相连围一圈");
      n.line[0] = a;
    });
    const all = sides.flatMap((s) => s.line), open = sides.find((s) => s.join < 0), depth = Array.isArray(o.depth) ? o.depth : [[...(open ? middle(open.line) : [0, 1].map((k) => all.reduce((s, p) => s + p[k], 0) / all.length)), o.depth ?? 0.03]];
    const side = o.from === "left" || o.from === "right", other = side ? (o.from === "left" ? "right" : "left") : o.from, flat = (from, r) => (TURNED.includes(from) ? r.map(([a, b, ...d]) => [b, a, ...d]) : r), over = (r) => (side ? r : r.map(([a, ...b]) => [-a, ...b]));
    const one = (from, turn) => ({ axes: VIEW[from], sides: sides.map((s) => ({ line: flat(from, turn(s.line)), join: s.join })), depth: flat(from, turn(depth)) });
    const got = K.tellOff("__feel", { op: "dent", of: under(base), dents: [one(o.from, (r) => r), ...(o.both ? [one(other, over)] : [])] }, who);
    const { from, edges, depth: _, both, ...more } = o;
    return Object.assign(new Piece(name, "mesh", { id: K.fresh("_dent"), box: got.box }, more), { own: true, redo: ["mesh.kept", { key: got.key }, true], asis: true, seams: got.seams.map((s) => ({ ...s, join: s.join < 0 ? "open" : s.join })) });
  };
  API.panel = (...l) => {
    const [name, base, o = {}] = typeof l[0] === "string" ? l : ["panel", ...l], who = "panel “" + name + "”";
    if (!(base instanceof Piece)) throw new Error(who + " 写成 panel(\"引擎盖\", 底面, { inside: { from: \"top\", line: [[x, z], …] }, gap: 0.004, hem: 0.015, round: 0.0015 }):底面是 sheet、fill 或别的零件");
    K.allowed("panel", name, o, OWN);
    const list = [...cuts(o.inside, o, true, who), ...cuts(o.outside, o, false, who)], rim = o.rim === true ? { hem: o.hem, round: o.round, lip: o.lip } : o.rim;
    if (!list.length && !rim) throw new Error(who + " 要给 inside(留线里面)或 outside(挖掉线里面)");
    const got = K.tellOff("__feel", { op: "panel", of: under(base), cuts: list, rim, thick: o.thick }, who);
    if (!got) throw new Error(who + " 切完什么也不剩");
    got.missed.forEach((k) => engine.call("__warn", who + " 的第 " + (k + 1) + " 刀没碰到面:看看 from 和线的位置"));
    const { inside, outside, gap, hem, round, lip, thick, skin, rim: _, ...more } = o;
    return Object.assign(new Piece(name, "mesh", { id: K.fresh("_panel"), box: got.box }, more), { own: true, redo: ["mesh.kept", { key: got.key, cut: thick ? (skin ? { mat: K.paint(skin) } : null) : undefined }, !thick], asis: true });
  };
})();
