"use strict";
(() => {
  const { V, Fr, Piece, X, Y, Z } = K;
  const six = (v) => (Array.isArray(v) ? v.map(six) : typeof v === "number" ? +v.toFixed(4) : v), ms = (t) => +t.toFixed(3);
  const find = (x) => (x instanceof Piece ? x : API.scene.get(x)), ids = K.idsOf = (p) => { const l = K.leavesOf(p).flatMap((q) => q.ids ?? []); return l.length ? l : [K.label(p) ?? p.name]; }, label = (p) => K.label(p) ?? p.name;
  const range = (o) => {
    const from = o.from ?? 0, to = o.to ?? K.span ?? 0;
    if (!(to > from)) throw new Error(K.acting() ? "from and to must be seconds with from before to, got " + from + " and " + to : "Nothing moves in this scene. Add go, keys, play or another animation first");
    return [from, to];
  };
  const times = (from, to, n) => Array.from({ length: n }, (_, i) => from + (to - from) * i / Math.max(1, n - 1));
  const look = {
    at: (p, t) => K.nowAt(p, t),
    turn: (p, t) => {
      const [x, , z] = frame(p, t), yaw = API.atan2d(z[0], z[2]), flat = V.norm([z[2], 0, -z[0]], X), up = V.cross(z, flat);
      return { yaw, pitch: API.asind(API.clamp(z[1], -1, 1)), roll: API.atan2d(V.dot(x, up), V.dot(x, flat)) };
    },
    size: (p, t) => K.delta(p, t).m.map(V.len),
    speed: (p, t) => V.len(V.sub(K.nowAt(p, t + 1 / 240), K.nowAt(p, Math.max(0, t - 1 / 240)))) * (t > 1 / 240 ? 120 : 1 / (t + 1 / 240)),
  };
  const frame = (p, t) => { const m = K.delta(p, t).m.map((v) => V.norm(v)), w = p.world().m; return w.map((c) => Fr.app(m, c)); };
  const column = (p, what, t) => {
    if (look[what]) return look[what](p, t);
    const [kind, name] = what.split(/:(.*)/s);
    if (kind === "joint") { const j = K.jointNow(p, t); if (name === undefined || name === "") return j; if (!(name in j)) throw new Error("No joint " + name + ". Available: " + Object.keys(j).join(", ")); return j[name]; }
    if (kind === "bone") return K.nowAt(p.bone(name, 0), t);
    if (kind === "tip") return K.nowAt(p.bone(name), t);
    if (kind === "gap") return K.meet(p, find(name), t).gap;
    if (kind === "deep") return K.meet(p, find(name), t).deep;
    if (K.SKIN.includes(kind)) return K.skinned(p, t)[kind] ?? null;
    throw new Error("timeline show does not recognize " + what + ". Options: at, turn, size, speed, joint, joint:name, bone:name, tip:name, gap:piece, deep:piece, " + K.SKIN.join(", "));
  };
  const spread = (head, v, out) => {
    if (Array.isArray(v)) v.forEach((x, i) => { out[head + "." + "xyz"[i]] = x; });
    else if (v && typeof v === "object") for (const [k, x] of Object.entries(v)) spread(head + "." + k, x, out);
    else out[head] = v;
    return out;
  };
  const stats = (l, at) => {
    const n = l.map((v, i) => [v, i]).filter(([v]) => Number.isFinite(v));
    if (!n.length) return null;
    const lo = n.reduce((a, b) => (b[0] < a[0] ? b : a)), hi = n.reduce((a, b) => (b[0] > a[0] ? b : a)), last = n.at(-1)[0], tol = (hi[0] - lo[0]) * 1e-3 + 1e-9;
    if (hi[0] - lo[0] < 1e-6) return { still: six(last) };
    const moving = n.findLastIndex(([v]) => Math.abs(v - last) > tol);
    return { min: [six(lo[0]), ms(at[lo[1]])], max: [six(hi[0]), ms(at[hi[1]])], first: six(n[0][0]), last: six(last), ...(moving + 1 < n.length - 1 && { still_since: ms(at[n[moving + 1][1]]) }) };
  };
  const overview = (from, to) => {
    const rows = K.diary().filter((r) => r.to === undefined || r.to >= from && r.at <= to).sort((a, b) => a.at - b.at);
    return { from, to, acts: rows.map((r) => ({ ...r, who: label(r.who), at: ms(r.at), ...(r.to !== undefined && { to: ms(r.to) }) })) };
  };
  const timeline = (who, o = {}) => {
    K.known(o, ["from", "to", "every", "rows", "show"], "timeline");
    const [from, to] = range(o);
    if (who === undefined) return overview(from, to);
    const list = [].concat(who).map(find), step = o.every ?? 1 / 30, all = times(from, to, Math.min(3601, Math.max(2, Math.round((to - from) / step) + 1)));
    K.warm(all);
    const show = o.show === undefined ? ["at", "turn", "size", "speed"] : [].concat(o.show), got = all.map((t) => list.reduce((r, p) => { for (const s of show) spread(label(p) + "." + s, column(p, s, t), r); return r; }, {}));
    const names = Object.keys(got[0]), told = Object.fromEntries(names.map((n) => [n, stats(got.map((r) => r[n]), all)])), live = names.filter((n) => !told[n] || told[n].still === undefined), most = o.rows ?? 16, pick = all.length <= most ? all.map((_, i) => i) : times(0, all.length - 1, most).map(Math.round);
    return { columns: ["time", ...live], rows: pick.map((i) => [ms(all[i]), ...live.map((n) => six(got[i][n]))]), stats: told };
  };
  K.meet = (a, b, t) => {
    const [[gap, deep]] = K.tellOff("clip.meet", { a: ids(a), b: ids(b), times: [t], ...K.sampled(t, t + 1 / 60, 60) });
    return { gap: deep > 0 ? -deep : gap, deep };
  };
  const now = (t) => ({
    time: t, at: (x) => K.nowAt(find(x), t), turn: (x) => look.turn(find(x), t), speed: (x) => look.speed(find(x), t), joint: (x) => K.jointNow(find(x), t), bone: (x, n) => K.nowAt(find(x).bone(n, 0), t),
    gap: (a, b) => K.meet(find(a), find(b), t).gap, deep: (a, b) => K.meet(find(a), find(b), t).deep,
  });
  const when = (test, o = {}) => {
    if (typeof test !== "function") throw new Error("when expects a condition: scene.when((now) => now.gap(\"hand\", \"cup\") < 0)");
    K.known(o, ["from", "to", "every"], "when");
    const [from, to] = range(o), step = o.every ?? 1 / (K.pace ?? 24), n = Math.ceil((to - from) / step - 1e-9);
    let last = null;
    for (let i = 0; i <= n; i++) {
      const t = Math.min(to, from + i * step);
      if (test(now(t))) {
        if (last === null) return { time: ms(t), frame: Math.round(t * (K.pace ?? 24)), already: true };
        let [ok, bad] = [last, t];
        while (bad - ok > 5e-4) { const mid = (ok + bad) / 2; if (test(now(mid))) bad = mid; else ok = mid; }
        return { time: ms(bad), frame: Math.floor(bad * (K.pace ?? 24)), last_ok: ms(ok) };
      }
      last = t;
    }
    return null;
  };
  K.clashes = (total, o = {}) => {
    const loose = K.all.filter((p) => p.through).flatMap((p) => p.ids ?? []), fps = Math.min(60, K.pace ?? 24), from = o.from ?? 0, to = o.to ?? total;
    const r = K.tellOff("clip.clash", { from, to, fps, skip: [...new Set(loose)], ...K.sampled(from, to, fps) });
    return r;
  };
  const clashes = (o = {}) => { K.known(o, ["from", "to"], "clashes"); const [from, to] = range(o), r = K.clashes(to, { from, to }); return r.rows.map((x) => Object.fromEntries(Object.entries(x).map(([k, v]) => [k, typeof v === "number" && k !== "deep" ? ms(v) : six(v)]))); };
  const strip = (path, o = {}) => {
    K.known(o, ["of", "from", "to", "n", "times", "view", "cell", "cols"], "strip");
    if (typeof path !== "string" || !/\.png$/i.test(path)) throw new Error("strip expects a .png path: scene.strip(\"strip.png\", { from: 1, to: 2, n: 8 })");
    const [from, to] = range(o), at = o.times ?? times(from, to, API.clamp(o.n ?? 8, 2, 48)), cell = Array.isArray(o.cell) ? o.cell : [o.cell ?? 320, Math.round((o.cell ?? 320) * 9 / 16)];
    const own = o.of === undefined ? undefined : [].concat(o.of).map(find).flatMap(ids), cams = o.view || own ? [] : at.map((t) => K.eyeAt(t, cell[0] / cell[1])).filter(Boolean), lo = Math.min(...at), hi = Math.max(...at);
    return K.tellOff("clip.strip", { path, times: at, ids: own, cell, cols: o.cols, view: typeof o.view === "string" ? o.view : undefined, ...(cams.length && { cams }), ...K.sampled(lo, hi + 1 / 60, 60) });
  };
  const faults = () => (K.simmed ? engine.call("clip.faults", {}) : []);
  API.scene = Object.freeze({ ...API.scene, timeline, strip, when, clashes, faults });
})();
