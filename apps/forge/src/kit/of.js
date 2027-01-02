"use strict";
(() => {
  const { V, Fr, Point, Spot } = K, { rows, numbers, later } = K.matters;
  const SOFT = 0.4, ties = [], lets = new Map();
  const row = ({ like, ...own }) => (like ? { ...row(rows[like]), ...own } : own);
  const number = (k, v, who) => {
    const [lo, hi, unit, seen] = numbers[k];
    if (typeof v === "number" && v >= lo && v <= hi) return v;
    const slip = k === "density" && v > 0.1 && v < 25 ? ". That looks like g/cm³: write " + Math.round(v * 1000) : "";
    throw new Error(who + " " + k + " must be a number from " + lo + " to " + hi + (unit && " " + unit) + " (" + seen + "), got " + K.lit(v) + slip);
  };
  K.stuff = (x, who) => {
    const { like, ...own } = typeof x === "string" ? { like: x } : K.isPlain(x) ? x : {};
    if (!Object.hasOwn(rows, like)) {
      const close = typeof like === "string" && K.nearWord(like, Object.keys(rows));
      throw new Error(who + " of expects the name of a material, or one to start from and what differs: of: { like: \"rubber\", density: 900 }, got " + K.lit(x) + ". " + (close ? "Did you mean " + close + "? All names: help matter names" : "Known: " + Object.keys(rows).join(", ")));
    }
    const early = Object.keys(own).find((k) => later.includes(k)), { mat, skin, with: how, ...base } = row(rows[like]), nums = { ...base }, look = {};
    if (early) throw new Error(who + " of: " + early + " is not simulated yet. Leave it out");
    for (const [k, v] of Object.entries(own)) (numbers[k] ? nums : look)[k] = numbers[k] ? number(k, v, who) : v;
    return { name: like, ...nums, tinted: { ...skin, ...look }, look: () => (skin ? { ...skin, ...look } : API.mat[mat]({ ...how, ...look })) };
  };
  K.madeOf = (p, { of, ...o }) => {
    const m = K.stuff(of, K.say(p));
    p.of = m.thin && !(of.soft >= 0) ? { ...m, soft: 0, drape: m.soft } : m;
    if (m.viscosity !== undefined) throw new Error(K.say(p) + " cannot be made of " + m.name + ", a liquid. Use pour, splash or fluid(cup, { of: \"" + m.name + "\" })");
    if (p.of.soft >= SOFT) p.afloat = true;
    p.phys = Object.freeze({ density: m.density, friction: m.grip, bounce: m.bounce ?? 0 });
    return { ...o, mat: o.mat ?? m.look() };
  };
  const soft = (p) => p.of && (p.woven || p.of.soft >= SOFT);
  const mine = (p) => K.flat(p).flatMap(K.leavesOf).filter(soft);
  K.softOnly = (who) => { const l = K.flat(typeof who === "string" ? [] : who).flatMap(K.leavesOf); return l.length > 0 && l.every(soft); };
  const shown = () => K.all.filter((p) => p.of && !p.hidden && p.ids && K.leaf(p));
  K.softs = () => shown().filter((p) => soft(p) && !p.spent && !K.rigged(p)).map((p) => {
    const m = p.of, held = K.heldUntil(p), pin = ties.filter((t) => t.p === p).map(({ spot, by, since, until }) => ({ spot, by, from: since, until }));
    const o = { at: held, ...lets.get(p), pin, stiff: 1 - (p.woven && m.drape || m.soft), grip: m.grip };
    return { p, o: p.woven ? { ...o, cloth: true, heavy: m.density * m.thin / 0.22 } : { ...o, jelly: true, heavy: m.density / 1000, bounce: m.bounce ?? 0 } };
  }).filter(({ o }) => Number.isFinite(o.at));
  K.brittle = (p) => (p.of?.breaks ? { break: 30, tough: p.of.breaks / 1.3 } : {});
  K.spend = () => shown().forEach((p) => { p.spent = true; });
  K.drinks = () => shown().filter((p) => p.of.soak > 0);
  K.letGo = (p, { at, push, turn }) => {
    const l = mine(p);
    K.turnover();
    l.forEach((q) => { lets.set(q, { at, push, turn }); ties.forEach((t) => { if (t.p === q) t.until = Math.min(t.until ?? at, at); }); });
    return l.length > 0 && l.length === K.leavesOf(p).length;
  };
  const side = K.sideOf = (spot) => (spot instanceof Spot && spot.end === undefined && !spot.sky && !spot.turns.length && !Object.keys(spot.off).length ? { dir: V.norm(Fr.dir(spot.piece.world(), spot.d)) } : null);
  K.fasten = (spot, by, since, until) => {
    const [p] = K.leavesOf(spot.piece);
    if (!soft(p)) return null;
    const t = { p, spot, by: by.piece ?? by, since, until };
    ties.push(t);
    return t;
  };
  class Edge extends Point {
    constructor(spot, t) {
      super([0, 0, 0]);
      Object.assign(this, { piece: spot.piece, spot, t });
    }
    find(space) {
      const n = side(this.spot)?.dir ?? this.spot.find(null).n, { lo, hi } = K.box(this.piece), size = V.sub(hi, lo), a = [0, 1, 2].filter((k) => Math.abs(n[k]) < 0.7).sort((i, j) => size[j] - size[i])[0];
      return new Point(lo.map((x, k) => x + size[k] * (k === a ? this.t : Math.abs(n[k]) < 0.7 ? 0.5 : n[k] > 0 ? 1 : 0)), n).find(space);
    }
  }
  Spot.prototype.along = function (t) {
    if (!(t >= 0 && t <= 1)) throw new Error(K.say(this.piece) + " along expects 0 (right or back end) to 1, got " + K.lit(t));
    return new Edge(this, t);
  };
})();
