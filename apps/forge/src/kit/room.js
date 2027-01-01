"use strict";
(() => {
  const { V, Fr, WORDS, Piece, Spot } = K;
  const faces = ["right", "bottom", "back", "left", "top", "front"];
  const sides = ["left", "right", "up", "down", "front", "back", "ownLeft", "ownRight"];
  const names = ["width", "height", "depth"];
  const positive = (x) => Number.isFinite(x) && x > 0;
  const axis = (d) => d.findIndex(Boolean);
  const check = (o, keys, who) => {
    if (!o || !K.record(o) || Object.keys(o).some((k) => !keys.includes(k))) throw new Error(who + " requires an object with only the following keys: " + keys.join(", "));
  };
  const meters = (x = 0) => {
    if (!Number.isFinite(x) || x < 0) throw new Error("gap must be nonnegative (meters)");
    return x;
  };
  const margins = (o, who) => {
    check(o, ["gap"], who);
    const { gap = 0 } = o;
    if (typeof gap !== "number") check(gap, faces, who + " gap");
    return faces.map((k) => meters(typeof gap === "number" ? gap : gap[k]));
  };
  const inset = (size, g, who) => {
    const inner = size.map((x, i) => x - (g[i] + g[i + 3]));
    const i = inner.findIndex((x) => !positive(x));
    if (i >= 0) throw new Error(who + " leaves no usable " + names[i] + ". Reduce gap");
    return [inner, size.map((_, i) => (g[i] - g[i + 3]) / 2)];
  };
  const trackSizes = (tracks, available) => {
    let used = 0, weight = 0;
    const sizes = Array.from(tracks, (track, j) => {
      if (track === "auto") track = "1fr";
      const match = typeof track === "string" && /^(\d*\.?\d+)(fr|%)$/.exec(track);
      const value = match ? Number(match[1]) : track;
      if (!positive(value)) throw new Error("split tracks[" + j + "] must be positive meters, a positive fr value, a positive percentage or auto");
      if (match && match[2] === "fr") {
        weight += value;
        return -value;
      }
      const length = match ? available * (value / 100) : value;
      used += length;
      return length;
    });
    const rest = available - used, tolerance = available * 1e-12;
    if (rest < -tolerance) throw new Error("split tracks exceed available space after gaps");
    if (!weight && rest > tolerance) throw new Error("split tracks do not fill the available space. Increase sizes or add fr units");
    if (weight && rest <= tolerance) throw new Error("split tracks leave no room for fr units");
    return sizes.map((x) => {
      const length = x < 0 ? rest * (-x / weight) : x;
      if (!positive(length)) throw new Error("split track sizes are out of range");
      return length;
    });
  };
  const itemLimit = 100000;
  const fixedRow = (span, item, count, spacing) => {
    if (!positive(item)) throw new Error("split item must be positive (meters)");
    const autoGap = spacing === "auto";
    if (autoGap && count === "auto") throw new Error("split count and gap cannot both be auto");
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
      throw new Error("Fixed-width split count must be a positive integer or auto");
    }
    if (count > itemLimit) throw new Error("Fixed-width split supports at most " + itemLimit + " items");
    if (count < 2) gap = 0;
    const free = rest(count);
    if (free < -tolerance) throw new Error("Specified item, count and gap do not fit");
    if (autoGap && count > 1 && free > tolerance) gap = free / (count - 1);
    return { count, gap };
  };
  const dims = ([width, height, depth]) => ({ width, height, depth });
  const store = new WeakMap();
  K.regionData = (r) => {
    const stored = store.get(r);
    if (!stored) throw new Error("Expected a Room");
    return stored;
  };
  const room = K.room = (f, size, meta = {}) => {
    const sub = (g, span, step, props) => room(g, span, { ...meta, steps: [...(meta.steps ?? []), step], ...props });
    const cell = Object.freeze({
      name: meta.name,
      named(name) {
        if (typeof name !== "string" || !name.trim()) throw new Error("Room name must be nonempty");
        return sub(f, size, { name }, { name });
      },
      at(side, offsets = {}) { return K.roomPoint(this, side, offsets); },
      get border() { return K.roomBorder(this); },
      grid(o) { return K.gridRooms(this, o); },
      fill(target, o) { return this.fit(target, o); },
      ...dims(size), get size() { return [...size]; }, get center() { return [...f.t]; },
      inset(gap) {
        const [inner, offset] = inset(size, margins({ gap }, "inset"), "inset");
        return sub({ ...f, t: Fr.point(f, offset) }, inner, { inset: gap });
      },
      face(side, thickness) {
        if (!faces.includes(side)) throw new Error("face side must name a face: " + faces.join(", "));
        const d = WORDS[side], i = axis(d);
        if (!positive(thickness) || thickness > size[i]) throw new Error("face thickness must be positive (meters) and cannot exceed the available " + names[i]);
        const span = [...size];
        span[i] = thickness;
        const offset = V.mul(d, (size[i] - thickness) / 2);
        return sub({ ...f, t: Fr.point(f, offset) }, span, { face: side, thickness }, { axis: i, normal: d, round: undefined });
      },
      avoid(o) {
        check(o, ["along", "obstacles", "gap"], "avoid");
        const { along, obstacles } = o, gap = meters(o.gap);
        if (!sides.includes(along)) throw new Error("avoid along must name a direction: " + sides.join(", "));
        const pieces = new Set(Array.isArray(obstacles) ? obstacles : [obstacles]);
        for (const p of pieces) if (!(p instanceof Piece)) throw new Error("avoid obstacles must be a part or an array of parts");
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
          free.push(sub({ ...f, t: Fr.point(f, V.mul(d, (cursor + end) / 2)) }, span, { avoid: along, gap }, { refs: [...(meta.refs ?? []), ...pieces] }));
        };
        for (const [a, b] of cuts) {
          emit(a);
          cursor = Math.max(cursor, b);
        }
        emit(half[i]);
        return free;
      },
      split(o) {
        check(o, ["along", "count", "tracks", "gap", "item", "divider", "names"], "split");
        if (o.divider !== undefined) {
          if ("gap" in o) throw new Error("split divider supplies the gap. Omit gap");
          const { divider, ...rest } = o, spec = K.panelSpec(divider, "divider");
          const cells = this.split({ ...rest, gap: spec.thick });
          const dividers = cells.gaps.map((strip, index) => K.divider(strip, spec, index, cells.length, o.along));
          return Object.defineProperty(cells, "dividers", { value: dividers });
        }
        const { along, tracks, item } = o, fixed = "item" in o;
        if (!sides.includes(along)) throw new Error("split along must name a direction: " + sides.join(", "));
        if (("count" in o) === ("tracks" in o)) throw new Error("split requires exactly one of count and tracks");
        if ("tracks" in o && (!Array.isArray(tracks) || !tracks.length)) throw new Error("split tracks must be a nonempty array");
        const d = WORDS[along], i = axis(d);
        let count = tracks ? tracks.length : o.count, gap;
        if (fixed) {
          if (tracks) throw new Error("split cannot combine item and tracks");
          ({ count, gap } = fixedRow(size[i], item, count, o.gap));
        } else {
          gap = meters(o.gap);
          if (!Number.isSafeInteger(count) || count < 1 || count > itemLimit) throw new Error("split count must be a positive integer up to " + itemLimit);
        }
        const available = size[i] - gap * (count - 1);
        const equal = fixed ? item : available / count;
        if (!positive(equal)) throw new Error("split leaves no usable " + names[i] + " after gaps. Reduce gap or cell count");
        const lengths = tracks && trackSizes(tracks, available), gaps = [];
        const labels = o.names;
        if (labels !== undefined && (!Array.isArray(labels) || labels.length !== count || labels.some((s) => typeof s !== "string" || !s.trim()) || new Set(labels).size !== count)) throw new Error("split names must be distinct and match the cell count");
        const at = (step, length, index, strip = false) => {
          const span = [...size];
          span[i] = length;
          return sub({ ...f, t: Fr.point(f, V.mul(d, step)) }, span, { split: along, index, count, gap, track: tracks?.[index], strip }, { axis: i, name: strip ? undefined : labels?.[index] });
        };
        let cursor = -size[i] / 2;
        const cells = Array.from({ length: count }, (_, j) => {
          const length = lengths ? lengths[j] : equal;
          const step = lengths ? cursor + length / 2 : (j - (count - 1) / 2) * (equal + gap);
          cursor = step + length / 2;
          if (gap && j < count - 1) gaps.push(at(cursor + gap / 2, gap, j, true));
          cursor += gap;
          return at(step, length, j);
        });
        return Object.defineProperties(cells, {
          gaps: { value: gaps }, dividers: { value: [], configurable: true },
          get: { value: (name) => {
            const match = cells.find((cell) => cell.name === name);
            if (!match) throw new Error("Unknown cell: " + name);
            return match;
          } },
        });
      },
      fit(target, o = {}) {
        const [inner, offset] = inset(size, margins(o, "fit"), "fit");
        const p = K.fitTarget(target, inner, meta.axis, dims(inner));
        if (!(p instanceof Piece)) throw new Error("fit expects a part. If using a function, return the part");
        const place = (me, rough) => {
          if (me.nudges.length || me.guest) throw new Error(K.say(me) + " cannot be fitted with offsets or attachments. Use a standalone part");
          const envelope = K.layoutBounds.get(me);
          const extent = V.mul(envelope?.size ?? me.extent, rough.s);
          extent.forEach((x, i) => {
            if (!Number.isFinite(x) || x < 0 || x > inner[i] + 1e-9) throw new Error(K.say(me) + " does not fit in the cell: " + names[i] + " " + x + " m, available " + names[i] + " is only " + inner[i] + " m");
          });
          return Fr.then(f, { ...rough, t: V.sub(offset, Fr.point(rough, envelope?.mid ?? me.mid)) });
        };
        if (p.parent) throw new Error(K.say(p) + " already belongs to a group. Fit the group or fit before grouping");
        p.open("fit into cell");
        place(p, { ...Fr.ID, s: p.size, flip: p.flip });
        p.place(place, "fit into cell");
        const ref = { ...f, t: Fr.point(f, offset) };
        return K.designRule(p, "fit", { room: meta.name, steps: meta.steps, available: inner, gap: o.gap }, meta.refs, K.fitMeasure(ref, inner, meta));
      },
    });
    store.set(cell, { f, size, meta });
    return cell;
  };

  const face = (s) => {
    if (!(s instanceof Spot) || s.constructor !== Spot || s.piece?.kind !== "box" || s.sky || s.end !== undefined || s.turns.length || Object.keys(s.off).length) throw new Error("scene.between requires original faces of two boxes, e.g. left.right and right.left");
    return s.piece;
  };
  const board = (p) => {
    const f = p.world(), size = V.mul(p.extent, f.s);
    if (!positive(f.s) || !size.every(positive)) throw new Error(K.say(p) + " board dimensions and scale must be positive");
    return { f, size };
  };
  K.between = (a, b, o = {}) => {
    const first = face(a), second = face(b), g = margins(o, "scene.between");
    const A = board(first), B = board(second), f = { ...A.f, s: 1 };
    const normal = Fr.dirBack(f, Fr.dir(B.f, b.d));
    if (V.len(V.add(a.d, normal)) > 1e-7) throw new Error("scene.between requires parallel faces pointing in opposite directions");
    const delta = Fr.pointBack(f, B.f.t), i = axis(a.d);
    const center = [0, 0, 0];
    const span = A.size.map((x, j) => {
      const d = Fr.dirBack(B.f, Fr.dir(f, Fr.ID.m[j]));
      const k = d.findIndex((v) => Math.abs(v) > 0.5);
      if (k < 0 || d.some((v, h) => h !== k && Math.abs(v) > 1e-7)) throw new Error("scene.between does not support skewed edges. Align the local axes of the boards");
      const y = B.size[k], c = delta[j];
      if (j === i) {
        const gap = c * a.d[i] - (x + y) / 2;
        if (!(gap > 1e-9)) throw new Error("scene.between has no positive clearance: faces point away, touch or intersect");
        center[j] = a.d[i] * (x + gap) / 2;
        return gap;
      }
      const lo = Math.max(-x / 2, c - y / 2), hi = Math.min(x / 2, c + y / 2);
      if (!(hi - lo > 1e-9)) throw new Error("scene.between: boards do not overlap along the " + names[j] + " axis");
      center[j] = (lo + hi) / 2;
      return hi - lo;
    });
    const [size, offset] = inset(span, g, "scene.between");
    return room({ ...f, t: Fr.point(f, V.add(center, offset)) }, size, { refs: [first, second], axis: i, steps: [{ between: true, gap: o.gap }] });
  };
})();
