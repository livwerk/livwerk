"use strict";
(() => {
  const { Fr, Piece, Point, ONE } = K, { then } = K.affine, stamp = (t) => t.toFixed(5);
  class Seat extends Point {
    constructor(piece, p, n) {
      super(p, n);
      this.piece = piece;
    }
  }
  const spots = new WeakMap(), known = new Map();
  let seen = new Map(), turn = -1;
  const held = (q, p) => { for (let x = q; x; x = x.parent) { if (K.heldBy(x) || K.rideOf(x)) return true; if (x === p) break; } return false; };
  const faces = (q) => K.baseRows().filter((r) => !r.rig && q.ids?.some((id) => r.ids?.includes(id)));
  const soft = (q) => K.simSoft?.has(q);
  const bends = (q) => {
    if (soft(q)) return true;
    if (K.rowing || !K.playing() && !K.crew.size) return false;
    const rows = K.baseRows(), p = K.ownerOf(q);
    return rows.length > 0 && (!!K.crew.get(p)?.id && !held(q, p) || faces(q).length > 0);
  };
  const gap = (q, at) => { const { lo, hi } = K.box(q); return at.reduce((s, v, k) => s + Math.max(lo[k] - v, v - hi[k], 0) ** 2, 0); };
  K.onSkin = (piece, at, n) => {
    const l = K.leavesOf(piece).filter((q) => q.ids && !q.hidden && bends(q));
    return l.length ? new Seat(l.reduce((a, b) => (gap(b, at) < gap(a, at) ? b : a)), at, n) : null;
  };
  K.seatOf = (x) => {
    if (x instanceof Seat) return x;
    if (!x?.piece || x instanceof Piece || x instanceof K.Bone) return null;
    const had = spots.get(x);
    if (had && had.turn === K.turnOf()) return had.seat;
    const { p, n } = x.find(null), seat = K.onSkin(x.piece, p, n);
    spots.set(x, { turn: K.turnOf(), seat });
    return seat;
  };
  const put = (own, times, rows, i) => rows.forEach((r, k) => { const m = r[i]; own.set(stamp(times[k]), { m: [m.slice(0, 3), m.slice(3, 6), m.slice(6, 9)], t: m.slice(9) }); });
  const ask = (list, times) => {
    if (turn !== K.turnOf()) { turn = K.turnOf(); seen = new Map(); }
    const calls = new Map(), out = list.map((x) => {
      const q = x.piece, p = K.ownerOf(q), id = q.ids[0], { level, rows } = K.crew.get(p)?.id && !held(q, p) ? K.rowsFor(p) : { level: "", rows: [] }, key = id + level + x.p, own = seen.get(key) ?? seen.set(key, new Map()).get(key), need = times.filter((t) => !own.has(stamp(t)));
      known.set(id + x.p, x);
      if (!need.length) return own;
      const face = faces(q), name = (level && K.crew.get(p).id + level) + (face.length ? id : "") + need.length + stamp(need[0]), call = calls.get(name) ?? calls.set(name, { spots: [], into: [], rows: [...rows, ...face], need }).get(name);
      if (!call.into.includes(own)) { call.into.push(own); call.spots.push({ id, at: x.p }); }
      return own;
    });
    for (const { spots, into, rows, need } of calls.values()) { const { at } = engine.call("clip.seat", { spots, plays: JSON.parse(JSON.stringify(rows)), times: need }); into.forEach((own, i) => put(own, need, at, i)); }
    return out;
  };
  K.seatAt = (x, t) => { const d = ask([x], [t])[0].get(stamp(t)); return soft(x.piece) ? d : then(K.delta(x.piece, t), d ?? ONE); };
  const warm = K.warm;
  K.warm = (times) => { warm(times); if (known.size) ask([...known.values()], times); };
})();
