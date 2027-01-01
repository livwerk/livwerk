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
  const ask = (x, times) => {
    if (turn !== K.turnOf()) { turn = K.turnOf(); seen = new Map(); }
    const q = x.piece, c = K.crew.get(K.ownerOf(q)), { level, rows } = c?.id && !held(q, K.ownerOf(q)) ? K.rowsFor(K.ownerOf(q)) : { level: "", rows: [] }, key = q.ids[0] + level + x.p, own = seen.get(key) ?? seen.set(key, new Map()).get(key), need = times.filter((t) => !own.has(stamp(t)));
    if (need.length) engine.call("clip.seat", { id: q.ids[0], at: x.p, plays: JSON.parse(JSON.stringify([...rows, ...faces(q)])), times: need }).at.forEach((m, i) => own.set(stamp(need[i]), { m: [m.slice(0, 3), m.slice(3, 6), m.slice(6, 9)], t: m.slice(9) }));
    known.set(key, x);
    return own;
  };
  K.seatAt = (x, t) => { const d = ask(x, [t]).get(stamp(t)); return soft(x.piece) ? d : then(K.delta(x.piece, t), d ?? ONE); };
  const warm = K.warm;
  K.warm = (times) => { warm(times); for (const x of [...known.values()]) ask(x, times); };
})();
