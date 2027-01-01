"use strict";
(() => {
  const { Piece, Selection } = K;
  const FIELDS = ["left", "right", "up", "down", "front", "back", "spin", "lean", "grow", "glow", "hide"], usual = 0.6;
  let tape = null;
  const wired = K.wired = new Set();
  (K.keyed ??= []).push(wired);
  const free = (p) => {
    p.freed = true;
    for (let q = p.parent; q; q = q.parent) K.touch(q);
    K.touch(p);
    return p;
  };
  const posed = (p, how, who) => {
    if (!K.isPlain(how)) throw new Error(who + " expects { up: 0.8, spin: 20 }");
    const odd = Object.keys(how).find((k) => !FIELDS.includes(k));
    if (odd) throw new Error(who + " does not recognize " + odd + ". Options: " + FIELDS.join(", "));
    const { spin = 0, lean, grow = 1, glow, hide, ...move } = how;
    return { move: K.offset(move, () => 0, who), spin, lean: K.wordsOf(lean, who + " lean").map(([, d, v]) => [d, Number(v)]), grow, glow, hide: !!hide };
  };
  Piece.prototype.state = function (name, how) {
    const who = K.say(this) + " state “" + name + "”";
    if (typeof name !== "string" || !name) throw new Error(K.say(this) + " expects .state(\"open\", { Lid: { up: 0.4, spin: 20 } })");
    const own = K.isPlain(how) && Object.keys(how).every((k) => FIELDS.includes(k));
    const list = own ? [[this, how]] : Object.entries(how ?? {}).flatMap(([k, v]) => {
      const l = this.select(k);
      if (!l.length) throw new Error(who + " has no part named " + k + ". Available: " + [...new Set(K.everyPiece(this.kids).map(([, at]) => at.at(-1).split("#")[0]))].slice(0, 12).join(", "));
      return l.map((p) => [p, v]);
    });
    this.states = { ...this.states, [name]: list.map(([p, v]) => [free(p), posed(p, v, who)]) };
    wired.add(this);
    return this;
  };
  const acts = (p, names) => {
    if (!names.length) return p.states ? { who: p, toggle: Object.keys(p.states) } : K.jointsIn(p).some((j) => !j.press) ? { who: p, open: true } : { who: p, glow: true };
    const odd = names.find((n) => !p.states?.[n]);
    if (odd) throw new Error(K.say(p) + " has no state " + odd + (p.states ? ". Options: " + Object.keys(p.states).join(", ") : ". First define .state(\"" + odd + "\", { … })"));
    return { who: p, toggle: names };
  };
  Piece.prototype.toggle = function (...names) {
    const a = acts(this, names);
    if (!tape) throw new Error(K.say(this) + " toggle must run on click. Use .onClick(() => …)");
    tape.push(a);
    return this;
  };
  Selection.prototype.toggle = function (...names) {
    this.forEach((p) => p.toggle(...names));
    return this;
  };
  Piece.prototype.onClick = function (fn) {
    if (typeof fn !== "function") throw new Error(K.say(this) + " expects .onClick(() => this.toggle(\"open\", \"closed\"))");
    if (tape) throw new Error("Cannot nest onClick handlers");
    tape = [];
    try {
      fn();
    } finally {
      this.clicks = [...(this.clicks ?? []), ...tape];
      tape = null;
    }
    if (!this.clicks.length) throw new Error(K.say(this) + " onClick did nothing. Use gift.toggle(\"open\", \"closed\") or lights.toggle()");
    wired.add(this);
    return this;
  };
  const matsOf = (p) => (p.kind === "group" ? p.kids.flatMap(matsOf) : K.matsOf(p)).filter((m) => K.specOf(m)?.glow !== undefined);
  const idsOf = (p) => [...new Set(p.ids ?? p.kids.flatMap(idsOf))];
  const merged = (l) => {
    const glow = [...new Set(l.filter((a) => a.glow).flatMap((a) => matsOf(a.who)))], moves = l.filter((a) => a.toggle).map((a) => ({ state: K.label(a.who), toggle: a.toggle })), opens = [...new Set(l.filter((a) => a.open).flatMap((a) => K.openedBy(a.who)))];
    if (l.some((a) => a.glow) && !glow.length) throw new Error(K.say(l.find((a) => a.glow).who) + " has no emissive material to toggle. Use mat.emissive({ … }) or look glow");
    return [...moves, ...(opens.length ? [{ open: opens }] : []), ...(glow.length ? [{ glow }] : [])];
  };
  const round = (l) => l.map((x) => +x.toFixed(6));
  K.interact = () => {
    const live = [...wired].filter((p) => K.label(p)), used = (p) => ({ name: K.label(p), ids: idsOf(p) });
    const states = live.filter((p) => p.states).map((p) => ({
      name: K.label(p), secs: usual,
      poses: Object.fromEntries(Object.entries(p.states).map(([k, l]) => [k, l.map(([q, s]) => {
        const { m, s: big } = q.parent ? q.parent.world() : K.Fr.ID, dir = (v) => round(K.Fr.app(m, v)), { lo, hi } = K.box(q);
        return { ...used(q), move: dir(K.V.mul(s.move, big)), pivot: round([(lo[0] + hi[0]) / 2, lo[1], (lo[2] + hi[2]) / 2]), up: dir([0, 1, 0]), spin: s.spin, lean: s.lean.map(([d, deg]) => [dir(K.V.cross([0, 1, 0], d)), deg]), grow: s.grow, ...(s.glow !== undefined && { glow: s.glow }), ...(s.hide && { hide: true }) };
      })])),
    }));
    const clicks = live.filter((p) => p.clicks).map((p) => ({ ...used(p), do: merged(p.clicks) }));
    return K.operated(states, clicks);
  };
})();
