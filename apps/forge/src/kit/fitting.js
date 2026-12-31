"use strict";
(() => {
  const API = globalThis.__kit.api;
  const K = globalThis.__kit;
  const { V, Fr, X, Y, Z, Piece } = K;
  const neg = (v) => V.mul(v, -1), num = (x) => typeof x === "number" && Number.isFinite(x), cm = (x) => +(x * 100).toFixed(2) + " 厘米";
  API.proportional = (base, ratio, { min = -Infinity, max = Infinity, step } = {}) => {
    if (!num(base) || !num(ratio)) throw new Error("proportional 写成 proportional(gift.width, 0.16, { min: 0.02 }):按别的尺寸算出一个尺寸");
    if (min > max) throw new Error("proportional 的 min 比 max 还大");
    const v = API.clamp(base * ratio, min, max);
    return step > 0 ? Math.round(v / step) * step : v;
  };
  const free = (p, who) => {
    if (!(p instanceof Piece)) throw new Error(who + " 要零件");
    p.open("改大小");
    return p;
  };
  API.fitInside = (p, box, { padding = 0, preserveRatio = true, align } = {}) => {
    free(p, "fitInside 的第一个参数");
    const room = !(box instanceof Piece) && Array.isArray(box?.size) && typeof box.fit === "function";
    if (!room && !(box instanceof Piece)) throw new Error("fitInside 的第二个参数要一个零件,或 scene.between 交回的空间");
    if (!(padding >= 0)) throw new Error("fitInside 的 padding 要非负数(米)");
    const inner = (room ? box.size : [box.width, box.height, box.depth]).map((x) => x - 2 * padding), own = [p.width, p.height, p.depth];
    const short = inner.findIndex((x) => !(x > 0));
    if (short >= 0) throw new Error("fitInside:留边以后" + "宽高深"[short] + "没有空间了,padding 改小");
    const k = own.map((x, i) => (x > 1e-9 ? inner[i] / x : 1));
    if (preserveRatio) p.grow(Math.min(...k));
    else p.grow(k);
    return room ? box.fit(p, { gap: padding }) : p.inside(box, align ?? {});
  };
  const MODES = ["equalGap", "equalCenter", "ends"];
  API.distribute = (list, { between, mode = "equalGap", margin = 0 } = {}) => {
    const l = K.flat(list);
    if (!l.length || l.some((p) => !(p instanceof Piece))) throw new Error("distribute 的第一个参数是一串零件");
    if (!Array.isArray(between) || between.length !== 2) throw new Error("distribute 写成 distribute([a, b, c], { between: [左墙.right, 右墙.left] })");
    if (!MODES.includes(mode)) throw new Error("distribute 的 mode 有 " + MODES.join("、"));
    const [a, b] = between.map((x) => K.spot(x, "mid0"));
    const plan = (space) => {
      const p = a.find(space).p, q = b.find(space).p, d = V.sub(q, p), long = V.len(d);
      if (!(long > 1e-6)) throw new Error("distribute 的两头重合了");
      const way = V.mul(d, 1 / long), wide = l.map((x) => { const e = Fr.dirBack({ ...Fr.ID, flip: x.flip }, way); return (x.sup(e) + x.sup(neg(e))) * x.size; });
      const sum = wide.reduce((s, x) => s + x, 0), left = long - sum - 2 * margin, n = l.length;
      if (left < -1e-6) throw new Error("distribute 放不下:一共宽 " + cm(sum) + (margin ? ",两头各留 " + cm(margin) : "") + ",两头之间只有 " + cm(long));
      const gap = mode === "ends" ? (n > 1 ? left / (n - 1) : 0) : left / (n + 1);
      let at = margin + (mode === "ends" ? (n > 1 ? 0 : left / 2) : gap);
      return { p, way, spots: wide.map((w, i) => {
        if (mode === "equalCenter") return margin + (long - 2 * margin) * (i + 0.5) / n;
        const c = at + w / 2;
        at += w + gap;
        return c;
      }) };
    };
    l.forEach((p, i) => {
      p.open("排开");
      const loose = !p.how;
      K.touch(p.parent);
      p.nudges.push((f) => {
        const { p: from, way, spots } = plan(p.parent), mid = Fr.point(f, p.mid), off = V.sub(from, mid);
        const along = V.mul(way, V.dot(off, way) + spots[i]), side = loose ? V.flat([off[0], 0, off[2]], way) : [0, 0, 0];
        return { ...f, t: V.add(V.add(f.t, along), side) };
      });
    });
    return list;
  };
})();
