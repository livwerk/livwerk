"use strict";
(() => {
  const { Piece, Spot } = K;
  const LIVE = Symbol("live"), OUTER = ["parent", "key", "name", "hidden", "held", "guest", "first", "hung", "base", "placement", "placementData", "wiring", "locked", "added", "site", "laid", "placing", "frozen", "sim", "freed"];
  const keyed = K.keyed ??= [];
  const live = K.alive = (x) => x?.[LIVE] ?? x;
  const loaded = (p) => !Object.getOwnPropertyDescriptor(p, "kids")?.get;
  const own = (o) => Object.getOwnPropertyDescriptors(o);
  const strip = (o) => { for (const k of Reflect.ownKeys(o)) if (Object.getOwnPropertyDescriptor(o, k).configurable) delete o[k]; };
  const fill = (o, desc) => { for (const k of Reflect.ownKeys(desc)) if (Object.getOwnPropertyDescriptor(o, k)?.configurable !== false) Object.defineProperty(o, k, desc[k]); };
  const keep = (o, undo) => {
    const desc = own(o), proto = Object.getPrototypeOf(o), maps = keyed.map((m) => [m, m.has(o), m.get?.(o)]);
    undo.push(() => {
      Object.setPrototypeOf(o, proto);
      strip(o);
      fill(o, desc);
      for (const [m, had, v] of maps) had ? (m.set ? m.set(o, v) : m.add(o)) : m.delete(o);
    });
    return desc;
  };
  const forward = (from, to) => {
    strip(from);
    Object.setPrototypeOf(from, new Proxy(to, {
      get: (_, k) => {
        if (k === LIVE) return to;
        const v = Reflect.get(to, k, to);
        return typeof v === "function" && k !== "constructor" && !Object.hasOwn(to, k) ? (...a) => v.apply(to, a) : v;
      },
      set: (_, k, v) => Reflect.set(to, k, v, to),
    }));
  };
  const retire = (p, why) => {
    const name = K.say(p);
    strip(p);
    Object.setPrototypeOf(p, new Proxy(Piece.prototype, { get: (t, k) => {
      if (k === "gone" || k === "hidden") return true;
      if (k === LIVE || typeof k === "symbol") return Reflect.get(t, k);
      throw new Error(name + " no longer exists: " + why);
    } }));
  };
  const at = (rows, name) => rows.find(([, n]) => n === name) ?? (name.endsWith("#1") ? rows.find(([, n]) => n === name.slice(0, -2)) : name.includes("#") ? undefined : rows.find(([, n]) => n === name + "#1"));
  K.pieceAt = (top, path) => {
    let p = top;
    for (const name of path ? path.split(".") : []) {
      const hit = p.kind === "group" ? at(K.named(p.kids), name) : undefined;
      if (!hit) return { missing: name, in: p, names: p.kind === "group" ? K.named(p.kids).map(([, n]) => n) : [] };
      p = hit[0];
    }
    return { piece: p };
  };
  const named = (p) => (p.kind === "group" && loaded(p) ? K.named(p.kids) : []);
  const everyone = (p, out = []) => {
    out.push(p);
    if (loaded(p)) for (const k of p.kids) everyone(k, out);
    return out;
  };
  const match = (a, b, map, pairs, head) => {
    pairs.push([a, b]);
    if (a.kind !== "group" || !loaded(a) || b.kind !== "group") return;
    const rows = named(a), fresh = K.named(b.kids), met = new Set();
    for (const [p, n] of rows) {
      const path = head + n, to = path in map ? map[path] : undefined;
      if (to === null) continue;
      const hit = to ? K.pieceAt(pairs[0][1], to).piece : at(fresh, n)?.[0];
      if (!hit || met.has(hit) || hit.ids) continue;
      met.add(hit);
      match(p, hit, map, pairs, path + ".");
    }
  };
  const settle = (p) => {
    for (const q of everyone(p)) {
      if (loaded(q)) {
        q.kids.forEach((k, i) => { q.kids[i] = live(k); });
        q.kids.forEach((k) => { if (k.parent && live(k.parent) !== k.parent) k.parent = live(k.parent); });
        for (const s of Object.values(q.spots ?? {})) if (s.piece) s.piece = live(s.piece);
      }
      for (const k of ["base", "held", "twin"]) if (q[k]) q[k] = live(q[k]);
      if (q.game?.hinge?.lead) q.game = { ...q.game, hinge: { ...q.game.hinge, lead: { ...q.game.hinge.lead, piece: live(q.game.hinge.lead.piece) } } };
      if (q.wiring?.part) q.wiring = { ...q.wiring, part: live(q.wiring.part) };
      if (q.wires) q.wires = q.wires.map((l) => l.map(live));
      if (!loaded(q) || !q.mated) continue;
      const m = q.mated;
      for (const r of m.rules) r.ends = r.ends.map((x) => { if (x instanceof Spot && x.piece) x.piece = live(x.piece); return x instanceof Piece ? live(x) : x; });
      m.fixed = new Set([...m.fixed].map(live));
      m.made.forEach((v, k) => m.made.set(k, live(v)));
      m.now = null;
    }
  };
  K.graft = (host, next, { home, map = {}, undo, from, links }) => {
    const gone = everyone(host), old = new Set(gone), all = [...K.all], wires = [...K.links], pairs = [];
    undo.push(() => { K.all.splice(0, K.all.length, ...all.slice(0, from)); K.links.splice(0, K.links.length, ...wires.slice(0, links)); K.epoch++; });
    if (loaded(host) && gone.length > 1) next.kids;
    match(host, next, map, pairs, "");
    const stays = new Set(pairs.map(([a]) => a)), lost = gone.filter((p) => !stays.has(p)), twin = new Map();
    if (lost.length && Object.keys(map).length) for (const [p, l] of K.glance(() => K.everyPiece([host]))) {
      const path = l.slice(1).join("."), from = Object.keys(map).find((k) => map[k] !== null && (path === k || path.startsWith(k + "."))), to = from !== undefined && lost.includes(p) && K.pieceAt(next, map[from] + path.slice(from.length)).piece;
      if (to) twin.set(p, to);
    }
    const holder = (p) => { const labels = new Map(K.glance(() => K.everyPiece([host])).map(([q, l]) => [q, l.slice(1).join(".")])); for (let q = p; q; q = q.parent) if (labels.has(q)) return labels.get(q); return p.name; };
    for (const q of K.all.slice(0, from)) if (twin.has(q.base)) { const was = q.base; undo.push(() => { q.base = was; }); }
    for (const q of K.all.slice(0, from)) if (!old.has(q) && q.base && old.has(q.base) && !stays.has(q.base) && !twin.has(q.base)) throw new Error(K.say(q) + " rests on “" + holder(q.base) + "”, which the new part does not have. Available: " + K.named(next.kids).slice(0, 12).map(([, n]) => n).join(", ") + ". Move " + K.say(q) + " first, or name the counterpart with map: { " + JSON.stringify(holder(q.base)) + ": \"…\" }");
    const was = keep(host, undo), value = (k) => was[k]?.value;
    for (const [a] of pairs.slice(1)) keep(a, undo);
    for (const p of lost) keep(p, undo);
    K.graftRelations(pairs, { old, lost, twin, host, home, moved: value("how") !== home.how, undo, forward });
    for (const [a, b] of pairs) {
      const seen = a.watched, desc = own(b), lazy = !loaded(b), marks = keyed.map((m) => [m, m.has(b), m.get?.(b)]);
      strip(a);
      if (lazy) K.dress(b, a);
      else fill(a, desc);
      if (seen) a.watched = true;
      a.stamp = (was.stamp?.value ?? 0) + (b.stamp ?? 0) + 1;
      for (const [m, had, v] of marks) {
        m.delete(b);
        if (a === host && m.carry) m.carry(a, had ? v : undefined, home);
        else if (had) m.set ? m.set(a, v) : m.add(a);
        else m.delete(a);
      }
      forward(b, a);
    }
    for (const k of OUTER) if (was[k]) host[k] = value(k); else delete host[k];
    const fresh = host.how, turned = host.nudges;
    host.how = value("how") === home.how ? fresh : value("how");
    host.nudges = [...turned, ...value("nudges").slice(home.nudges)];
    host.size *= value("size") / home.size;
    host.flip = host.flip !== (value("flip") !== home.flip);
    for (const k of ["afloat", "through"]) if (value(k)) host[k] = true;
    if (value("tagged")) host.tagged = [...new Set([...(host.tagged ?? []), ...value("tagged")])];
    Object.assign(host, { fixed: null, ids: null });
    settle(host);
    const taken = new Set(pairs.map(([, b]) => b));
    K.all.splice(0, K.all.length, ...K.all.filter((p) => !taken.has(p) && !lost.includes(p)));
    K.links.splice(0, K.links.length, ...K.links.filter((l, i) => i >= links || !l.every((x) => old.has(x))).map((l) => l.map((x) => live(twin.get(x) ?? x))).filter((l) => l.every((x) => !lost.includes(x))));
    for (const p of lost) keyed.forEach((m) => m.delete(p));
    for (const p of lost) twin.has(p) ? forward(p, live(twin.get(p))) : retire(p, "the part that contained it was replaced");
    for (const q of K.all) if (q.base && twin.has(q.base)) q.base = live(q.base);
    K.touch(host.parent);
    K.epoch++;
    return host;
  };
})();
