"use strict";
(() => {
  const { Piece } = K;
  const waiting = [];
  const run = (fn, at, info) => {
    const was = K.since;
    K.since = at;
    try {
      fn(info);
    } finally {
      K.since = was;
    }
  };
  API.event = (when, fn) => {
    if (typeof fn !== "function") throw new Error("event expects a moment and what happens then, with at counted from that moment: event(2, () => go(ball, { at: 0, to: { up: 1 } }))");
    if (typeof when === "number" || K.isPlain(when) && when.at !== undefined && when.hit === undefined) {
      const at = (typeof when === "number" ? when : when.at) + K.since;
      if (!Number.isFinite(at)) throw new Error("event expects seconds, got " + JSON.stringify(when));
      return void run(fn, at, { time: at });
    }
    if (!K.isPlain(when) || when.hit === undefined) throw new Error("event expects seconds, or two parts that touch: event({ hit: [ball, floor] }, ({ time, point }) => …)");
    K.known(when, ["hit", "from", "nth"], "event");
    const two = [].concat(when.hit).map((x) => (typeof x === "string" ? API.solid(x) : x));
    if (two.length !== 2 || two.some((p) => !(p instanceof Piece))) throw new Error("event hit expects two parts: { hit: [ball, floor] }");
    waiting.push({ two, fn, from: (when.from ?? 0) + K.since, nth: when.nth ?? 1, name: two.map(K.say).join(" and ") });
  };
  const runHits = (find) => {
    for (let round = 0; waiting.length; round++) {
      if (round > 64) throw new Error("event: more than 64 collisions triggered one after another. Check for two events that trigger each other");
      const hits = waiting.map((w) => ({ w, hit: find(w) })).filter((x) => x.hit).sort((a, b) => a.hit.time - b.hit.time);
      if (!hits.length) {
        for (const w of waiting.splice(0)) engine.call("__warn", "event: " + w.name + " never touched" + (w.nth > 1 ? " " + w.nth + " times" : "") + ", so nothing was triggered");
        return;
      }
      const { w, hit } = hits[0];
      waiting.splice(waiting.indexOf(w), 1);
      run(w.fn, hit.time, hit);
    }
  };
  K.onset = (at, set) => {
    if (!K.isPlain(at)) return set(at);
    set(1e9);
    API.event(at, ({ time }) => { set(time); K.turnover(); });
  };
  K.hitsLeft = () => waiting.length > 0;
  K.unfold = (total, probe) => {
    if (!waiting.length) return K.simulate(total);
    let sim = K.simulate(total, true, probe), mark = K.mark();
    const again = () => { if (mark !== K.mark()) { sim = K.simulate(total, true, probe) ?? sim; mark = K.mark(); } };
    runHits(({ two: [a, b], from, nth }) => {
      again();
      const [l, m] = [a, b].map(K.idsOf), met = sim?.told.hits.filter((h) => h.t >= from && (l.includes(h.a) && m.includes(h.b) || l.includes(h.b) && m.includes(h.a)))[nth - 1];
      const seen = met && { time: met.t, point: met.at };
      return from >= total ? null : probe && seen || engine.call("clip.hit", { a: l, b: m, start: from, to: total, nth, ...K.sampled(0, total, 60) }) || seen;
    });
    again();
    if (!probe) K.forget();
    return sim;
  };
})();
