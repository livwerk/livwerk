"use strict";
(() => {
  const { V, Fr, Piece, Spot, Point } = K;
  const SAVED = ["ids", "gone", "whole", "shared", "refs", "tags", "gear"];
  const deep = (p) => (K.sealed(p) ? [p] : [p, ...p.kids.flatMap(deep)]);
  const within = (p) => (Object.getOwnPropertyDescriptor(p, "kids")?.get ? [] : p.kids.flatMap((k) => [k, ...within(k)]));
  K.tellOff = (name, a, who) => {
    try {
      return engine.call(name, a);
    } catch (e) {
      if (!(e instanceof EngineError)) throw e;
      throw new Error((who ? who + ": " : "") + e.detail + (e.hint ? ". " + e.hint : ""));
    }
  };
  K.glance = (fn) => {
    const was = K.fixing, l = K.fixing = [];
    try {
      return fn();
    } finally {
      K.fixing = was;
      l.forEach((p) => { p.fixed = null; });
    }
  };

  const raise = (p, key) => {
    const l = [p, ...p.kids.flatMap(deep)], was = l.map((q) => SAVED.map((k) => q[k])), copy = l.some((q) => q.kind === "mesh" && !q.own), put = l.filter((q) => q.kind === "mesh" && !q.own && q.ids).map((q) => [q, K.glance(() => q.world())]);
    const [quiet, shade, links, loaded, temps] = [K.quiet, K.shading, [...K.links], new Map(K.loaded), [...K.temps]];
    l.forEach((q) => SAVED.forEach((k) => { q[k] = undefined; }));
    if (copy) engine.call("__hold", "keep");
    [K.quiet, K.shading, K.feeling] = [true, false, true];
    try {
      for (const [q, f] of put) {
        const { id } = q.spec, turned = [0, 1, 2].map((i) => f.m.map((c) => c[i]));
        for (const step of [{ at: V.mul(f.t, -1) }, { rot: Fr.euler(turned) }, { scale: Fr.placed(f, q.stretch).scale.map((k) => 1 / k) }]) engine.call("mesh.move", { id, ...step });
      }
      K.raise(p, ({ ids, tags }) => engine.call("__feel", { op: "take", key, ids, names: tags.map(([r, rel]) => [r[0] + "|" + r[1] + "|" + r[2] + "#" + r[3], rel]), copy }));
    } finally {
      if (copy) {
        engine.call("__hold", "back");
        K.temps.splice(0, K.temps.length, ...temps);
      }
      [K.quiet, K.shading, K.loaded, K.feeling] = [quiet, shade, loaded, false];
      K.links.splice(0, K.links.length, ...links);
      l.forEach((q, i) => SAVED.forEach((k, j) => { q[k] = was[i][j]; }));
      l.filter((q) => K.sealed(q) && !q.ids).forEach((q) => within(q).forEach((k) => SAVED.forEach((f) => { k[f] = undefined; })));
    }
  };
  const bodyOf = (p) => {
    if (p.body?.stamp !== (p.stamp ?? 0) || !p.body) {
      const t = K.glance(() => K.tell(p)), { key, ready } = engine.call("__feel", { op: "has", desc: t.desc, objs: t.objs, unit: K.sealed(p) && p.seal.query === t.desc ? p.seal.unit : undefined });
      if (!ready) K.glance(() => raise(p, key));
      p.body = { stamp: p.stamp ?? 0, key };
    }
    if (p.body.epoch !== K.epoch) {
      const f = K.glance(() => p.world());
      Object.assign(p.body, { epoch: K.epoch, frame: { m: f.m, t: f.t, s: f.s, flip: f.flip } });
    }
    return p.body;
  };
  const whole = { name: "" };
  const field = () => {
    if (whole.epoch !== K.epoch || whole.count !== K.all.length) Object.assign(whole, { epoch: K.epoch, count: K.all.length, body: { key: K.trial(() => engine.call("__feel", { op: "scene" }).key), frame: Fr.ID } });
    return whole.body;
  };

  const point = (x, who) => {
    if (Array.isArray(x) && x.length === 3 && x.every(Number.isFinite)) return x;
    if (Array.isArray(x?.point)) return x.point;
    if (x instanceof Spot || x instanceof Point) return K.glance(() => x.find(null).p);
    if (x instanceof Piece) return K.glance(() => x.mid0.find(null).p);
    throw new Error(who + " expects [x, y, z], a part location or a previous query result, got " + JSON.stringify(x));
  };
  const hit = (who, r, names, more) => {
    const f = who === whole ? null : who.body.frame, h = { point: r.slice(0, 3), normal: r.slice(3, 6), ...more, piece: [who.name, names[r[7]]].filter(Boolean).join(".") };
    return Object.defineProperty(h, "of", { value: f && { piece: who, p: Fr.pointBack(f, h.point), n: Fr.dirBack(f, h.normal) } });
  };
  const several = (x) => Array.isArray(x) && !(x.length === 3 && x.every(Number.isFinite));
  const ask = (who, op, x, read, pick = (h) => h) => {
    const { key, frame } = who === whole ? field() : bodyOf(who), many = several(x);
    const { list, names } = K.tellOff("__feel", { op, key, frame, list: (many ? x : [x]).map(read) });
    const out = list.map((r) => pick(Array.isArray(r) ? hit(who, r, names, { distance: r[6] }) : r));
    return many ? out : out[0];
  };
  const low = (p) => {
    const { key, frame } = bodyOf(p), [lo, hi] = K.tellOff("__feel", { op: "bounds", key, frame: Fr.ID }), size = (hi[1] - lo[1]) * frame.s;
    return { size, world: [lo[1], hi[1]].map((y) => Fr.point(frame, [0, y, 0])[1]), local: (y) => (Fr.pointBack(frame, [frame.t[0], y, frame.t[2]])[1] - lo[1]) * frame.s };
  };
  const lost = (p, given, { height, azimuth = 0 }, { size, world, local }) => {
    const m = (x) => +x.toFixed(3), inside = height >= 0 && height <= size, may = given.space !== "world" && typeof given.height === "number" && given.height >= Math.min(...world) && given.height <= Math.max(...world) ? local(given.height) : null;
    return "Surface query missed " + K.say(p) + ": height " + m(height) + ", local range 0 … " + m(size) + " m from the lowest point; world range " + world.map(m).join(" … ") + " m. " +
      (may !== null && !inside ? "This looks like a world height. Use surface({ height: " + m(may) + ", azimuth: " + m(azimuth) + " }) or add space: \"world\"" : inside ? "Height is in range but this direction crosses a gap. Add reach: " + m(size * 0.05) + " or change azimuth" : "Use a height in range or \"50%\"");
  };
  const other = (x, who) => {
    if (!(x instanceof Piece)) throw new Error(who + " expects a part");
    const { key, frame } = bodyOf(x);
    return { key, frame };
  };
  const plain = (who, op, more) => {
    const { key, frame } = who === whole ? field() : bodyOf(who);
    return K.tellOff("__feel", { op, key, frame, ...more });
  };
  const known = (o, l, who) => {
    if (!o || Array.isArray(o) || typeof o !== "object") throw new Error(who);
    const odd = Object.keys(o).find((k) => !l.includes(k));
    if (odd) throw new Error(who + "; unknown " + odd);
    return o;
  };
  const ways = (me) => ({
    bounds() {
      const [min, max] = plain(me(this), "bounds");
      return { min, max, size: V.sub(max, min), center: V.mul(V.add(min, max), 0.5) };
    },
    raycast(ray) {
      return ask(me(this), "ray", ray, (r) => {
        known(r, ["origin", "direction", "far"], "Use raycast with { origin: [x, y, z], direction: [x, y, z] }");
        return { origin: point(r.origin, "raycast origin"), direction: r.direction, far: r.far };
      });
    },
    closestPoint(p) {
      return ask(me(this), "near", p, (x) => point(x, "closestPoint"));
    },
    normalAt(p) {
      return ask(me(this), "near", p, (x) => point(x, "normalAt"), (h) => h && h.normal);
    },
    contains(p) {
      return ask(me(this), "inside", p, (x) => point(x, "contains"));
    },
    surface(o) {
      const who = me(this), many = several(o), list = many ? o : [o], tall = low(who);
      const asked = list.map((x) => {
        const { space, miss, height, ...more } = known(x, ["height", "azimuth", "offset", "reach", "axis", "space", "hit", "miss"], "Use surface with { height: 1.2, azimuth: 45 }. Height is meters above the lowest point or \"50%\". Azimuth starts at the front and increases to screen left in degrees");
        if (space !== undefined && space !== "local" && space !== "world") throw new Error("surface space must be \"local\" (default, from lowest point) or \"world\" (scene height)");
        if (![undefined, "outermost", "innermost", "all"].includes(more.hit)) throw new Error("surface hit must be \"outermost\" (default), \"innermost\" or \"all\"");
        const h = typeof height === "string" ? K.amount(height, tall.size, "surface height") : space === "world" ? tall.local(height) : height;
        return { ...more, height: h };
      });
      const { key, frame } = bodyOf(who), got = K.tellOff("__feel", { op: "surface", key, frame, list: asked });
      const out = got.list.map((r, i) => {
        if (r === null) {
          K.missed = () => lost(who, list[i], asked[i], tall);
          if (list[i].miss === "error") throw new Error(K.missed());
          return null;
        }
        return Array.isArray(r[0]) ? r.map((x) => hit(who, x, got.names, { distance: x[6] })) : hit(who, r, got.names, { distance: r[6] });
      });
      return many ? out : out[0];
    },
    sampleSurface(o) {
      const who = me(this);
      known(o, ["count", "spacing", "seed"], "Use sampleSurface with { count: 200, seed: 1 } or { spacing: 0.05 }");
      const { list, names } = plain(who, "sample", o);
      return list.map((r) => hit(who, r, names));
    },
    volume() {
      return plain(me(this), "volume");
    },
    section(o) {
      return plain(me(this), "section", known(o, ["axis", "at"], "Use section with { axis: \"y\", at: 1.2 } (meters or \"50%\")"));
    },
  });
  Object.assign(Piece.prototype, ways((p) => p), {
    select(q = {}) {
      return K.selectIn(this, q);
    },
    distanceTo(x) {
      if (!(x instanceof Piece)) {
        const h = this.closestPoint(x);
        return { distance: h.distance, from: h.point, to: point(x, "distanceTo"), pieces: [h.piece] };
      }
      const r = plain(this, "gap", { other: other(x, "distanceTo") });
      return { distance: r.distance, from: r.from, to: r.to, pieces: [this, x].map((p, i) => [p.name, r.names[i]].filter(Boolean).join(".")) };
    },
    overlaps(x) {
      return plain(this, "overlap", { other: other(x, "overlaps") });
    },
  });
  const describePath = (path, joints = false) => {
    let p;
    try {
      p = API.scene.get(path);
    } catch (e) {
      if (e.message === "No part named " + path + " in the scene") return;
      throw e;
    }
    const info = API.scene.describe(p, joints ? { source: true, joints: true } : { source: true });
    if (info.source?.path === path) return info;
  };
  K.preview = ({ view, cell, path, pixels }) => {
    const out = { view, cell };
    if (path) {
      API.forge.view.sheet({ path, views: view.split(","), cell, aa: 1 });
      out.path = path;
    }
    if (!pixels.length) return out;
    const at = pixels.map((pixel) => pixel.map((n) => (n + 0.5) / cell));
    const { hits } = API.forge.view.pick({ view, at });
    if (hits.length !== pixels.length) throw new Error("view.pick result count does not match pixel count");
    const pieces = new Set(hits.map((h) => h?.piece)), cache = new Map();
    const describe = (name) => {
      if (!cache.has(name)) cache.set(name, describePath(name, pieces.has(name)));
      return cache.get(name);
    };
    const picks = pixels.map((pixel, i) => picked({ pixel }, hits[i], describe));
    return picks.length === 1 ? Object.assign(out, picks[0]) : { ...out, picks };
  };
  const picked = (out, hit, describe) => {
    if (!hit) return { ...out, status: "background" };
    const { id, nth, mat, piece } = hit;
    Object.assign(out, { id, nth, mat, piece });
    if (!piece) return { ...out, status: "unlabeled" };
    const info = describe(piece);
    if (!info) return { ...out, status: "unresolved" };
    const { joints, jointCount, jointsDeferred } = info;
    if (jointCount || jointsDeferred) Object.assign(out, { joints, jointCount, jointsDeferred });
    const { site, owner } = info.source;
    Object.assign(out, { status: "piece", site, owner });
    if (info.source.slot) out.slot = info.source.slot;
    if (info.relations) out.relations = info.relations;
    if (!owner?.path || !owner.part) return out;
    const model = owner.path === piece ? info : describe(owner.path);
    if (!model?.params || model.source.owner?.part !== owner.part || model.source.owner.path !== owner.path) return out;
    out.paramCount = model.paramCount;
    out.editable = Object.fromEntries(Object.entries(model.params).map(([k, { value, min, max, step, unit, of }]) =>
      [k, { value, min, max, step, unit, of }]));
    return out;
  };
  K.bodyOf = bodyOf;
  K.boundsAt = (p, frame) => K.tellOff("__feel", { op: "bounds", key: bodyOf(p).key, frame });
  K.ways = ways(() => whole);
})();
