"use strict";
(() => {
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
      const h = t[i + 1] - t[i], many = Math.max(6, Math.round(24 / Math.max(1, K.detail)));
      for (let j = 0; j < many; j++) {
        const b = j / many, a = 1 - b;
        out.push([0, 1].map((k) => a * q[i][k] + b * q[i + 1][k] + ((a ** 3 - a) * bend[k][i] + (b ** 3 - b) * bend[k][i + 1]) * h * h / 6));
      }
    }
    return shut ? out : [...out, q[m - 1]];
  };
  const curved = (line, who) => {
    if (!Array.isArray(line) || line.length < 3) throw new Error(who + ": curve requires a loop of at least three points");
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
      if (turn[k].cut + end > whole) throw new Error(who + ": rounding radius too large for the distance between corners");
      const body = clip(clip(r, turn[k].cut).reverse(), end).reverse(), last = run[(k + run.length - 1) % run.length], from = clip([...last].reverse(), turn[k].cut)[0], w = Math.sin(turn[k].half);
      const arc = turn[k].cut > 0 ? Array.from({ length: 11 }, (_, i) => { const t = (i + 1) / 12, a = (1 - t) ** 2, b = 2 * t * (1 - t) * w, d = t * t; return [0, 1].map((q) => (a * from[q] + b * turn[k].c[q] + d * body[0][q]) / (a + b + d)); }) : [];
      return [...arc, ...body.slice(0, turn[(k + 1) % run.length].cut > 0 ? undefined : -1)];
    });
  };
  const ring = (l, who) => {
    const got = l.curve ? curved(l.line, who) : K.ring(l.line, who);
    if (Array.isArray(got) && Array.isArray(got[0])) return got.map((p) => [p[0] + (l.at?.[0] ?? 0), p[1] + (l.at?.[1] ?? 0)]);
    if (!Array.isArray(l.at) || l.at.length !== 2) throw new Error(who + " line requires a center at when specifying a radius: " + WRITE[l.from]);
    const [a, b] = [].concat(got), n = Math.round(180 / Math.sqrt(Math.max(1, K.detail)));
    return Array.from({ length: n }, (_, i) => [l.at[0] + a * Math.cos(2 * Math.PI * i / n), l.at[1] + (b ?? a) * Math.sin(2 * Math.PI * i / n)]);
  };
  const cuts = (l, o, inside, who) => [].concat(l ?? []).flatMap((c, i) => {
    const name = who + " " + (inside ? "inside" : "outside") + " #" + (i + 1) + " line", odd = plain(c) ? Object.keys(c).find((k) => !LINE.includes(k)) : "";
    if (odd !== undefined) throw new Error(name + (odd ? " does not recognize " + odd + ". Options: " + LINE.join(", ") : ". Use { from: \"top\", line: [[x, z], …] }"));
    if (!VIEW[c.from]) throw new Error(name + " from must specify a viewing side: " + Object.keys(VIEW).join(", "));
    const own = ring(c, name), side = c.from === "left" || c.from === "right", flat = (r) => (TURNED.includes(c.from) ? r.map(([a, b]) => [b, a]) : r), d = c.duct;
    if (inside && c.both && side) throw new Error(name + ": side views do not support inside: both. Cut one side then use .clone(\"right\").mirror()");
    if (d && (!plain(d) || !Array.isArray(d.to))) throw new Error(name + " duct expects { to: [x, y, z], scale: 0.8 } or a list of points for to");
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
    if (!(base instanceof Piece) || !VIEW[o.from] || !Array.isArray(o.edges) || o.edges.length < 2) throw new Error(who + " expects dent(\"recess\", base, { from: \"left\", edges: [{ line: [[z, y], …], join: 2 }, …], depth: 0.06 }). Connect edges end to end in a loop. Use join 2 or 1 for smooth joins, 0 for a crease or \"open\" for a break");
    K.allowed("dent", name, o, ["from", "edges", "depth", "both"]);
    const sides = o.edges.map((e, i) => {
      const own = who + " #" + (i + 1) + " edge";
      if (!plain(e) || !(String(e.join ?? 2) in JOIN) || !Array.isArray(e.line) || e.line.length < 2 || !e.line.every((p) => Array.isArray(p) && p.length === 2 && p.every(Number.isFinite))) throw new Error(own + " expects { line: [" + WRITE[o.from] + ", …], join: 2 | 1 | 0 | \"open\" }");
      return { line: e.line.length > 2 ? spline(e.line, false) : e.line, join: JOIN[e.join ?? 2] };
    });
    sides.forEach((s, i) => {
      const n = sides[(i + 1) % sides.length], a = s.line.at(-1), b = n.line[0], gap = Math.hypot(a[0] - b[0], a[1] - b[1]);
      if (gap > 0.002) throw new Error(who + " #" + (i + 1) + " edge endpoint differs from the start of the next edge by " + (gap * 1000).toFixed(1) + " mm. Connect edges end to end in order to close the loop");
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
    if (!(base instanceof Piece)) throw new Error(who + " expects panel(\"hood\", base, { inside: { from: \"top\", line: [[x, z], …] }, gap: 0.004, hem: 0.015, round: 0.0015 }). The base may be a sheet, fill or another part");
    K.allowed("panel", name, o, OWN);
    const list = [...cuts(o.inside, o, true, who), ...cuts(o.outside, o, false, who)], rim = o.rim === true ? { hem: o.hem, round: o.round, lip: o.lip } : o.rim;
    if (!list.length && !rim) throw new Error(who + " requires inside (keep interior) or outside (remove interior)");
    const got = K.tellOff("__feel", { op: "panel", of: under(base), cuts: list, rim, thick: o.thick, coarse: K.detail > 1 ? K.detail : undefined }, who);
    if (!got) throw new Error(who + " has nothing left after cutting");
    got.missed.forEach((k) => engine.call("__warn", who + " cut " + (k + 1) + " missed the surface. Check from and line placement"));
    const { inside, outside, gap, hem, round, lip, thick, skin, rim: _, ...more } = o;
    return Object.assign(new Piece(name, "mesh", { id: K.fresh("_panel"), box: got.box }, more), { own: true, redo: ["mesh.kept", { key: got.key, cut: thick ? (skin ? { mat: K.paint(skin) } : null) : undefined }, !thick], asis: true });
  };
})();
