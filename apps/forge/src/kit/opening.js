"use strict";
(() => {
  const { V, Fr, Piece } = K;
  const num = (x) => typeof x === "number" && Number.isFinite(x);
  const SIMPLE = ["hinge", "rail"], UNIT = { hinge: "degrees", rail: "m" };
  let direct;
  const bare = (name) => name.replace(/#[^.]*/g, "");
  const ends = ([lo, hi]) => {
    const closed = API.clamp(0, lo, hi), far = Math.abs(hi - closed) >= Math.abs(lo - closed) ? hi : lo;
    return { closed, far, near: far === hi ? lo : hi };
  };
  const shareOf = ({ closed, far, near }, value) => {
    const d = value - closed, side = (far - closed) * d >= 0 ? far : near;
    return Math.abs(side - closed) < 1e-12 ? 0 : side === far ? d / (far - closed) : -d / (near - closed);
  };
  const valueOf = ({ closed, far, near }, share) => (share >= 0 ? closed + (far - closed) * share : closed - (near - closed) * share);
  const tree = (p) => (p.kind !== "group" || K.sealed(p) && !p.seal.game ? [p] : [p, ...p.kids.flatMap(tree)]);
  const listed = (top) => {
    const list = tree(top), names = K.rels(top), out = [], taken = new Set();
    const nameOf = (q) => names.get(q) ?? names.get(K.inner(q)[0]);
    const add = (name, j) => {
      let key = name;
      for (let i = 2; taken.has(key); i++) key = name + (i > 2 ? "." + i : "." + j.kind);
      taken.add(key);
      out.push({ name: key, ...j, ...ends(j.range), get open() { return shareOf(this, this.value); } });
    };
    for (const q of list) {
      const at = q === top ? "" : nameOf(q);
      if (at === undefined) continue;
      for (const kind of SIMPLE) if (q.game?.[kind]) {
        const { side, range, value, press, endless, lead } = q.game[kind];
        add(at || q.name.replace(/[.#|]/g, "_"), { kind, side, unit: UNIT[kind], range: [...range], value: value ?? API.clamp(0, ...range), press, endless, driven: lead ? true : undefined, set: q.game[kind].set, piece: q });
      }
      if (!q.mated) continue;
      const rules = q.mated.rules.filter((r) => r.joint);
      if (!rules.length) continue;
      const now = q.joints();
      for (const r of rules) {
        const kind = r.kind === "hinge" ? "hinge" : "rail", driven = !r.range && q.mated.rules.some((g) => g.kind === "gear" && g.ends[1] === r.name);
        add([at, r.name].filter(Boolean).join("."), { kind, unit: UNIT[kind], range: r.range ? [...r.range] : kind === "rail" ? [-1, 1] : [-180, 180], value: now[r.name], set: q.mated.set?.has(r.name), piece: q, joint: r.name, driven: driven || undefined });
      }
    }
    return out;
  };
  K.jointsIn = (p) => K.glance(() => listed(p));
  const pick = (who, all, name) => {
    const exact = all.filter((j) => j.name === name), got = exact.length ? exact : all.filter((j) => { const a = bare(j.name), b = bare(name); return !name.includes("#") && (a === b || a.endsWith("." + b)); });
    if (got.length) return got;
    throw new Error(K.say(who) + " has no joint named " + name + (all.length ? ". Available: " + all.slice(0, 12).map((j) => j.name).join(", ") : ". Add .hinge(side, [min, max]) or .rail(direction, [min, max]) to the moving piece"));
  };
  Object.assign(K, { pickJoints: pick, openValue: valueOf });
  const put = (j, value, set = true) => {
    const q = j.piece;
    if (q.watched && !K.changing() && !q.ids) return void K.transact([q], () => put(j, value, set));
    if (j.joint !== undefined) {
      direct.call(q, { [j.joint]: value });
      (q.mated.set ??= new Set()).add(j.joint);
      return;
    }
    if (q.ids) throw new Error(K.say(q) + " is already built. Open it before rendering or build()");
    if (q.held || q.mated || q.guest) throw new Error(K.say(q) + " is positioned by assemble. Give assemble a { " + j.kind + ": […], range } rule for it instead of ." + j.kind);
    K.touch(q);
    if (Math.abs(value - j.closed) > 1e-12) q.afloat = true;
    q.fixed = null;
    if (set && q.game[j.kind].lead) throw new Error(K.say(q) + " is turned by " + K.say(q.game[j.kind].lead.piece) + ". Move that one");
    q.game = { ...q.game, [j.kind]: { ...q.game[j.kind], value, set } };
    for (const [p, ratio] of K.followers(q)) put({ piece: p, kind: "hinge", closed: 0 }, value * ratio, undefined);
  };
  K.openJoints = (who, entries) => {
    const all = K.jointsIn(who), jobs = entries.flatMap(([name, share]) => {
      if (!num(share) || share < -1 || share > 1) throw new Error(K.say(who) + " opened expects a share from 0 (closed) to 1 (fully open), got " + share + (num(share) ? ". For degrees or meters use .pose({ " + JSON.stringify(name ?? "joint") + ": " + share + " })" : ""));
      const list = name === undefined ? all.filter((j) => !j.driven && !j.press && !j.endless) : pick(who, all, name);
      if (!list.length) pick(who, all, "any");
      return list.map((j) => {
        if (j.endless) throw new Error(K.say(who) + " " + j.name + " turns endlessly and has no open position. Use .pose({ " + JSON.stringify(j.name) + ": degrees })");
        if (share < 0 && Math.abs(j.near - j.closed) < 1e-12) throw new Error(K.say(who) + " " + j.name + " opens in one direction only, range " + j.range.join(" … ") + " " + j.unit);
        return [j, valueOf(j, share)];
      });
    });
    jobs.forEach(([j, v]) => put(j, v));
    return who;
  };
  K.openState = (p) => Object.fromEntries(K.jointsIn(p).filter((j) => j.set).map((j) => [j.name, +j.open.toFixed(9)]));
  Piece.prototype.opened = function (a, b) {
    if (a === undefined) return Object.fromEntries(K.jointsIn(this).map((j) => [j.name, +j.open.toFixed(6)]));
    if (typeof a === "string") return K.openJoints(this, [[a, b]]);
    if (!num(a) && !K.isPlain(a)) throw new Error(K.say(this) + " expects .opened(0.6), .opened(\"drawer\", 0.6) or .opened({ drawer: 0.6 })");
    return K.openJoints(this, num(a) ? [[undefined, a]] : Object.entries(a));
  };
  K.jointMoves = (j, value) => K.glance(() => {
    const q = j.piece;
    if (j.joint !== undefined) {
      const rig = K.poser(q), frames = rig.at({ [j.joint]: value }, rig.frames);
      return frames ? rig.move(frames).map((f, i) => [rig.pieces[i], { m: f.m, t: f.t }]) : [];
    }
    const up = q.parent?.world() ?? Fr.ID, now = q.local(), rest = j.value ? K.jointFrame(q, now, -j.value, j.kind) : now;
    const f = Fr.then(Fr.then(up, K.jointFrame(q, rest, value, j.kind)), Fr.inv(Fr.then(up, now)));
    return [[q, { m: f.m, t: f.t }]];
  });
  K.constructors.push(() => {
    const proto = Piece.prototype, { pose, joints } = proto;
    direct = pose;
    proto.pose = function (o) {
      if (this.mated && Object.keys(o).every((k) => this.mated.rules.some((r) => r.joint && r.name === k))) {
        pose.call(this, o);
        for (const k of Object.keys(o)) (this.mated.set ??= new Set()).add(k);
        return this;
      }
      const all = K.jointsIn(this), jobs = Object.entries(o).flatMap(([name, v]) => pick(this, all, name).map((j) => {
        const [lo, hi] = j.range;
        if (!num(v) || v < lo - 1e-9 || v > hi + 1e-9) throw new Error(K.say(this) + " " + j.name + " accepts " + lo + " … " + hi + " " + j.unit + ", got " + v + (num(v) ? ", " + +(v < lo ? lo - v : v - hi).toFixed(6) + " " + j.unit + " beyond its range" : ""));
        return [j, v];
      }));
      jobs.forEach(([j, v]) => put(j, v));
      return this;
    };
    proto.joints = function () {
      return this.mated ? joints.call(this) : Object.fromEntries(K.jointsIn(this).map((j) => [j.name, +j.value.toFixed(6)]));
    };
  });
})();
