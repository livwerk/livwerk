"use strict";
(() => {
  const { V, Fr, X, Y, Z, Piece, Spot, Point } = K;
  const neg = (v) => V.mul(v, -1);
  const shots = [], cfg = {};
  const FILL = { wide: 0.3, 远景: 0.3, full: 0.72, 全景: 0.72, medium: 1.3, 中景: 1.3, close: 2.1, 近景: 2.1, detail: 3.6, 特写: 3.6 };
  const VIEW = ["look", "from", "eye", "frame", "lens", "side", "roll", "focus", "f"];
  const KEYS = [...VIEW, "to", "follow", "ease", "shake", "fade", "sky", "skip"];
  API.film = (o) => {
    K.known(o, ["size", "fps", "spp", "sound", "hdr", "shutter"], "film");
    Object.assign(cfg, o);
  };
  API.shot = (secs, o = {}) => {
    if (!(secs > 0)) throw new Error("shot expects a duration in seconds first: shot(4, { look: tree, from: { left: 30, up: 10 }, frame: \"full\" })");
    K.known(o, KEYS, "shot");
    if (!shots.length) engine.call("__ffmpeg", null);
    const to = [].concat(o.to ?? []);
    to.forEach((x) => K.known(x, VIEW, "shot to"));
    [o, ...to].forEach((v) => filled(v, "shot"));
    if (typeof o.sky === "function") o.sky();
    else if (o.sky) {
      if (typeof o.sky !== "object") throw new Error("shot sky expects numeric settings { pitch: 11, color: [1, 0.62, 0.32], intensity: 3 } (see help film.sky) or an environment map: import dusk from \"asset:name\"");
      API.forge.call("film.sky", o.sky);
    } else if (K.styleNow && !K.lamped) K.filmed();
    else if (!K.lit) API.forge.call("film.sky", {});
    const look = engine.call("film.mark", K.photo?.show ? { photo: K.photo } : {}), last = shots.at(-1), fade = shots.length ? o.fade ?? 0 : 0;
    if (fade && !(fade > 0 && fade < Math.min(secs, last.secs))) throw new Error("fade is the crossfade duration in seconds and must be shorter than both shots");
    const start = last ? last.end - fade : 0;
    const s = { secs, start, end: start + secs, fade, o, to, light: look, at: (k) => start + secs * k };
    shots.push(s);
    return s;
  };

  K.addClip = ({ path, from, secs, fade: f = 0 }) => {
    const last = shots.at(-1), fade = last ? f : 0;
    if (fade && !(fade > 0 && fade < Math.min(secs, last.secs))) throw new Error("fade is the crossfade duration in seconds and must be shorter than both clips");
    const start = last ? last.end - fade : 0, s = { secs, start, end: start + secs, fade, clip: { path, from }, o: {}, to: [], light: {}, at: (k) => start + secs * k };
    shots.push(s);
    return s;
  };

  const roots = K.roots;
  const subject = (x) => {
    if (x === undefined) return { all: roots(), spot: null };
    if (x instanceof Spot) return { all: [x.piece], spot: x };
    if (x instanceof Point || Array.isArray(x) && x.every((v) => typeof v === "number")) return { all: [], spot: K.spot(x) };
    const all = K.flat((Array.isArray(x) ? x : [x]).map((p) => (typeof p === "string" ? API.solid(p) : p)));
    if (!all.length || all.some((p) => !(p instanceof Piece))) throw new Error("look expects a part, several parts, a part location (head.front) or a point [x, y, z]");
    return { all, spot: null };
  };
  const reach = (all, d) => all.reduce((m, p) => { const f = p.world(); return Math.max(m, V.dot(f.t, d) + f.s * p.sup(Fr.dirBack(f, d))); }, -Infinity);
  K.angles = (from, who = "from") => (Array.isArray(from) ? from : angles(from, who));
  const angles = (from, who) => {
    const NAMED = { front: [0, 0], left: [90, 0], right: [-90, 0], back: [180, 0], top: [0, 89] };
    if (from === undefined) return [25, 12];
    if (typeof from === "string") {
      if (!NAMED[from]) throw new Error(who + " must be front, left, right, back, top or angles in degrees like { left: 30, up: 10 }");
      return NAMED[from];
    }
    let [az, el] = [0, 0];
    const words = K.wordsOf(from, who), ahead = words.reduce((s, [k, , v]) => s + (k === "front" ? v : k === "back" ? -v : 0), 0);
    for (const [k, , v] of words) {
      if (k === "left" || k === "ownRight") az += v;
      else if (k === "right" || k === "ownLeft") az -= v;
      else if (k === "up" || k === "top") el += v;
      else if (k === "down" || k === "bottom") el -= v;
    }
    return [ahead ? API.atan2d(az, ahead) : az, API.clamp(el, -89, 89)];
  };

  const filled = ({ frame = "full" }, who) => {
    const fill = typeof frame === "number" ? frame : FILL[frame];
    if (!(fill > 0)) throw new Error(who + " frame must be " + ["wide", "full", "medium", "close", "detail"].join(", ") + " or the fraction of frame height occupied by the subject (0.5 = half)");
    return fill;
  };
  const stateOf = (v, s, aspect, who) => {
    const sub = subject(v.look), [az, el] = angles(v.from, who + " from");
    const lead = sub.all[0], face = lead ? lead.world().m[2] : Z, turn = sub.all.length === 1 && V.len([face[0], 0, face[2]]) > 0.5 ? API.atan2d(face[0], face[2]) : 0;
    const a = az + turn, d = [API.sind(a) * API.cosd(el), API.sind(el), API.cosd(a) * API.cosd(el)];
    const right = V.norm(V.cross(Y, neg(d)), X), up = V.cross(neg(d), right);
    const lens = v.lens ?? 40, tan = 12 / lens;
    let mid, half = [0.5, 0.5], deep = 0;
    if (sub.all.length) {
      const span = (q) => (reach(sub.all, q) + reach(sub.all, neg(q))) / 2, c = (q) => (reach(sub.all, q) - reach(sub.all, neg(q))) / 2;
      mid = [c(X), c(Y), c(Z)];
      half = [span(right), span(up)];
      deep = span(d);
      const off = [right, up, d].map((q) => c(q));
      mid = V.add(V.add(V.mul(right, off[0]), V.mul(up, off[1])), V.mul(d, off[2]));
    }
    if (sub.spot) {
      const p = sub.spot.find(null).p;
      deep = sub.all.length ? Math.max(0, reach(sub.all, d) - V.dot(p, d)) : 0;
      mid = p;
    }
    if (v.eye) {
      const to = V.sub(v.eye, mid), far = V.len(to), flat = Math.hypot(to[0], to[2]);
      if (far < 1e-4) throw new Error(who + " eye coincides with the look target");
      const hole = v.f ? lens / 1000 / (2 * v.f) : Math.min(lens / 16000, far * 0.003);
      return { sub, sharp: null, who: lead, v: [...mid, flat > 1e-6 ? API.atan2d(to[0], to[2]) : a, API.atan2d(to[1], flat), Math.log(far), Math.log(tan), 0, 0, v.roll ?? 0, Math.log(hole)], deep };
    }
    const fill = filled(v, who);
    const span = Math.max(half[1], half[0] / aspect) / fill, dist = deep + span / tan;
    const side = v.side === undefined ? [0, 0] : typeof v.side === "string" ? { left: [-0.33, 0], right: [0.33, 0], up: [0, 0.3], down: [0, -0.3] }[v.side] : [(v.side.right ?? 0) - (v.side.left ?? 0), (v.side.up ?? 0) - (v.side.down ?? 0)];
    if (!side) throw new Error(who + " side must specify the subject position: left, right, up or down");
    const fo = v.focus === undefined ? null : subject(v.focus);
    const sharp = fo ? (fo.spot ? fo.spot.find(null).p : V.mul([X, Y, Z].map((q, i) => V.mul(q, reach(fo.all, q) - reach(fo.all, neg(q)))).reduce(V.add), 0.5)) : null;
    const hole = v.f ? lens / 1000 / (2 * v.f) : Math.min(lens / 16000, dist * 0.003);
    return { sub, sharp, who: fo?.all[0] ?? lead, v: [...mid, a, el, Math.log(dist), Math.log(tan), side[0], side[1], v.roll ?? 0, Math.log(hole)], deep };
  };
  const between = (l, u) => {
    if (l.length === 1) return l[0].v;
    const q = u * (l.length - 1), i = Math.min(Math.floor(q), l.length - 2), t = q - i;
    const at = (k) => l[API.clamp(k, 0, l.length - 1)].v;
    if (l.length === 2) return at(0).map((x, k) => x + (at(1)[k] - x) * t);
    return at(i).map((_, k) => {
      const [a, b, c, d] = [at(i - 1)[k], at(i)[k], at(i + 1)[k], at(i + 2)[k]];
      return 0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t * t + (3 * b - a - 3 * c + d) * t * t * t);
    });
  };

  const eyesOf = (s, no, n, fps, aspect) => {
    const who = "Shot " + no + " (camera)", first = Object.fromEntries(VIEW.filter((k) => s.o[k] !== undefined).map((k) => [k, s.o[k]]));
    const l = [stateOf(first, s, aspect, who)];
    let keep = first;
    for (const x of s.to) l.push(stateOf(keep = { ...keep, ...x }, s, aspect, who));
    const ease = K.ease(s.o.ease, who), shake = s.o.shake === true ? 1 : s.o.shake ?? 0;
    const goal = (x, t) => {
      const p = x.v.slice(0, 3), who = x.sub.all[0], d = who ? K.delta(who, s.o.follow ? t : s.start) : null;
      return d && V.len(d.m[1]) > 0.5 ? V.add(d.t, Fr.app(d.m, p)) : p;
    };
    const drift = (t, k) => [0.37, 0.83, 1.71].reduce((a, w, i) => a + API.sind(360 * (t * w + API.rand(no * 97 + k * 13 + i))) / (i + 1.5), 0);
    const cam = Array.from({ length: n + 1 }, (_, i) => {
      const t = s.start + i / fps, p = between(l.map((x) => ({ v: [...goal(x, t), ...x.v.slice(3)] })), ease(n ? i / n : 0));
      const mid = p.slice(0, 3);
      const [a, el, dist, tan] = [p[3] + shake * 0.3 * drift(t, 1), API.clamp(p[4] + shake * 0.25 * drift(t, 2), -89.5, 89.5), Math.exp(p[5]), Math.exp(p[6])];
      const d = [API.sind(a) * API.cosd(el), API.sind(el), API.cosd(a) * API.cosd(el)], fwd = neg(d);
      let right = V.norm(V.cross(Y, fwd), X), up = V.cross(fwd, right);
      const span = dist * tan, aim = V.sub(mid, V.add(V.mul(right, p[7] * span * aspect), V.mul(up, p[8] * span)));
      const pos = V.add(aim, V.mul(d, dist));
      const f2 = V.norm(V.add(fwd, V.add(V.mul(right, shake * 0.004 * drift(t, 3)), V.mul(up, shake * 0.004 * drift(t, 4)))));
      if (p[9]) up = V.turn(up, fwd, p[9]);
      const sharp = l[0].sharp ? K.moved(l[0].who, t, l[0].sharp) : null;
      const focus = sharp ? Math.max(0.01, V.dot(V.sub(sharp, pos), f2)) : Math.max(0.01, dist - l[0].deep * 0.6);
      return [...pos, ...f2, ...up, tan, focus, Math.exp(p[10])].map((x) => Math.round(x * 1e6) / 1e6);
    });
    K.clear();
    return { cam, sub: [...new Set(l[0].sub.spot || !s.o.look || s.to.some((x) => x.look !== undefined) ? [] : l[0].sub.all.flatMap(K.leavesOf).flatMap((p) => p.ids ?? []))] };
  };

  K.eyeAt = (t, aspect) => {
    const i = shots.findIndex((s) => t < s.end), no = i < 0 ? shots.length - 1 : i, s = shots[no];
    if (!s || s.clip) return null;
    const n = Math.max(1, Math.round(s.secs * 24)), { cam } = eyesOf(s, no + 1, n, 24, aspect);
    return cam[API.clamp(Math.round((t - s.start) * 24), 0, n)];
  };
  K.shotEyes = () => {
    const [w, h] = cfg.size ?? [1280, 720];
    return engine.call("__bare", null) ? [] : shots.flatMap((s, i) => {
      if (s.clip) return [];
      try {
        return eyesOf(s, i + 1, 4, 4 / Math.max(s.secs, 0.1), w / h).cam.map((c) => K.sight(c, [w, h]));
      } catch {
        return [];
      }
    });
  };
  K.lens = (v, aspect) => {
    K.known(v, VIEW, "camera");
    return eyesOf({ o: v, to: [], start: 0 }, 1, 0, 24, aspect).cam[0];
  };
  K.eye = (v, aspect) => K.lens(v, aspect).slice(0, 10);
  Object.assign(K, { VIEW });

  K.film = () => {
    shoot();
    if (K.span > 0 && (K.acting() || K.simmed?.size) && !engine.call("__bare", null)) engine.call("clip.act", { secs: K.span, fps: 30, ...K.sampled(0, K.span, 30), held: K.heldIds() });
  };
  const shoot = () => {
    const asked = engine.call("__asked", null), web = asked.web;
    if (engine.call("__bare", null)) return;
    if (shots.length && shots.every((s) => s.clip)) return void (web || engine.call("__out", null) !== null && cut((engine.call("__out", null) ?? ".").replace(/\\/g, "/"), cfg.size ?? [1280, 720], cfg.fps ?? 24, shots.map((s) => ({ path: s.clip.path, from: s.clip.from, secs: s.secs, fade: s.fade })), {}));
    if (!shots.length) {
      K.span = K.lasts();
      if (K.hitsLeft()) K.unfold(K.span);
      return;
    }
    K.pace = cfg.fps ?? 24;
    if (web && web !== "video") return void K.unfold(K.span = shots.at(-1).end);
    if (web && (cfg.hdr || cfg.sound || Object.keys(K.posted()).length || shots.some(s => s.fade || s.clip))) throw new Error("Browser video supports SDR shots with hard cuts and no soundtrack. Remove hdr, sound, tune, title, grade, clip and fade for this export.");
    K.season();
    const draft = engine.call("__draft", null), dir = (engine.call("__out", null) ?? ".").replace(/\\/g, "/");
    const [w, h] = cfg.size ?? [1280, 720], k = draft ? Math.min(1, 640 / Math.max(w, h)) : 1;
    const even = (x) => Math.max(64, Math.round(x * k / 2) * 2), fps = draft ? Math.min(12, cfg.fps ?? 24) : cfg.fps ?? 24;
    const size = [even(w), even(h)], quality = draft ? { spp: 8, denoise: 1, steps: 1, ai: false } : { spp: cfg.spp ?? 16, denoise: 0.7, steps: 4 };
    const total = K.span = shots.at(-1).end, issues = [], done = [], shown = new Set(), sim = K.unfold(total);
    if (asked.render === false && engine.call("__out", null) === null) return;
    K.groom(total);
    const air = K.burn(total), wet = K.flow(total, draft), only = engine.call("__only", null);
    if (sim && !draft && !sim.breaks.length && K.wantsBreak) issues.push("No fracture occurred. Impact was too weak; decrease tough");
    if (sim) issues.push(...engine.call("clip.faults", {}).map((x) => x.text));
    issues.push(...K.diary().filter((r) => r.at >= total && r.at < 1e8).map((r) => (r.what ?? r.act) + " of " + (r.who?.name ?? r.who) + " starts at " + r.at.toFixed(1) + " s, but the film ends at " + total.toFixed(1) + " s"));
    if (K.acting()) issues.push(...K.shortfalls());
    if (K.acting() || sim) issues.push(...K.clashes(total).issues);
    const tone = K.tone(shots.filter((s) => !s.clip), size, (s, i) => eyesOf(s, i + 1, 1, fps, size[0] / size[1]).cam);
    let device = "";
    shots.forEach((s, i) => {
      if (s.o.skip || only && !only.includes(i + 1)) return;
      if (s.clip) return void done.push({ path: s.clip.path, from: s.clip.from, secs: s.secs, fade: only ? 0 : s.fade });
      const n = Math.max(1, Math.round(s.secs * fps)), { cam, sub } = eyesOf(s, i + 1, n, fps, size[0] / size[1]);
      const meter = ["cel", "paint"].includes(K.styleNow?.shade?.model) ? undefined : tone(s, i, cam);
      K.staged?.(cam, size);
      const r = API.forge.call("film.shot", { path: dir + "/.film/" + String(i + 1).padStart(2, "0") + ".mp4", size, fps, from: s.start, cam, ...K.sampled(s.start, s.end + 1 / fps, fps), subject: sub, thumb: shots.length > 2 ? 256 : 384, look: s.light, ...(wet.mark ? { shutter: 0.25, bounces: wet.sea ? 6 : 3 } : K.wetting() ? { bounces: 14 } : {}), ...(cfg.shutter === undefined ? {} : { shutter: cfg.shutter }), hdr: !draft && !!cfg.hdr, ...(K.styleNow ? { style: K.styleNow } : {}), meter, fur: K.furMark() || undefined, sim: (sim?.hash ?? "") + air + wet.mark, ...quality });
      device = r.device;
      if (r.resumed) API.forge.echo("Shot " + (i + 1) + ": went on after frame " + r.resumed + " of " + r.frames + " from the run that was stopped");
      if (r.device === "cpu" && K.rivers()) issues.push("Flowing water shows its color and foam only on a graphics card. On the CPU it stays dark");
      if (r.device === "cpu" && wet.sea) issues.push("Light shafts, caustics and fine foam in the sea need a graphics card. On the CPU the sea moves but looks simpler");
      r.shown.forEach((id) => shown.add(id.split(".shard.")[0]));
      issues.push(...r.issues.map((x) => "Shot " + (i + 1) + ": " + x));
      done.push({ path: r.path, secs: r.secs, fade: only ? 0 : s.fade });
    });
    const moving = K.all.filter((p) => K.leaf(p) && p.ids && K.moves(p));
    if (!only && shown.size && moving.length && !moving.some((p) => p.ids.some((id) => shown.has(id)))) issues.push("nothing that moves is ever in the picture: " + [...new Set(moving.map((p) => p.name))].slice(0, 3).join(", ") + ". Point look at it");
    K.dry?.();
    if (!done.length) {
      const drop = [...(sim?.shards ?? []), ...wet.drop];
      if (drop.length) API.forge.call("mesh.delete", { ids: drop });
      return;
    }
    cut(dir, size, fps, done, { issues, device, hdr: !draft && !!cfg.hdr, drop: [...(sim?.shards ?? []), ...wet.drop] });
  };
  const cut = (dir, size, fps, done, more) => API.forge.call("film.cut", { path: dir + "/film.mp4", size, fps, shots: done, issues: [], ...more, sound: typeof cfg.sound === "string" ? { path: cfg.sound } : cfg.sound, ...K.posted() });
})();
