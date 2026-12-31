"use strict";
(() => {
  const API = globalThis.__kit.api;
  const K = globalThis.__kit;
  const asked = engine.call("__asked", 0);
  const LEVELS = { fine: 0.5, normal: 1, low: 6, poly: 40 };
  const rough = (x) => {
    const n = typeof x === "number" ? x : LEVELS[x];
    if (!(n > 0)) throw new Error("detail 要是 " + Object.keys(LEVELS).join("、") + " 或一个正数(1 = 平常,越大越粗):" + x);
    [K.detail, K.facets] = [n, x === "poly"];
  };
  let own = false;
  API.detail = (x) => {
    own = true;
    if (asked.detail === undefined) rough(x);
  };
  API.budget = (x) => {
    if (asked.budget) return;
    const n = engine.call("__budget", x);
    [K.near, K.side] = [x?.near, x?.side];
    if (!own && asked.detail === undefined) K.detail = n;
  };
  const usual = engine.call("__project", null)?.budget;
  if (usual && !asked.budget) K.detail = engine.call("__budget", usual);
  if (asked.budget) K.detail = engine.call("__budget", asked.budget);
  if (asked.detail !== undefined) rough(asked.detail);
  K.facet = (ids) => K.facets && ids.forEach((id) => engine.call("mesh.even", { id, crease: 0.5 }));
  const finish = K.finish;
  K.finish = (roots, singles) => {
    K.facet([...new Set(K.all.flatMap((p) => p.ids ?? []))]);
    finish(roots, singles);
  };
})();
