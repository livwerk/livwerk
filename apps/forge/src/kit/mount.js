"use strict";
(() => {
  const { V, Fr, WORDS, Spot } = K;
  const num = (x) => typeof x === "number" && Number.isFinite(x);
  const NEAR = 1e-5;
  const mm = K.inMm = (x) => +(x * 1000).toFixed(3) + " mm";
  const KEYS = K.mountKeys = ["holes", "pitch", "along", "bore", "play"];
  const scaleOf = (p) => {
    let s = 1;
    for (let q = p; q; q = q.parent) s *= q.size;
    return s;
  };
  K.mountPlan = (o, who) => {
    if (!KEYS.some((k) => o[k] !== undefined)) return {};
    const { holes, pitch, along, bore, play = 0 } = o;
    if (holes !== undefined && pitch !== undefined) throw new Error(who + " takes either holes (positions) or pitch (two holes that far apart), not both");
    if (holes === undefined && pitch === undefined) throw new Error(who + " " + KEYS.find((k) => o[k] !== undefined) + " needs mounting holes: holes: [[x, y, z], …] or pitch: 0.128");
    if (pitch !== undefined && !(num(pitch) && pitch > 0)) throw new Error(who + " pitch is the distance between two hole centers in meters, e.g. 0.128");
    if (pitch !== undefined && o.at === undefined) throw new Error(who + " pitch needs at: the point midway between the two holes");
    if (holes !== undefined && (!Array.isArray(holes) || !holes.length || holes.length > 32 || holes.every(num))) throw new Error(who + " holes expects a list of 1 to 32 positions: [[x, y, z], …] or [plate.hole(\"screw#1\"), plate.hole(\"screw#2\")]");
    if (along !== undefined && (pitch === undefined || !WORDS[along])) throw new Error(who + " along gives the direction of pitch: left or up");
    if (bore !== undefined && !(num(bore) && bore > 0)) throw new Error(who + " bore is the hole or screw diameter in meters");
    if (!(num(play) && play >= 0)) throw new Error(who + " play is the allowed deviation between hole centers in meters");
    return { holes: holes?.map((x) => K.spot(x, "mid0")), pitch, along, bore, play };
  };
  const many = (how) => how?.holes !== undefined || how?.pitch !== undefined;
  K.mountPoints = (p, how, n) => {
    if (!many(how)) return null;
    if (how.holes) return how.holes.map((s) => s.find(p).p);
    const c = how.at.find(p).p, d = V.flat(WORDS[how.along ?? "left"], n), way = V.len(d) < 1e-3 ? K.tangent(n)[0] : V.norm(d);
    return [-0.5, 0.5].map((k) => V.add(c, V.mul(way, k * how.pitch)));
  };
  K.mountCenter = (pts) => V.mul(pts.reduce(V.add), 1 / pts.length);
  const boreOf = (how) => how.bore ?? (() => { const l = (how.holes ?? []).map((h) => (h instanceof K.Line ? h.radius * 2 : undefined)).filter((x) => x > 0); return l.length ? Math.min(...l) : undefined; })();
  K.mountNeeds = (p, how, n) => {
    const pts = K.mountPoints(p, how, n);
    return pts && { pts, bore: boreOf(how), play: how.play ?? 0, scale: scaleOf(p) };
  };

  const spans = (pts) => pts.flatMap((a, i) => pts.slice(i + 1).map((b, j) => [i, i + 1 + j, V.len(V.sub(a, b))]));
  const orders = (n) => {
    if (n > 6) return Array.from({ length: n }, (_, k) => Array.from({ length: n }, (_, i) => (i + k) % n)).flatMap((l) => [l, [...l].reverse()]);
    const out = [], go = (l, left) => { if (!left.length) out.push(l); left.forEach((x, i) => go([...l, x], left.filter((_, j) => j !== i))); };
    go([], Array.from({ length: n }, (_, i) => i));
    return out;
  };
  const worst = (plug, host, order) => spans(host).reduce((m, [i, j, need]) => {
    const is = V.len(V.sub(plug[order[i]], plug[order[j]])), off = Math.abs(is - need);
    return off > m.off + 1e-12 ? { off, is, need, i, j } : m;
  }, { off: 0 });
  const limit = (a, b) => NEAR + Math.max(a.play, b.play);
  K.paramFor = (p, is, need) => {
    for (let q = p; q; q = q.parent) {
      const schema = K.modelOf(q.unit)?.schema;
      if (!schema) continue;
      const key = Object.keys(schema).find((k) => num(q.unit.params[k]) && ["number", "int", "enum"].includes(schema[k].type) && Math.abs(q.unit.params[k] - is) < 1e-9);
      if (!key) continue;
      const d = schema[key], lo = d.min ?? -Infinity, hi = d.max ?? Infinity, want = +need.toFixed(6);
      if (d.of ? d.of.includes(want) : want >= lo && want <= hi) return "set " + key + ": " + want + " on " + q.unit.id;
      return q.unit.id + " " + key + " allows only " + (d.of ? d.of.join(", ") : lo + " … " + hi) + " m";
    }
    return "";
  };
  const report = (me, where, a, b, gap) => {
    const pair = b.pts.length > 2 ? " between holes " + (gap.i + 1) + " and " + (gap.j + 1) : "", hint = K.paramFor(me, gap.is / a.scale, gap.need / a.scale);
    return new Error(where + " does not fit " + K.say(me) + ": its mounting holes are " + mm(gap.is) + " apart" + pair + ", the socket needs " + mm(gap.need) + ", difference " + mm(gap.off) + ". Parts are never scaled or redrilled to fit; " + (hint ? hint : "use a part with " + mm(gap.need) + " spacing") + (pair ? "" : " or move the holes of the socket"));
  };
  K.mountFit = (me, where, plug, socket) => {
    const a = { ...plug, pts: plug.pts.map((p) => V.mul(p, plug.scale)) }, b = { ...socket, pts: socket.pts.map((p) => V.mul(p, socket.scale)) };
    if (a.pts.length !== b.pts.length) throw new Error(where + " has " + b.pts.length + " mounting hole" + (b.pts.length > 1 ? "s" : "") + ", but " + K.say(me) + " has " + a.pts.length + ". Use a part with " + b.pts.length);
    const tried = orders(a.pts.length).map((order) => ({ order, gap: worst(a.pts, b.pts, order) })), best = tried.reduce((m, x) => (x.gap.off < m.gap.off - 1e-12 ? x : m));
    if (best.gap.off > limit(a, b)) throw report(me, where, a, b, best.gap);
    if (a.bore !== undefined && b.bore !== undefined && a.bore * a.scale > b.bore * b.scale + 1e-6) throw new Error(where + " holes measure " + mm(b.bore * b.scale) + " across, but " + K.say(me) + " needs " + mm(a.bore * a.scale) + ", " + mm(a.bore * a.scale - b.bore * b.scale) + " too wide. Enlarge bore on the socket or choose a thinner screw");
    return tried.filter((x) => x.gap.off <= limit(a, b)).map((x) => x.order);
  };
  K.mountTurn = (me, where, plug, out, f, orders, n, play) => {
    const c = K.mountCenter(plug), d = K.mountCenter(out), q = plug.map((p) => V.mul(Fr.dir(f, V.sub(p, c)), f.s)), r = out.map((p) => V.sub(p, d));
    const fits = orders.map((order) => {
      const [s, k] = r.reduce(([s, k], t, i) => [s + V.dot(n, V.cross(q[order[i]], t)), k + V.dot(q[order[i]], t) - V.dot(q[order[i]], n) * V.dot(t, n)], [0, 0]), angle = plug.length > 1 ? API.atan2d(s, k) : 0;
      return { angle: Math.abs(angle) < 1e-9 ? 0 : angle, off: Math.max(...r.map((t, i) => V.len(V.sub(V.turn(q[order[i]], n, angle), t)))) };
    }).sort((a, b) => a.off - b.off), good = fits.filter((x) => x.off <= Math.max(NEAR, play) * 2 + 1e-9).sort((a, b) => Math.abs(a.angle) - Math.abs(b.angle))[0];
    if (!good) throw new Error(where + " has the same hole distances as " + K.say(me) + ", but the pattern is mirrored or not flat; the best position still misses by " + mm(fits[0].off) + ". Mirror the part or list the holes on one plane");
    return { angle: good.angle, from: c, to: d };
  };
  K.mountSay = (pts, scale = 1) => ({ holes: pts.length, ...(pts.length > 1 && { spacing: spans(pts).slice(0, 28).map(([, , x]) => +(x * scale).toFixed(6)) }) });
  K.isMount = (x) => x instanceof Spot && many(x.how);
})();
