"use strict";
(() => {
  const K = globalThis.__kit;
  const { V, Fr, WORDS, Piece, Spot } = K;
  const faces = ["right", "bottom", "back", "left", "top", "front"];
  const sides = ["left", "right", "up", "down", "front", "back", "ownLeft", "ownRight"];
  const names = ["宽", "高", "深"];
  const positive = (x) => Number.isFinite(x) && x > 0;
  const axis = (d) => d.findIndex(Boolean);
  const check = (o, keys, who) => {
    if (!o || !K.record(o) || Object.keys(o).some((k) => !keys.includes(k))) throw new Error(who + " 要对象,只接受 " + keys.join("、"));
  };
  const meters = (x = 0) => {
    if (!Number.isFinite(x) || x < 0) throw new Error("gap 要非负数(米)");
    return x;
  };
  const margins = (o, who) => {
    check(o, ["gap"], who);
    const { gap = 0 } = o;
    if (typeof gap !== "number") check(gap, faces, who + " 的 gap");
    return faces.map((k) => meters(typeof gap === "number" ? gap : gap[k]));
  };
  const inset = (size, g, who) => {
    const inner = size.map((x, i) => x - (g[i] + g[i + 3]));
    const i = inner.findIndex((x) => !positive(x));
    if (i >= 0) throw new Error(who + " 留缝后没有净" + names[i] + ",请减小 gap");
    return [inner, size.map((_, i) => (g[i] - g[i + 3]) / 2)];
  };
  const trackSizes = (tracks, available) => {
    let used = 0, weight = 0;
    const sizes = Array.from(tracks, (track, j) => {
      if (track === "auto") track = "1fr";
      const match = typeof track === "string" && /^(\d*\.?\d+)(fr|%)$/.exec(track);
      const value = match ? Number(match[1]) : track;
      if (!positive(value)) throw new Error("split 的 tracks[" + j + "] 要正数(米)、正数fr、正百分比或 auto");
      if (match && match[2] === "fr") {
        weight += value;
        return -value;
      }
      const length = match ? available * (value / 100) : value;
      used += length;
      return length;
    });
    const rest = available - used, tolerance = available * 1e-12;
    if (rest < -tolerance) throw new Error("split 的 tracks 超过留缝后的可用空间");
    if (!weight && rest > tolerance) throw new Error("split 的 tracks 未填满可用空间,请补足尺寸或加入 fr");
    if (weight && rest <= tolerance) throw new Error("split 的 tracks 没有为 fr 留出空间");
    return sizes.map((x) => {
      const length = x < 0 ? rest * (-x / weight) : x;
      if (!positive(length)) throw new Error("split 的 tracks 尺寸超出有效范围");
      return length;
    });
  };
  const itemLimit = 100000;
  const fixedRow = (span, item, count, spacing) => {
    if (!positive(item)) throw new Error("split 的 item 要正数(米)");
    const autoGap = spacing === "auto";
    if (autoGap && count === "auto") throw new Error("split 的 count 和 gap 不能同时为 auto");
    let gap = autoGap ? 0 : meters(spacing);
    const tolerance = span * 1e-12;
    const rest = (n) => span - (n * item + (n - 1) * gap);
    if (count === "auto") {
      let lo = 0, hi = itemLimit + 1;
      while (lo < hi) {
        const mid = Math.ceil((lo + hi) / 2);
        if (rest(mid) >= -tolerance) lo = mid;
        else hi = mid - 1;
      }
      count = lo;
    } else if (!Number.isSafeInteger(count) || count < 1) {
      throw new Error("split 定宽时 count 要正整数或 auto");
    }
    if (count > itemLimit) throw new Error("split 定宽一次最多 " + itemLimit + " 件");
    if (count < 2) gap = 0;
    const free = rest(count);
    if (free < -tolerance) throw new Error("split 放不下指定的 item、count 和 gap");
    if (autoGap && count > 1 && free > tolerance) gap = free / (count - 1);
    return { count, gap };
  };
  const dims = ([width, height, depth]) => ({ width, height, depth });
  const room = (f, size) => Object.freeze({
    ...dims(size), get size() { return [...size]; }, get center() { return [...f.t]; },
    inset(gap) {
      const [inner, offset] = inset(size, margins({ gap }, "inset"), "inset");
      return room({ ...f, t: Fr.point(f, offset) }, inner);
    },
    face(side, thickness) {
      if (!faces.includes(side)) throw new Error("face 的 side 要面:" + faces.join("、"));
      const d = WORDS[side], i = axis(d);
      if (!positive(thickness) || thickness > size[i]) throw new Error("face 的 thickness 要正数(米),不能超过空间的" + names[i]);
      const span = [...size];
      span[i] = thickness;
      const offset = V.mul(d, (size[i] - thickness) / 2);
      return room({ ...f, t: Fr.point(f, offset) }, span);
    },
    avoid(o) {
      check(o, ["along", "obstacles", "gap"], "avoid");
      const { along, obstacles } = o, gap = meters(o.gap);
      if (!sides.includes(along)) throw new Error("avoid 的 along 要方向:" + sides.join("、"));
      const pieces = new Set(Array.isArray(obstacles) ? obstacles : [obstacles]);
      for (const p of pieces) if (!(p instanceof Piece)) throw new Error("avoid 的 obstacles 要零件或零件数组");
      const d = WORDS[along], i = axis(d), half = size.map((x) => x / 2);
      const eps = size.map((x) => Math.max(1e-8, x * 5e-7));
      const cuts = [];
      for (const p of pieces) {
        const [lo, hi] = K.boundsIn(p, f);
        if (half.some((h, j) => j !== i && Math.min(h, hi[j]) - Math.max(-h, lo[j]) <= eps[j])) continue;
        const a = Math.max(-half[i], (d[i] > 0 ? lo[i] : -hi[i]) - gap);
        const b = Math.min(half[i], (d[i] > 0 ? hi[i] : -lo[i]) + gap);
        if (b - a > eps[i]) cuts.push([a, b]);
      }
      if (!cuts.length) return [this];
      cuts.sort((a, b) => a[0] - b[0]);
      const free = [];
      let cursor = -half[i];
      const emit = (end) => {
        if (end - cursor <= eps[i]) return;
        const span = [...size];
        span[i] = end - cursor;
        free.push(room({ ...f, t: Fr.point(f, V.mul(d, (cursor + end) / 2)) }, span));
      };
      for (const [a, b] of cuts) {
        emit(a);
        cursor = Math.max(cursor, b);
      }
      emit(half[i]);
      return free;
    },
    split(o) {
      check(o, ["along", "count", "tracks", "gap", "item"], "split");
      const { along, tracks, item } = o, fixed = "item" in o;
      if (!sides.includes(along)) throw new Error("split 的 along 要方向:" + sides.join("、"));
      if (("count" in o) === ("tracks" in o)) throw new Error("split 的 count 和 tracks 必须二选一");
      if ("tracks" in o && (!Array.isArray(tracks) || !tracks.length)) throw new Error("split 的 tracks 要非空数组");
      const d = WORDS[along], i = axis(d);
      let count = tracks ? tracks.length : o.count, gap;
      if (fixed) {
        if (tracks) throw new Error("split 的 item 和 tracks 不能同时使用");
        ({ count, gap } = fixedRow(size[i], item, count, o.gap));
      } else {
        gap = meters(o.gap);
        if (!Number.isSafeInteger(count) || count < 1) throw new Error("split 的 count 要正整数");
      }
      const available = size[i] - gap * (count - 1);
      const equal = fixed ? item : available / count;
      if (!positive(equal)) throw new Error("split 留缝后没有净" + names[i] + ",请减小 gap 或格数");
      const lengths = tracks && trackSizes(tracks, available), gaps = [];
      const at = (step, length) => {
        const span = [...size];
        span[i] = length;
        return room({ ...f, t: Fr.point(f, V.mul(d, step)) }, span);
      };
      let cursor = -size[i] / 2;
      const cells = Array.from({ length: count }, (_, j) => {
        const length = lengths ? lengths[j] : equal;
        const step = lengths ? cursor + length / 2 : (j - (count - 1) / 2) * (equal + gap);
        cursor = step + length / 2;
        if (gap && j < count - 1) gaps.push(at(cursor + gap / 2, gap));
        cursor += gap;
        return at(step, length);
      });
      return Object.defineProperty(cells, "gaps", { value: gaps });
    },
    fit(target, o = {}) {
      const [inner, offset] = inset(size, margins(o, "fit"), "fit");
      const p = typeof target === "function" ? target(dims(inner)) : target;
      if (!(p instanceof Piece)) throw new Error("fit 要一个零件,用函数时记得 return 零件");
      const place = (me, rough) => {
        if (me.nudges.length || me.guest) throw new Error(K.say(me) + " 不能带偏移或附着关系 fit,请用独立零件");
        const extent = V.mul(me.extent, rough.s);
        extent.forEach((x, i) => {
          if (!Number.isFinite(x) || x < 0 || x > inner[i] + 1e-9) throw new Error(K.say(me) + " 放不进格子:" + names[i] + " " + x + " 米,净" + names[i] + "只有 " + inner[i] + " 米");
        });
        return Fr.then(f, { ...rough, t: V.sub(offset, Fr.point(rough, me.mid)) });
      };
      if (p.parent) throw new Error(K.say(p) + " 已在组里,请 fit 整组或先 fit 再分组");
      p.open("放进格子");
      place(p, { ...Fr.ID, s: p.size, flip: p.flip });
      return p.place(place, "放进格子");
    },
  });

  const face = (s) => {
    if (!(s instanceof Spot) || s.constructor !== Spot || s.piece?.kind !== "box" || s.sky || s.end !== undefined || s.turns.length || Object.keys(s.off).length) throw new Error("scene.between 要两块 box 的原始面,如 left.right、right.left");
    return s.piece;
  };
  const board = (p) => {
    const f = p.world(), size = V.mul(p.extent, f.s);
    if (!positive(f.s) || !size.every(positive)) throw new Error(K.say(p) + " 的板尺寸和缩放要为正");
    return { f, size };
  };
  K.between = (a, b, o = {}) => {
    const first = face(a), second = face(b), g = margins(o, "scene.between");
    const A = board(first), B = board(second), f = { ...A.f, s: 1 };
    const normal = Fr.dirBack(f, Fr.dir(B.f, b.d));
    if (V.len(V.add(a.d, normal)) > 1e-7) throw new Error("scene.between 要两个平行、朝向相反的面");
    const delta = Fr.pointBack(f, B.f.t), i = axis(a.d);
    const center = [0, 0, 0];
    const span = A.size.map((x, j) => {
      const d = Fr.dirBack(B.f, Fr.dir(f, Fr.ID.m[j]));
      const k = d.findIndex((v) => Math.abs(v) > 0.5);
      if (k < 0 || d.some((v, h) => h !== k && Math.abs(v) > 1e-7)) throw new Error("scene.between 不支持板边斜交,请对齐两板的局部轴");
      const y = B.size[k], c = delta[j];
      if (j === i) {
        const gap = c * a.d[i] - (x + y) / 2;
        if (!(gap > 1e-9)) throw new Error("scene.between 两面背向、相贴或穿插,没有正净距");
        center[j] = a.d[i] * (x + gap) / 2;
        return gap;
      }
      const lo = Math.max(-x / 2, c - y / 2), hi = Math.min(x / 2, c + y / 2);
      if (!(hi - lo > 1e-9)) throw new Error("scene.between 两板在" + names[j] + "度方向没有重叠");
      center[j] = (lo + hi) / 2;
      return hi - lo;
    });
    const [size, offset] = inset(span, g, "scene.between");
    return room({ ...f, t: Fr.point(f, V.add(center, offset)) }, size);
  };
})();
