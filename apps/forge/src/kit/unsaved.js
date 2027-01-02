"use strict";
(() => {
  const { Piece } = K;
  const WHY = [
    [["go", "keys", "animate", "attach", "release", "follow", "event", "draw", "become", "sprout"], "motion is not saved; parts stay as they were built"],
    [["rig", "play", "pose", "face", "wave", "blink", "smile", "jump", "grab", "tilt", "shake", "peck", "reach", "lookAt", "sway"], "bones, poses and acting are not saved; the character keeps the shape it was built with"],
    [["settle", "simulate", "wind"], "physics runs are not saved; parts stay where they were before the simulation"],
    [["pour", "splash", "wet", "fire", "smoke"], "liquids, wet surfaces, fire and smoke are not saved"],
    [["crowd", "garden"], "scattered copies are not saved; scatter them again"],
    [["world"], "a streamed world is a recipe, not parts; keep its script"],
    [["air", "style", "film", "shot", "render"], "sky, styles, cameras and pictures belong to the script and are not saved"],
    [["lowpoly", "budget", "detail"], "export settings are not saved"],
    [["state", "toggle", "onClick"], "states and click actions are not saved"],
  ];
  const ACTS = ["state", "toggle", "onClick", "wave", "blink", "smile", "jump", "grab", "tilt", "shake", "peck", "reach", "lookAt", "sway", "release"];
  const reason = new Map(WHY.flatMap(([l, why]) => l.map((k) => [k, why]))), used = new Map();
  const names = (x, out = new Set()) => {
    if (x instanceof Piece) out.add(x.name);
    else if (typeof x === "string") out.add(x);
    else if (Array.isArray(x)) x.forEach((y) => names(y, out));
    else if (x?.piece instanceof Piece) out.add(x.piece.name);
    return out;
  };
  const told = (key, who) => {
    const at = used.get(key) ?? { times: 0, who: new Set() };
    at.times++;
    if (at.who.size < 6) names(who, at.who);
    used.set(key, at);
  };
  K.losses = (p) => [
    ...(p.fur ? ["is fur; only its thin preview mesh is saved"] : []),
    ...(p.pool ? ["is moving water; only its flat surface is saved"] : []),
    ...(K.cords.some((c) => c.p === p) ? ["hangs as built; it no longer follows its ends or swings"] : []),
    ...(K.rigged(p) ? ["has bones; only its built shape is saved"] : []),
    ...(K.instanceOf(p) ? ["was made by " + p.unit.id + "; the restored copy keeps its relations but cannot use .update or .replace"] : []),
  ];
  K.unsaved = () => [...used].map(([key, { times, who }]) => ({ part: [...who].join(", "), reason: key + (times > 1 ? " ×" + times : "") + ": " + reason.get(key) }));
  let inner = 0;
  const watched = (key, fn, whose) => new Proxy(fn, { apply(f, self, args) {
    if (!inner && !K.testing && !(key === "state" && !args.length)) told(key, whose(self, args));
    inner++;
    try { return Reflect.apply(f, self, args); } finally { inner--; }
  } });
  K.constructors.push(() => {
    for (const key of reason.keys()) {
      if (typeof API[key] === "function") API[key] = watched(key, API[key], (_, args) => args[0]);
      const own = Piece.prototype[key];
      if (typeof own === "function" && ACTS.includes(key)) Piece.prototype[key] = watched(key, own, (self) => self);
    }
  });
})();
