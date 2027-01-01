"use strict";
(() => {
  const { Piece } = K, ENDLESS = Object.freeze([-Infinity, Infinity]);
  const num = (x) => typeof x === "number" && Number.isFinite(x);
  const proto = Piece.prototype, { hinge } = proto;
  proto.hinge = function (side, range, opts) {
    if (side !== "axis") return hinge.call(this, side, range, opts);
    const who = K.say(this) + " hinge(\"axis\")", limits = range ?? ENDLESS, value = opts?.value;
    if (!Array.isArray(limits) || limits.length !== 2 || limits !== ENDLESS && !limits.every(num) || limits[0] >= limits[1]) throw new Error(who + " expects [min, max] in degrees, or nothing to turn endlessly");
    if (value !== undefined && !(num(value) && value >= limits[0] && value <= limits[1])) throw new Error(who + " expects { value: degrees } within " + limits.join(" … ") + ", got " + value);
    if (this.game?.rail) throw new Error(K.say(this) + " already slides on a rail and cannot turn on its axis as well");
    K.glance(() => K.axisOf(this));
    K.touch(this);
    this.game = { ...this.game, hinge: { side, range: limits, ...(limits === ENDLESS && { endless: true }), ...(value !== undefined && { value }) } };
    return this;
  };
  const driven = (p) => K.all.filter((q) => q.game?.hinge?.lead?.piece === p);
  K.followers = (p) => (p.game?.hinge?.drives ? driven(p).map((q) => [q, q.game.hinge.lead.ratio]) : []);
  const chain = (p, out = []) => {
    for (let q = p; q; q = q.game?.hinge?.lead?.piece) {
      if (out.includes(q)) return null;
      out.push(q);
    }
    return out;
  };
  proto.drives = function (other, ratio) {
    const who = K.say(this) + " drives";
    if (!(other instanceof Piece)) throw new Error(who + " expects the wheel it turns first: wheel.drives(pinion, -96 / 12)");
    if (!num(ratio) || !ratio) throw new Error(who + " expects how far the other turns for one turn of this one: -teeth / otherTeeth for meshing gears, 1 on the same shaft");
    for (const p of [this, other]) if (!p.game?.hinge) throw new Error(K.say(p) + " cannot take part in a gear train yet. First give it .hinge(\"axis\")");
    if (other.game.hinge.lead) throw new Error(K.say(other) + " is already driven by " + K.say(other.game.hinge.lead.piece));
    if (!chain(this) || chain(this).includes(other)) throw new Error(who + " " + K.say(other) + " would close a loop: " + chain(this).map(K.say).join(" ← "));
    K.touch(this);
    K.touch(other);
    const mine = this.game.hinge;
    this.game = { ...this.game, hinge: { ...mine, drives: true } };
    other.game = { ...other.game, hinge: { ...other.game.hinge, lead: { piece: this, ratio }, ...(mine.value && { value: mine.value * ratio }) } };
    return this;
  };
  K.constructors.push(() => {
    const { clone } = proto;
    proto.clone = function (...args) {
      const c = clone.apply(this, args);
      if (K.sealed(this) || K.sealed(c)) return c;
      const pairs = new Map(), walk = (a, b) => { pairs.set(a, b); if (a.kind === "group" && !K.sealed(a)) a.kids.forEach((k, i) => walk(k, b.kids[i])); };
      walk(this, c);
      for (const q of pairs.values()) {
        const lead = q.game?.hinge?.lead;
        if (!lead) continue;
        const { lead: _, ...free } = q.game.hinge;
        q.game = { ...q.game, hinge: pairs.has(lead.piece) ? { ...free, lead: { ...lead, piece: pairs.get(lead.piece) } } : free };
      }
      return c;
    };
  });
})();
