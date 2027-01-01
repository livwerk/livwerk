"use strict";
(() => {
  const { V, X, Y, Z, Piece } = K;
  const say = (p, what) => K.say(p) + " " + what;
  const sideOf = (b, name) => { const x = b.by.get(name).head[0], mid = (b.role("hips") ?? b.l[0]).head[0]; return x >= mid ? 1 : -1; };
  const faceOf = (p, want) => K.facesOf(p).filter((n) => want.test(n));
  const parts = (p) => K.crew.get(p)?.hold.flatMap(([q]) => (q.kind === "group" ? [q, ...q.kids] : [q])) ?? [];
  const held = (v, d) => (v === undefined ? d : v === false ? 0 : v);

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
      const clip = (c) => K.poseClip(c.id, { [fore === upper ? upper : fore]: { about: Z, deg: o.wide ?? 26 } });
      const n = Math.ceil((long + rise) * 30), swing = Array.from({ length: n + 1 }, (_, i) => { const t = i / 30, k = Math.min(1, t / 0.2) * API.clamp((long + rise - t) / 0.25, 0, 1); return [at + rise * 0.6 + t, k * API.sind(360 * t / beat)]; });
      let made;
      K.actsOn({ kind: "raw", p, at: at + rise * 0.6, o: {}, row: (c) => ({ clip: made ??= clip(c), end: at + rise * 0.6 + long + rise, hold: 0, weight: swing }) });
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
      const p = K.crew.size ? K.ownerOf(this) : this, { at } = K.whenOf(o, "jump", 1), { lo, hi } = K.box(p), tall = hi[1] - lo[1], h = o.height ?? tall * 0.5, k = o.squash ?? 0.18, ready = 0.28, air = API.clamp(2 * Math.sqrt(2 * h / 9.81) * Math.max(1, Math.sqrt(0.5 / tall)), 0.28, 1.2), up = at + ready, down = up + air;
      if (!(h > 0)) throw new Error(say(p, "jump") + " height must be meters above zero, got " + JSON.stringify(o.height));
      const was = K.since;
      K.since = 0;
      try {
        API.keys(p, { stretch: [[at, 1], [at + ready * 0.7, 1 - k], [up + 0.04, 1 + k * 0.9], [up + air * 0.5, 1], [down - 0.03, 1 + k * 0.6], [down + 0.08, 1 - k * 1.15], [down + 0.24, 1 + k * 0.25], [down + 0.4, 1]] });
        API.go(p, { at: up, for: air, hop: h, ease: "linear", ...(o.to !== undefined && { to: o.to }), ...(o.spin !== undefined && { spin: o.spin }) });
      } finally {
        K.since = was;
      }
      return this;
    },
    grab(what, o = {}) {
      K.known(o, ["at", "for", "hand", "back", "pull", "by"], "grab");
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
      } finally {
        K.since = was;
      }
      return this;
    },
    release(what, o = {}) {
      if (!(what instanceof Piece)) throw new Error(K.say(this) + " release expects the part it holds: hero.release(cup, { at: 3 })");
      API.release(what, o);
      return this;
    },
  });
})();
