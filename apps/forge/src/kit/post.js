"use strict";
(() => {
  const TUNED = ["bell", "pluck", "mallet", "pad", "bass", "pipe"], KINDS = { tick: [900, 0.05], clunk: [210, 0.1], clink: [2350, 0.3], splash: [800, 0.9], drip: [900, 0.06], whoosh: [700, 0.5], rustle: [13, 0.6], flap: [260, 0.1], boing: [150, 0.7], thud: [70, 0.15], chirp: [3100, 0.14], ring: [2900, 0.3], lamp: [220, 0.6], hum: [100, 2] };
  const titles = [], score = [], STEP = { C: 0, D: 2, E: 4, F: 5, G: 7, A: 9, B: 11 };
  let look = null;
  const num = (v, d, who, least = -Infinity) => { const x = v ?? d; if (!Number.isFinite(x) || x < least) throw new Error(who + " must be a number" + (least > -Infinity ? " of " + least + " or more" : "") + ", got " + JSON.stringify(v)); return x; };
  const pitch = (s, who) => {
    const m = /^([A-G])([#b]?)(-?\d)$/.exec(s);
    if (!m) throw new Error(who + " does not read " + JSON.stringify(s) + ". Write notes as C4, F#3 or Bb5, a pause as . and a chord as [C4 E4 G4]; :2 after it lasts two beats");
    return 440 * 2 ** ((STEP[m[1]] + (m[2] === "#" ? 1 : m[2] === "b" ? -1 : 0) + 12 * (Number(m[3]) + 1) - 69) / 12);
  };
  API.sound = (kind, o = {}) => {
    K.known(o, ["at", "for", "gain", "pan", "pitch", "times", "every"], "sound");
    if (!KINDS[kind]) throw new Error("sound has no " + JSON.stringify(kind) + ". Sounds: " + Object.keys(KINDS).join(", ") + ". Instruments for melody: " + TUNED.join(", "));
    const [hz, long] = KINDS[kind], at = num(o.at, 0, "sound at") + K.since, every = num(o.every, 0.2, "sound every", 0);
    for (let i = 0; i < num(o.times, 1, "sound times", 1); i++) score.push({ play: kind, at: at + i * every, for: num(o.for, long, "sound for", 0), hz: hz * num(o.pitch, 1, "sound pitch", 0), gain: num(o.gain, 1, "sound gain"), pan: num(o.pan, 0, "sound pan") });
  };
  API.melody = (instrument, notes, o = {}) => {
    K.known(o, ["at", "beat", "gain", "pan", "hold", "shift"], "melody");
    if (!TUNED.includes(instrument)) throw new Error("melody has no instrument " + JSON.stringify(instrument) + ". Instruments: " + TUNED.join(", "));
    if (typeof notes !== "string") throw new Error("melody expects notes as text: tune(\"bell\", \"C5 E5 . G5:2 [C4 G4]\", { at: 1, beat: 0.3 })");
    const beat = num(o.beat, 0.4, "melody beat", 0.01), hold = num(o.hold, 0.95, "melody hold", 0), up = 2 ** (num(o.shift, 0, "melody shift") / 12);
    let t = num(o.at, 0, "melody at") + K.since;
    for (const [, chord, one, long] of notes.matchAll(/(?:\[([^\]]*)\]|([^\s:[\]|]+))(?::([\d.]+))?/g)) {
      const beats = long === undefined ? 1 : Number(long);
      for (const n of one === "." ? [] : (chord ?? one).trim().split(/\s+/)) score.push({ play: instrument, at: t, for: beats * beat * hold, hz: pitch(n, "melody") * up, gain: num(o.gain, 1, "melody gain"), pan: num(o.pan, 0, "melody pan") });
      t += beats * beat;
    }
    return t - K.since;
  };
  const PLACE = { center: [0.5, 0.5, "center"], left: [0.07, 0.5, "left"], right: [0.93, 0.5, "right"], top: [0.5, 0.12, "center"], bottom: [0.5, 0.88, "center"] };
  API.title = (text, o = {}) => {
    K.known(o, ["at", "for", "size", "place", "align", "color", "fade", "bold", "spacing", "leading", "shadow", "font"], "title");
    if (typeof text !== "string" || !text.trim()) throw new Error("title expects text first: title(\"Livwerk\", { at: 2, for: 3, place: \"left\" })");
    const named = typeof o.place === "string" || o.place === undefined ? PLACE[o.place ?? "center"] : null;
    if (!named && !(Array.isArray(o.place) && o.place.length === 2 && o.place.every(Number.isFinite))) throw new Error("title place must be " + Object.keys(PLACE).join(", ") + " or [across, down] as shares of the picture, got " + JSON.stringify(o.place));
    titles.push({ text, font: o.font, at: num(o.at, 0, "title at", 0) + K.since, for: num(o.for, 2, "title for", 0.05), size: num(o.size, 0.06, "title size", 0.005), place: named ? named.slice(0, 2) : o.place, align: o.align ?? named?.[2] ?? "center", color: K.linear(o.color ?? "#ffffff", "title"), fade: num(o.fade, 0.4, "title fade", 0), bold: num(o.bold, 0, "title bold", 0), spacing: num(o.spacing, 0, "title spacing"), leading: num(o.leading, 1.3, "title leading", 0), shadow: num(o.shadow, 0, "title shadow", 0) });
  };
  API.caption = (text, o = {}) => API.title(text, { place: "bottom", size: 0.045, shadow: 0.9, fade: 0.12, ...o });
  const GRADE = ["exposure", "contrast", "saturation", "warmth", "tint", "shadows", "highlights", "lift", "gamma", "gain", "vignette", "grain"];
  API.grade = (o) => {
    K.known(o ?? {}, GRADE, "grade");
    for (const [k, v] of Object.entries(o ?? {})) if (![v].flat().every(Number.isFinite) || Array.isArray(v) && v.length !== 3) throw new Error("grade " + k + " must be a number or [red, green, blue], got " + JSON.stringify(v));
    look = { ...look, ...o };
  };
  API.clip = (path, o = {}) => {
    K.known(o, ["from", "to", "for", "fade"], "clip");
    if (typeof path !== "string") throw new Error("clip expects a video file: clip(\"takes/01.mp4\", { from: 0.5, to: 3 })");
    const { secs } = engine.call("film.clip", { path }), from = num(o.from, 0, "clip from", 0), to = Math.min(secs, o.for === undefined ? num(o.to, secs, "clip to", 0) : from + num(o.for, secs, "clip for", 0));
    if (!(to > from)) throw new Error("clip " + path + " is " + secs.toFixed(2) + " s long, so nothing is left from " + from + " to " + to);
    return K.addClip({ path, from, secs: to - from, fade: o.fade });
  };
  K.posted = () => ({ ...(titles.length && { titles }), ...(score.length && { score }), ...(look && { grade: look }) });
})();
