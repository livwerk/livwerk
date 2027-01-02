"use strict";
(() => {
  const { V, X, Y, Z, Piece } = K;
  const say = (p, what) => K.say(p) + " " + what;
  const sideOf = (b, name) => { const x = b.by.get(name).head[0], mid = (b.role("hips") ?? b.l[0]).head[0]; return x >= mid ? 1 : -1; };
  const faceOf = (p, want) => K.facesOf(p).filter((n) => want.test(n));
  const parts = (p) => K.crew.get(p)?.hold.flatMap(([q]) => (q.kind === "group" ? [q, ...q.kids] : [q])) ?? [];
  const held = (v, d) => (v === undefined ? d : v === false ? 0 : v);

  const upperOf = (p, b, hand) => K.limbOf(b, hand).root;
  const arms = (p, b) => ["R", "L"].map((s) => { try { return K.handOf(p, s, "jump"); } catch { return null; } }).filter((h) => h && !["hips", "chest"].includes(h)).map((h) => upperOf(p, b, h));
  const swing = (p, at, to, turns, weight) => {
    let made;
    K.actsOn({ kind: "raw", p, at, o: {}, row: (c) => ({ clip: made ??= K.poseClip(c.id, turns), end: to, hold: 0, weight }) });
  };
  const limber = (p, { at, up, down, k, ready }) => {
    const b = K.bodyBones(p, "jump"), hips = b.role("hips"), feet = b.l.filter((q) => /^foot/.test(q.role)).map((q) => q.name), end = down + 0.5;
    if (hips && feet.length) {
      const deep = k * 0.8 * (hips.head[1] - Math.min(...feet.map((n) => b.by.get(n).head[1]))), low = (d) => [0, 1, 2].map((i) => (i === 1 ? -d : 0));
      for (const [from, foot, most, gone] of [[at, at + ready * 0.72, 1, up + 0.03], [down - 0.02, down + 0.1, 1.15, down + 0.42]]) {
        K.actsOn({ kind: "pose", p, at: from, o: { for: foot - from, hold: 0.02, fade: gone - foot - 0.02 }, set: { [hips.name]: { shift: low(deep * most) } } });
        p.reach("here", { at: Math.max(from, from === at ? at : down), hand: feet, for: 0.02, hold: (from === at ? up - 0.03 : gone) - from - 0.02, back: 0.06 });
      }
    }
    const turns = Object.fromEntries(arms(p, b).map((n) => [n, { about: Z, deg: 42 * sideOf(b, n) }]));
    if (Object.keys(turns).length) swing(p, at, end, turns, K.dense(K.ramp([[at, 0], [at + ready * 0.75, -0.45], [up + 0.1, 0.9], [(up + down) / 2 + 0.05, 1], [down + 0.1, -0.35], [down + 0.3, 0.12], [end, 0]], "jump", "spline", Number)));
  };
  const carried = new Map();

  Object.assign(Piece.prototype, {
    wave(o = {}) {
      K.known(o, ["at", "for", "hand", "times", "wide"], "wave");
      const p = K.ownerOf(this), b = K.bodyBones(p, "wave"), hand = K.handOf(p, o.hand, "wave"), { bones, root } = K.limbOf(b, hand), chain = [hand];
      for (let i = 0; i < bones; i++) chain.unshift(b.by.get(chain[0]).in);
      const upper = root, fore = chain.length > 2 ? chain[1] : hand, s = sideOf(b, hand), { at } = K.whenOf(o, "wave", 0.35), rise = 0.35, times = o.times ?? 3, beat = 0.42, long = o.for ?? times * beat, pose = { [upper]: { aim: V.norm([s, 0.25, 0.2]) } };
      if (fore !== upper) {
        const u = b.by.get(upper), way = V.norm(V.sub(u.tail, u.head)), axis = V.cross(way, pose[upper].aim), deg = API.acosd(API.clamp(V.dot(way, pose[upper].aim), -1, 1));
        pose[fore] = { aim: V.turn(V.norm([s * 0.3, 1, 0.1]), V.norm(axis), -deg) };
      }
      const was = K.since;
      K.since = 0;
      try {
        K.actsOn({ kind: "pose", p, at, o: { for: rise, hold: long, fade: 0.45 }, set: pose });
      } finally {
        K.since = was;
      }
      const end = at + rise * 1.6 + long, n = Math.ceil((long + rise) * 30), beats = (lag) => Array.from({ length: n + 1 }, (_, i) => { const t = i / 30, k = Math.min(1, t / 0.2) * API.clamp((long + rise - t) / 0.25, 0, 1); return [at + rise * 0.6 + t, k * API.sind(360 * t / beat - lag)]; });
      swing(p, at + rise * 0.6, end, { [fore === upper ? upper : fore]: { about: Z, deg: o.wide ?? 26 } }, beats(0));
      const chest = b.role("chest") ?? b.role("spine"), rest = arms(p, b).filter((n) => n !== upper);
      const sway = { ...(chest && chest.name !== upper && { [chest.name]: { about: Z, deg: 2.5 } }), ...Object.fromEntries(rest.map((n) => [n, { about: Z, deg: 6 }])) };
      if (Object.keys(sway).length) swing(p, at + rise * 0.6, end, sway, beats(50));
      return this;
    },
    blink(o = {}) {
      K.known(o, ["at", "times", "every", "until"], "blink");
      const p = K.ownerOf(this), { at } = K.whenOf(o, "blink", 1), shapes = faceOf(p, /blink|(eye|lid).*clos|clos.*(eye|lid)/i), eyes = parts(p).filter((q) => /^(eye|lid)/i.test(q.name)), starts = [];
      if (!shapes.length && !eyes.length) throw new Error(say(p, "blink") + " finds no eyes. Make a face shape called blink, or name the eye parts eye and put them in hold: of the head bone. Shapes: " + (K.facesOf(p).join(", ") || "none"));
      const many = o.every ? Math.max(1, Math.floor(((o.until ?? 60) - at) / o.every)) : o.times ?? 1;
      for (let i = 0; i < many; i++) starts.push(at + (o.every ? i * o.every + (API.rand(i * 7.3 + K.all.indexOf(p)) - 0.5) * o.every * 0.35 * (i ? 1 : 0) : i * 0.28));
      const was = K.since;
      K.since = 0;
      try {
        const keys = (open, shut) => starts.sort((a, b) => a - b).flatMap((t) => [[t, open], [t + 0.07, shut], [t + 0.11, shut], [t + 0.2, open]]);
        if (shapes.length) API.keys(p, { face: Object.fromEntries(shapes.map((n) => [n, keys(0, 1)])) }, { ease: "inout" });
        else for (const q of eyes) API.keys(q, { grow: keys([1, 1, 1], [1.08, 0.1, 1]) }, { ease: "inout", about: "center" });
      } finally {
        K.since = was;
      }
      return this;
    },
    smile(o = {}) {
      K.known(o, ["at", "for", "hold", "amount", "fade"], "smile");
      const p = K.ownerOf(this), shapes = faceOf(p, /smile|happy|joy/i);
      if (!shapes.length) throw new Error(say(p, "smile") + " finds no face shape called smile. Make one: livwerk.shapekey.make({ id: mouth, name: \"smile\", brush: [{ kind: \"grab\", at: [0.03, 0.5, 0.1], radius: 0.03, offset: [0, 0.01, 0] }] }). Shapes: " + (K.facesOf(p).join(", ") || "none"));
      const { amount = 1, ...how } = o;
      API.face(p, Object.fromEntries(shapes.map((n) => [n, amount])), { for: 0.3, ...how });
      return this;
    },
    jump(o = {}) {
      K.known(o, ["at", "height", "to", "spin", "squash"], "jump");
      const p = K.crew.size ? K.ownerOf(this) : this, { at } = K.whenOf(o, "jump", 1), { lo, hi } = K.box(p), tall = hi[1] - lo[1], h = o.height ?? tall * 0.5, k = o.squash ?? 0.2, ready = 0.36, air = API.clamp(2 * Math.sqrt(2 * h / 9.81) * Math.max(1, Math.sqrt(0.5 / tall)), 0.28, 1.2), up = at + ready, down = up + air;
      if (!(h > 0)) throw new Error(say(p, "jump") + " height must be meters above zero, got " + JSON.stringify(o.height));
      const was = K.since;
      K.since = 0;
      try {
        API.keys(p, { stretch: [[at, 1], [at + ready * 0.72, 1 - k * 0.7], [up + 0.04, 1 + k * 0.9], [up + air * 0.5, 1], [down - 0.03, 1 + k * 0.6], [down + 0.09, 1 - k * 0.9], [down + 0.28, 1 + k * 0.2], [down + 0.46, 1]] });
        if (K.crew.has(p) && k > 0) limber(p, { at, up, down, k, ready });
        API.go(p, { at: up, for: air, hop: h, ease: "linear", ...(o.to !== undefined && { to: o.to }), ...(o.spin !== undefined && { spin: o.spin }) });
      } finally {
        K.since = was;
      }
      return this;
    },
    grab(what, o = {}) {
      K.known(o, ["at", "for", "hand", "back", "pull", "carry"], "grab");
      const p = K.ownerOf(this), x = typeof what === "string" ? API.scene.get(what) : what, q = x instanceof Piece ? x : x?.piece;
      if (!(q instanceof Piece)) throw new Error(say(p, "grab") + " expects a part or a location on it: hero.grab(cup, { at: 1 })");
      const { at, len } = K.whenOf(o, "grab", 0.5), hand = K.handOf(p, o.hand, "grab"), was = K.since;
      K.since = 0;
      try {
        const pull = o.pull ?? 1, feet = K.bodyBones(p, "grab").l.filter((b) => /^foot/.test(b.role)).map((b) => b.name);
        if (pull && feet.length && !K.walking(p, at, at + len)) p.reach("here", { at, hand: feet, hold: len + 0.1, back: o.back ?? 0.5 });
        p.reach(x, { at, for: len, hand, hold: 0.08, back: o.back ?? 0.5, pull });
        K.freezeLast(at + len - 1e-4, q);
        API.attach(q, p.bone(hand), { at: at + len });
        const b = K.bodyBones(p, "grab"), chest = b.role("chest") ?? b.role("spine") ?? b.role("hips");
        if (chest && o.carry !== false && !K.limbOf(b, hand).bow) {
          const { lo, hi } = K.box(p), up = b.by.get(K.limbOf(b, hand).root).head, arm = V.len(V.sub(b.by.get(hand).tail, up)), s = sideOf(b, hand);
          p.reach(p.bone(chest.name, 0).slide({ [s > 0 ? "left" : "right"]: Math.abs(up[0] - chest.head[0]) + arm * 0.25, up: up[1] - chest.head[1] - arm * 0.35, front: Math.max(hi[2] - chest.head[2], 0) * 0.5 + arm * 0.45 }), { at: at + len + 0.08, for: o.back ?? 0.5, hand, hold: true });
          carried.set(q, K.lastGoal());
        }
      } finally {
        K.since = was;
      }
      return this;
    },
    tilt(o = {}) {
      K.known(o, ["at", "for", "hold", "back", "to", "deg"], "tilt");
      const p = K.ownerOf(this), b = K.bodyBones(p, "tilt"), { at, len } = K.whenOf(o, "tilt", 0.18), head = b.role("head"), to = o.to ?? "left", deg = o.deg ?? 24;
      if (!head) throw new Error(say(p, "tilt") + " needs a bone called head. Bones: " + b.l.map((q) => q.name).join(", "));
      if (to !== "left" && to !== "right") throw new Error(say(p, "tilt") + " to must be \"left\" or \"right\", got " + JSON.stringify(to));
      swing(p, at, at + len + held(o.hold, 0.9) + (o.back ?? 0.22), { [head.name]: { about: p.world().m[2], deg: to === "left" ? -deg : deg } }, K.dense(K.ramp([[at, 0], [at + len, 1], [at + len + held(o.hold, 0.9), 1], [at + len + held(o.hold, 0.9) + (o.back ?? 0.22), 0]].filter((k, i, l) => !i || k[0] > l[i - 1][0]).map(([t, v]) => [t - K.since, v]), "tilt", "inout", Number), 1 / 60));
      return this;
    },
    shake(o = {}) {
      K.known(o, ["at", "for", "deg", "beat"], "shake");
      const p = K.ownerOf(this), b = K.bodyBones(p, "shake"), { at, len } = K.whenOf(o, "shake", 0.8), deg = o.deg ?? 20, beat = o.beat ?? 0.14, n = Math.ceil(len * 120), feet = b.l.filter((q) => /^foot/.test(q.role)).map((q) => q.name);
      if (!(deg > 0) || !(beat > 0)) throw new Error(say(p, "shake") + " deg and beat must be positive: shake({ at: 1, deg: 20, beat: 0.14 })");
      const was = K.since;
      K.since = 0;
      try {
        if (feet.length && !K.walking(p, at, at + len)) p.reach("here", { at, hand: feet, for: 0.02, hold: len, back: 0.1 });
        [["hips", 0.45, 0], ["chest", 0.55, 60], ["head", 1, 130]].forEach(([role, share, lag]) => {
          const q = b.role(role);
          if (!q) return;
          const wave = Array.from({ length: n + 1 }, (_, i) => { const t = i / 120, u = t / len; return [at + t, API.sind(API.clamp(u, 0, 1) * 180) ** 0.7 * API.sind(360 * t / beat - lag)]; });
          swing(p, at, at + len, { [q.name]: { about: Y, deg: deg * share } }, wave);
        });
      } finally {
        K.since = was;
      }
      return this;
    },
    peck(what, o = {}) {
      K.known(o, ["at", "times", "beat", "hand"], "peck");
      const p = K.ownerOf(this), { at } = K.whenOf(o, "peck", 1), times = o.times ?? 2, beat = o.beat ?? 0.42, hand = K.handOf(p, o.hand ?? "mouth", "peck"), feet = K.bodyBones(p, "peck").l.filter((q) => /^foot/.test(q.role)).map((q) => q.name), was = K.since;
      if (!(times >= 1) || !(beat > 0.1)) throw new Error(say(p, "peck") + " times must be 1 or more and beat above 0.1 seconds");
      K.since = 0;
      try {
        if (feet.length) p.reach("here", { at, hand: feet, for: 0.02, hold: times * beat, back: 0.15 });
        for (let i = 0; i < times; i++) p.reach(what, { at: at + i * beat, for: beat * 0.38, hand, hold: 0.02, back: beat * 0.55, pull: 1, ease: "in" });
      } finally {
        K.since = was;
      }
      return this;
    },
    release(what, o = {}) {
      if (!(what instanceof Piece)) throw new Error(K.say(this) + " release expects the part it holds: hero.release(cup, { at: 3 })");
      const goal = carried.get(what);
      if (goal) { goal.hold = Math.max(0, (o.at ?? 0) + K.since - goal.at - goal.len); carried.delete(what); K.renew(); }
      API.release(what, o);
      return this;
    },
  });
})();
