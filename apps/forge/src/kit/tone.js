"use strict";
(() => {
  const SHARE = 0.35, LEAST = 0.75, MOST = 1.33;
  K.tone = (shots, size, eye) => {
    if (shots.length < 2 || !shots.some((s) => s.light.auto > 0)) return () => undefined;
    const read = (s, cam) => {
      K.staged?.(cam, size);
      return API.forge.call("film.meter", { from: s.start, cam: [cam[0], cam[0]], ...K.sampled(s.start, s.start + 0.05, 24), look: s.light, fur: K.furMark() || undefined }).meter;
    };
    const first = read(shots[0], eye(shots[0], 0));
    return (s, i, cam) => (i && s.light.auto > 0 ? first * API.clamp((read(s, cam) / first) ** SHARE, LEAST, MOST) : first);
  };
})();
