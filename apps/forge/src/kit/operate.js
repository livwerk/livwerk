"use strict";
(() => {
  const { Piece } = K;
  const SIDES = ["left", "right", "up", "down", "front", "back"];
  const under = (name, head) => name === head || name.startsWith(head + ".");
  K.openedBy = (p) => {
    const head = K.label(p), list = K.joints.filter((j) => !j.press && !j.led && !j.endless);
    const own = list.filter((j) => under(j.who, head)), got = own.length ? own : list.filter((j) => j.names.some((n) => under(n, head)));
    if (!got.length) throw new Error(K.say(p) + " has nothing to open in the finished model. Keep its .hinge or .rail");
    return got.map((j) => j.who);
  };
  K.operated = (states, clicks) => {
    const joints = K.joints.filter((j) => !j.led || j.lead), taken = new Set(clicks.flatMap((c) => c.ids));
    const controls = [...clicks, ...joints.filter((j) => !j.led && !j.press && !j.endless && !j.ids.every((id) => taken.has(id))).map((j) => ({ name: j.who, ids: j.ids, do: [{ open: [j.who] }] }))].sort((a, b) => a.ids.length - b.ids.length);
    if (!controls.length && !states.length) return null;
    return { version: 1, joints: joints.map((j) => j.who), controls, states };
  };
  Piece.prototype.button = function (travel = 0.002, side = "back") {
    if (!(Number.isFinite(travel) && travel > 0)) throw new Error(K.say(this) + " button expects how far it goes in, in meters: .button(0.002)");
    if (!SIDES.includes(side)) throw new Error(K.say(this) + " button direction must be " + SIDES.join(", ") + ", got " + side);
    if (this.game?.hinge) throw new Error(K.say(this) + " already turns on a hinge and cannot be a button");
    this.rail(side, [0, travel]);
    this.game = { ...this.game, rail: { ...this.game.rail, press: true } };
    return this;
  };
  const record = K.record0;
  K.record0 = () => {
    record();
    const data = K.interact();
    if (data) engine.call("stage.interact", data);
  };
})();
