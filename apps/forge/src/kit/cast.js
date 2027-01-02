"use strict";
(() => {
  const { V, Fr, Piece, Spot, Point } = K;
  const crew = new Map(), list = [], BONE = ["at", "on", "to", "hold"];
  const holds = new Map();
  let turn = 0, baked = null, poses = new Map(), wanted = new Map();
  const call = (n, a) => K.tellOff(n, JSON.parse(JSON.stringify(a)));
  const where = (x) => K.glance(() => K.spot(x, "mid0").find(null).p);
  const spec = (p) => (p.kind === "mesh" && !p.own ? [p.spec.id] : p.kind === "mesh" && p.spec?.id && p.scan ? [p.spec.id] : []);
  const sources = (p) => K.leavesOf(p).flatMap((q) => q.ids ?? spec(q));
  const fresh = () => { baked = null; turn++; K.turnover(); };

  API.rig = (who, bones, o = {}) => {
    const USE = "rig expects a part and its bones, parents first: rig(body, { hips: [0, 0.5, 0], head: { on: \"hips\", at: [0, 0.9, 0] } })";
    if (!(who instanceof Piece) || !K.isPlain(bones) || !Object.keys(bones).length) throw new Error(USE);
    K.known(o, ["soft", "wear"], "rig");
    const wear = K.flat(o.wear).flatMap(K.leavesOf);
    for (const q of wear) if (!K.within(q, who)) throw new Error("rig wear expects parts inside " + K.say(who) + ", such as a shirt over the body, got " + K.say(q));
    if (crew.has(who)) throw new Error(K.say(who) + " already has bones");
    K.touch(who);
    const id = K.unique("rig." + who.name), names = Object.keys(bones), hold = [], rows = names.map((name, i) => {
      const raw = bones[name], b = K.isPlain(raw) && !raw.point ? raw : { at: raw };
      K.known(b, BONE, "rig bone " + name);
      if (b.at === undefined) throw new Error("rig bone " + name + " needs at: where the joint is");
      if (i && b.on === undefined) throw new Error("rig bone " + name + " needs on: the bone it grows from, e.g. { on: \"" + names[0] + "\", at: … }");
      if (b.on !== undefined && !names.slice(0, i).includes(b.on)) throw new Error("rig bone " + name + " is on " + b.on + ", which " + (names.includes(b.on) ? "comes later. List parents first" : "does not exist. Bones so far: " + names.slice(0, i).join(", ")));
      for (const q of K.flat(b.hold)) {
        if (!(q instanceof Piece)) throw new Error("rig bone " + name + " hold expects parts that ride on the bone without bending");
        hold.push([q, name]);
      }
      return { name, parent: b.on, head: where(b.at), ...(b.to !== undefined && { tail: where(b.to) }) };
    });
    call("rig.make", { id, bones: rows });
    for (const [q, bone] of hold) {
      holds.set(q, new K.Bone(who, bone, [0, 0, 0]));
      K.leavesOf(q).filter((x) => x.through).forEach((x) => { x.slight = true; });
    }
    crew.set(who, { id, hold, wear, soft: API.clamp(o.soft ?? 0.5, 0, 1), info: call("clip.find", { ids: [], rig: id }) });
    fresh();
    return who;
  };
  const owner = (p) => { for (let q = p; q; q = q.parent) if (crew.has(q)) return q; return p; };
  const info = (p) => {
    const c = crew.get(p);
    if (c?.info) return c.info;
    const r = call("clip.find", { ids: sources(p) });
    if (r.rigs.length > 1) throw new Error(K.say(p) + " contains " + r.rigs.length + " characters. Name one of them");
    if (r.rig) crew.set(p, { id: null, from: r.rig, hold: [], info: r });
    return r;
  };
  const boned = (p, who) => {
    const r = info(p);
    if (!r.rig) throw new Error(K.say(p) + " has no bones, so " + who + " cannot move it. Add them with rig(…), or import a model that has a skeleton");
    return r;
  };
  const near = (l, n) => l.filter((x) => x.toLowerCase().includes(n.toLowerCase()) || n.toLowerCase().includes(x.toLowerCase()));
  const check = (p, n, who) => {
    const all = boned(p, who).bones.map((b) => b.name);
    if (!all.includes(n)) throw new Error(K.say(p) + " has no bone " + n + ". " + (near(all, n).length ? "Did you mean " + near(all, n).slice(0, 3).join(" or ") + "?" : "Bones: " + all.join(", ")));
    return n;
  };
  Piece.prototype.bone = function (name, along = 1) {
    if (!(along >= 0 && along <= 1)) throw new Error(K.say(this) + " bone expects how far along it, 0 (the joint) to 1 (the tip), got " + JSON.stringify(along));
    const p = owner(this), b = boned(p, "bone").bones.find((x) => x.name === check(p, name, "bone")), k = crew.get(p).from ? K.glance(() => p.world()) : null, at = V.mix(b.head, b.tail, along);
    return new K.Bone(p, name, k ? Fr.point(k, at) : at);
  };

  const COMMON = ["at", "for", "hold", "fade", "layer", "ease", "weight"], PLAY = [...COMMON, "loop", "speed", "from", "bones", "add", "by"];
  const time = (v, who, zero) => {
    if (!Number.isFinite(v) || v < 0 || !zero && v === 0) throw new Error(who + " must be " + (zero ? "zero or more" : "positive") + " seconds, got " + JSON.stringify(v));
    return v;
  };
  const base = (p, o, who) => ({ p, at: (o.at === undefined ? 0 : time(o.at, who + " at", true)) + K.since, o, ease: o.ease });
  const one = (who, use) => {
    const l = K.cast(who, use);
    return [...new Set(l.map(owner))];
  };
  API.play = (who, clip, o = {}) => {
    K.known(o, PLAY, "play");
    for (const p of one(who, "play expects a character, then a clip name: play(hero, \"walk\", { loop: true })")) {
      const tree = K.isPlain(clip), say = K.say(p) + " play";
      if (!tree && typeof clip !== "string") throw new Error(say + " expects a clip name, or clips by value: { 0: \"idle\", 1: \"walk\", 3: \"run\" } with by: [[0, 0], [2, 3]]");
      if (tree && (o.by === undefined || Object.keys(clip).length < 2 || Object.keys(clip).some((k) => !Number.isFinite(+k)))) throw new Error(say + " blends clips by value: play(hero, { 0: \"idle\", 1: \"walk\" }, { by: [[0, 0], [2, 1]] })");
      const all = (tree ? Object.entries(clip).map(([k, n]) => [+k, n]).sort((a, b) => a[0] - b[0]) : [[0, clip]]).map(([k, n]) => [k, n, call("clip.find", { ids: sources(p), rig: info(p).rig ?? undefined, name: n }).clip]);
      if (all.some((c) => c[2].bones.length)) boned(p, "play");
      const bones = o.bones === undefined ? undefined : K.flat(o.bones).map((n) => check(p, n, "play bones"));
      for (const k of ["for", "fade"]) if (o[k] !== undefined) time(o[k], say + " " + k, k === "fade");
      if (o.speed !== undefined && !(Number.isFinite(o.speed) && o.speed)) throw new Error(say + " speed is a factor like 1.5, or -1 to play backwards");
      list.push({ kind: "play", ...base(p, o, say), clips: all, tree, bones, by: tree ? (typeof o.by === "number" ? [[0, o.by]] : K.dense(K.ramp(o.by, say + " by", o.ease))) : undefined });
    }
    fresh();
    return who;
  };
  API.pose = (who, bones, o = {}) => {
    K.known(o, COMMON, "pose");
    if (!K.isPlain(bones) || !Object.keys(bones).length) throw new Error("pose expects bones and where they swing: pose(hero, { armR: { up: 60 }, head: { spin: 20 } }, { at: 1, for: 0.4 })");
    for (const p of one(who, "pose expects a character first: pose(hero, { head: { front: 20 } })")) {
      const set = Object.fromEntries(Object.entries(bones).map(([n, v]) => {
        const say = K.say(p) + " pose " + check(p, n, "pose");
        if (!K.isPlain(v)) throw new Error(say + " expects { front: 30, spin: 10 } in degrees");
        const { spin, shift, grow, ...words } = v;
        return [n, { spin: spin === undefined && !Object.keys(words).length ? undefined : spin ?? 0, turn: K.wordsOf(words, say).map(([word, to, deg]) => ({ word, to, deg: Number(deg) })), shift: shift && K.offset(shift, () => 0, say + " shift"), grow: grow === undefined ? undefined : K.sized(grow, say) }];
      }).map(([n, v]) => [n, v.turn.length || v.spin !== undefined ? v : { ...v, turn: undefined }]));
      list.push({ kind: "pose", ...base(p, o, "pose"), set });
    }
    fresh();
    return who;
  };
  const faced = (p, names, who) => {
    const all = call("clip.find", { ids: sources(p) }).faces, odd = names.find((n) => !all.includes(n));
    if (odd) throw new Error(K.say(p) + " has no face shape " + odd + (all.length ? ". Available: " + all.join(", ") : ". Make one first: livwerk.shapekey.make({ id: head, name: \"" + odd + "\", brush: [ … ] })"));
  };
  API.face = (who, set, o = {}) => {
    K.known(o, COMMON, "face");
    if (!K.isPlain(set) || !Object.values(set).every(Number.isFinite)) throw new Error("face expects shapes and how much, 0 to 1: face(hero, { smile: 1 }, { at: 1, for: 0.3 })");
    for (const p of one(who, "face expects a character first: face(hero, { smile: 1 })")) {
      faced(p, Object.keys(set), "face");
      list.push({ kind: "face", ...base(p, o, "face"), keys: Object.fromEntries(Object.entries(set).map(([n, v]) => [n, [[0, v]]])) });
    }
    fresh();
    return who;
  };
  K.faceKeys = (p, set, ease) => {
    const q = owner(p), f = Object.entries(set).map(([n, l]) => [n, K.ramp(l, K.say(p) + " keys face " + n, ease, Number)]), from = Math.min(...f.map(([, g]) => g.from));
    faced(q, Object.keys(set), "keys");
    list.push({ kind: "keys", p: q, at: from, o: {}, to: Math.max(...f.map(([, g]) => g.to)), keys: Object.fromEntries(f.map(([n, g]) => [n, K.dense(g).map(([t, v]) => [t - from, v])])) });
    fresh();
  };

  const bind = (p, c) => {
    if (c.ready) return;
    c.ready = true;
    const held = new Set(c.hold.flatMap(([q]) => K.leavesOf(q).flatMap((x) => x.ids ?? []))), rides = (q) => { for (let x = q; x && x !== p; x = x.parent) if (K.rideOf(x)) return true; return false; }, later = new Set(c.wear), skin = [];
    for (const q of K.leavesOf(p)) if (!later.has(q) && !rides(q)) for (const id of q.ids ?? []) {
      if (c.from) {
        c.id ??= K.unique("rig." + p.name);
        c.place = Fr.placed(q.world(), q.stretch);
        call("clip.wear", { id, rig: c.from, into: c.id, ...c.place });
      } else if (!held.has(id) && skin.push([q, id])) call("rig.skin", { id, rig: c.id, thick: true, falloff: API.lerp(10, 2, c.soft), diffuse: Math.round(API.lerp(0, 6, c.soft)), smooth: Math.round(API.lerp(2, 18, c.soft)) });
    }
    for (const q of later) for (const id of q.ids ?? []) {
      const mid = K.box(q), far = ([x]) => { const b = K.box(x); return [0, 1, 2].reduce((s, k) => s + Math.abs(b.lo[k] + b.hi[k] - mid.lo[k] - mid.hi[k]) - (b.hi[k] - b.lo[k]), 0); }, from = skin.reduce((a, b) => (a && far(a) <= far(b) ? a : b), null);
      if (!from) throw new Error("rig wear needs a body under " + K.say(q) + " to copy its bending from. Leave at least one part out of wear and hold");
      const r = call("rig.copy", { from: from[1], id });
      if (r.farthest_mm > 60) engine.call("__warn", K.say(q) + " is up to " + (r.farthest_mm / 10).toFixed(1) + " cm away from " + K.say(from[0]) + ", which it bends with. Fit it closer, or rig wear may pull it oddly");
    }
  };
  const fitted = new Map();
  const clipFor = (p, c, clip) => {
    if (!clip.bones.length || clip.rig === c.id) return { id: clip.id };
    const key = clip.id + ">" + c.id;
    if (fitted.has(key)) return fitted.get(key);
    const id = K.unique("~" + key);
    let keyed;
    if (clip.rig === c.from) call("clip.shift", { id, from: clip.id, rig: c.id, ...c.place });
    else {
      const r = call("clip.retarget", { id, from: clip.id, to: c.id });
      keyed = r.pairs.filter(([s]) => clip.bones.includes(s)).map(([, d]) => d);
      const lost = clip.bones.filter((b) => !r.pairs.some(([s]) => s === b));
      if (lost.length) engine.call("__warn", K.say(p) + " play " + clip.id + ": no matching bone for " + lost.slice(0, 6).join(", ") + (lost.length > 6 ? " …" : "") + ", so those parts stay still");
    }
    fitted.set(key, { id, keyed });
    return fitted.get(key);
  };
  const bake = () => {
    for (const [p, c] of crew) bind(p, c);
    const layers = new Map(), out = [], first = new Set();
    for (const x of list) if (x.kind === "play" && x.o.layer !== undefined && !layers.has(x.o.layer)) layers.set(x.o.layer, layers.size + 10);
    [...list].sort((a, b) => a.at - b.at).forEach((x, i) => {
      const { p, o, at } = x, c = crew.get(p), ids = K.leavesOf(p).flatMap((q) => q.ids ?? []), row = { ids, rig: c?.id, at, ease: o.ease === "spline" ? undefined : o.ease, weight: o.weight === undefined || typeof o.weight === "number" ? o.weight : K.dense(K.ramp(o.weight, "weight", "spline", Number)) };
      if (x.kind === "raw") {
        const { at: _, ...more } = x.row(c);
        Object.assign(row, { layer: 1500, add: true, own: true }, more);
        x.end = row.end;
      } else if (x.kind === "play") {
        const low = o.layer === undefined, slot = p.name + "|" + (o.layer ?? "") + K.all.indexOf(p), lead = low && !first.has(slot) && !o.add, { secs } = x.clips[0][2], once = (secs - (o.from ?? 0)) / Math.abs(o.speed ?? 1), fade = o.fade ?? 0.25;
        first.add(slot);
        const end = o.for !== undefined ? at + o.for : o.loop === true || x.tree ? undefined : at + once * (typeof o.loop === "number" ? o.loop : 1);
        Object.assign(row, { layer: o.add && low ? 1500 : low ? 0 : layers.get(o.layer), end, hold: o.hold ?? (low && !o.add), fade: [o.fade === undefined && lead ? 0 : fade, fade], loop: !!o.loop || x.tree, speed: o.speed, from: o.from, add: o.add, bones: x.bones && wing(p, x.bones) });
        x.end = end ?? at + secs;
        if (x.tree) Object.assign(row, { by: x.by, tree: x.clips.map(([k, , clip]) => [k, clipFor(p, c, clip).id]) });
        else {
          const { id, keyed } = clipFor(p, c, x.clips[0][2]);
          row.clip = id;
          if (keyed && (!low || o.add)) row.bones = row.bones ? row.bones.filter((b) => keyed.includes(b)) : keyed;
        }
      } else if (x.kind === "pose") {
        x.clip ??= (() => { const id = K.unique("~pose"); call("clip.hold", { id, rig: c.id, bones: x.set }); return id; })();
        const len = o.for ?? 0.4;
        Object.assign(row, { clip: x.clip, layer: 1000, own: true, end: at + len, hold: o.hold ?? true, fade: [len, o.fade ?? len] });
        x.end = at + len;
      } else {
        x.clip ??= (() => {
          const id = K.unique("~face");
          for (const obj of ids) { const have = call("clip.find", { ids: [obj] }).faces, keys = Object.entries(x.keys).filter(([n]) => have.includes(n)); if (keys.length) call("clip.morph", { id, obj, add: true, keys: Object.fromEntries(keys) }); }
          return id;
        })();
        const len = x.kind === "keys" ? 0 : o.for ?? 0.2;
        Object.assign(row, { clip: x.clip, rig: "", layer: x.kind === "keys" ? 2000 : 1001, own: true, end: x.to ?? at + len, hold: o.hold ?? true, fade: [len, o.fade ?? len] });
        x.end = x.to ?? at + len;
      }
      if (row.hold === false) row.hold = 0;
      out.push(row);
    });
    return JSON.parse(JSON.stringify(out));
  };
  const wing = (p, names) => {
    const l = boned(p, "play").bones, on = new Set(names);
    for (const b of l) if (on.has(b.in)) on.add(b.name);
    return [...on];
  };
  K.playing = () => list.length > 0;
  K.playList = () => K.baseRows() && list.filter((x) => x.kind !== "raw").map((x) => ({ who: x.p, what: x.kind, at: x.at, ...(Number.isFinite(x.end) && x.o.loop !== true && { to: x.end }), ...(x.clips && { clip: x.clips.map((c) => c[1]).join(", ") }), ...(x.set && { bones: Object.keys(x.set) }), ...(x.keys && { shapes: Object.keys(x.keys) }), ...(x.o.layer && { layer: x.o.layer }), ...(x.o.loop && { loop: x.o.loop }) }));
  K.rigged = (q) => { for (let p = q; p && crew.size + list.length; p = p.parent) if (crew.has(p) || list.some((x) => x.p === p)) return true; return false; };
  K.playEnd = () => list.reduce((m, x) => Math.max(m, x.end ?? x.to ?? x.at + (x.o.for ?? 1)), 0);
  K.walking = (p, a, b) => list.some((x) => x.kind === "play" && x.p === p && x.o.layer === undefined && x.at < b && (x.o.for === undefined || x.at + x.o.for > a));
  K.castOf = (p) => { const q = owner(p), c = crew.get(q); return c && { who: q, ...c }; };
  const stamp = (t) => t.toFixed(5), thrown = new Map();
  K.simAt = (p, t) => {
    if (!thrown.has(p) || thrown.turn !== K.simmed) { if (thrown.turn !== K.simmed) thrown.clear(); thrown.turn = K.simmed; thrown.set(p, new Map()); }
    const own = thrown.get(p), id = K.simmed.get(p);
    if (!own.has(stamp(t))) drift([t], p, id, own);
    return own.get(stamp(t));
  };
  const drift = (times, p, id, own) => engine.call("clip.motion", { ids: [id], times })[0]?.forEach((m, i) => own.set(stamp(times[i]), { m: [m.slice(0, 3), m.slice(3, 6), m.slice(6, 9)], t: m.slice(9) }));
  const seat = (key) => poses.get(key) ?? poses.set(key, new Map()).get(key);
  const look = (key, rows, rig, times) => {
    const names = [...(wanted.get(rig) ?? [])], own = seat(key), need = names.length ? times.filter((t) => !own.has(stamp(t))) : [];
    if (need.length) call("clip.bones", { plays: rows, rig, bones: names, times: need }).at.forEach((row, i) => own.set(stamp(need[i]), new Map(row.map((m, j) => [names[j], { m: [m.slice(0, 3), m.slice(3, 6), m.slice(6, 9)], t: m.slice(9) }]))));
    return own;
  };
  K.warm = (times) => {
    for (const [p, own] of thrown) { const need = times.filter((t) => !own.has(stamp(t))); if (need.length && K.simmed.has(p)) drift(need, p, K.simmed.get(p), own); }
    for (const [p, c] of crew) if (c.id && wanted.has(c.id)) { const { level, rows } = K.rowsFor(p); look(c.id + level, rows, c.id, times); }
  };
  K.boneAt = (p, bone, t) => {
    if (poses.turn !== turn) { poses = new Map(); poses.turn = turn; }
    K.baseRows();
    const rig = crew.get(p).id;
    if (!wanted.get(rig)?.has(bone)) { wanted.set(rig, new Set([...(wanted.get(rig) ?? []), bone])); poses = new Map(); poses.turn = turn; }
    const { level, rows } = K.rowsFor(p);
    return look(rig + level, rows, rig, [t]).get(stamp(t)).get(bone);
  };
  K.baseRows = () => {
    if (baked) return baked;
    K.rowing = true;
    try { baked = bake(); } finally { K.rowing = false; }
    for (const c of crew.values()) if (c.id) wanted.set(c.id, new Set([...(wanted.get(c.id) ?? []), ...c.hold.map(([, b]) => b)]));
    return baked;
  };
  K.heldBy = (q) => holds.get(q);
  K.heldIds = () => [...crew.values()].flatMap((c) => c.hold.flatMap(([q, bone]) => K.leavesOf(q).filter((x) => { for (let y = x; y && y !== q.parent; y = y.parent) if (K.busy(y)) return false; return K.carrier(x) === x.parent || K.within(x, q); }).flatMap((x) => (x.ids ?? []).map((id) => [id, c.id, bone]))));
  Object.assign(K, { crew, ownerOf: owner, bonesOf: (p, who) => boned(p, who).bones, facesOf: (p) => call("clip.find", { ids: sources(p) }).faces, actsOn: (x) => { list.push(x); fresh(); }, renew: fresh, turnOf: () => turn, poseClip: (rig, bones) => { const id = K.unique("~pose"); call("clip.hold", { id, rig, bones }); return id; } });
})();
