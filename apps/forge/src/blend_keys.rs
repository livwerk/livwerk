use crate::blend::{Blend, View};
use crate::blend_anim::Act;
use crate::clip::MTrack;
use engine_api::ApiError;

pub struct Block {
    pub name: String,
    pub co: Vec<[f32; 3]>,
    pub value: f32,
    pub range: (f32, f32),
    pub rel: usize,
    pub mute: bool,
    pub vgroup: String,
}

pub struct Keys {
    pub blocks: Vec<Block>,
    pub refkey: usize,
    pub action: Option<(u64, i64)>,
}

pub fn read(b: &Blend, me: &View, nv: usize) -> Result<(Option<Keys>, bool), ApiError> {
    let Some(key) = (if me.has("key") { me.deref("key", "Key")? } else { None }) else { return Ok((None, false)) };
    if key.int("type")? != 1 {
        return Ok((None, true));
    }
    let refaddr = key.ptr("refkey")?;
    let (mut blocks, mut refkey) = (Vec::new(), 0usize);
    for kb in key.list("block", "KeyBlock", 100_000)? {
        if b.addr_at(kb.at) == refaddr {
            refkey = blocks.len();
        }
        let mut co = Vec::new();
        if kb.int("totelem")?.max(0) as usize == nv {
            if let Some(blk) = b.block_at(kb.ptr("data")?).filter(|k| k.len >= nv * 12) {
                for i in 0..nv {
                    let at = blk.start + i * 12;
                    co.push([b.f32_at(at)?, b.f32_at(at + 4)?, b.f32_at(at + 8)?]);
                }
            }
        }
        let (lo, hi) = (kb.f32("slidermin")?, kb.f32("slidermax")?);
        let range = (lo.min(hi), lo.max(hi));
        blocks.push(Block { name: kb.text("name")?, co, value: kb.f32("curval")?.clamp(range.0, range.1), range, rel: kb.int("relative")?.max(0) as usize, mute: kb.int("flag")? & 1 != 0, vgroup: kb.text("vgroup")? });
    }
    if blocks.get(refkey).is_none_or(|k| k.co.is_empty()) {
        return Ok((None, false));
    }
    let mut action = None;
    if let Some(adt) = if key.has("adt") { key.deref("adt", "AnimData")? } else { None } {
        let a = adt.ptr("action")?;
        if a != 0 {
            action = Some((a, if adt.has("slot_handle") { adt.int("slot_handle")? } else { 0 }));
        }
    }
    Ok((Some(Keys { blocks, refkey, action }), false))
}

impl Keys {
    pub fn usable(&self) -> Vec<usize> {
        (0..self.blocks.len()).filter(|k| *k != self.refkey && !self.blocks[*k].mute && !self.blocks[*k].co.is_empty() && self.blocks.get(self.blocks[*k].rel).is_some_and(|r| !r.co.is_empty())).collect()
    }

    pub fn layers(&self, groups: &[String], dv: Option<&[Vec<(u32, f32)>]>) -> (Vec<[f32; 3]>, Vec<Vec<[f32; 3]>>) {
        let base = self.blocks[self.refkey].co.clone();
        let layers = self
            .usable()
            .into_iter()
            .map(|k| {
                let (kb, rb) = (&self.blocks[k], &self.blocks[self.blocks[k].rel]);
                let g = groups.iter().position(|n| !kb.vgroup.is_empty() && *n == kb.vgroup);
                (0..base.len())
                    .map(|v| {
                        let w = match (kb.vgroup.is_empty(), g, dv) {
                            (true, _, _) => 1.0,
                            (false, Some(g), Some(dv)) => dv.get(v).and_then(|ws| ws.iter().find(|x| x.0 as usize == g)).map_or(0.0, |x| x.1),
                            _ => 0.0,
                        };
                        [0, 1, 2].map(|c| base[v][c] + (kb.co[v][c] - rb.co[v][c]) * w)
                    })
                    .collect()
            })
            .collect();
        (base, layers)
    }

    pub fn track(&self, acts: &[Act], obj: &str, fps: f32) -> Option<(String, f32, MTrack)> {
        let (addr, slot) = self.action?;
        let act = acts.iter().find(|a| a.addr == addr)?;
        let usable = self.usable();
        let curves: Vec<Option<&crate::blend_anim::Curve>> = usable
            .iter()
            .map(|k| {
                let path = format!("key_blocks[\"{}\"].value", self.blocks[*k].name.replace('\\', "\\\\").replace('"', "\\\""));
                act.curves.iter().find(|c| c.path == path && !c.muted && (!act.layered || c.slot == slot))
            })
            .collect();
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for c in curves.iter().flatten() {
            if let Some((a, b)) = c.range() {
                (lo, hi) = (lo.min(a), hi.max(b));
            }
        }
        if lo > hi {
            return None;
        }
        let (f0, f1) = (lo.floor(), hi.ceil());
        let n = ((f1 - f0) as usize + 1).min(20_000);
        let (mut times, mut vals) = (Vec::with_capacity(n), Vec::with_capacity(n * usable.len()));
        for i in 0..n {
            times.push(i as f32 / fps);
            for (k, c) in usable.iter().zip(&curves) {
                let kb = &self.blocks[*k];
                vals.push(c.map_or(kb.value, |c| c.eval(f0 + i as f32).clamp(kb.range.0, kb.range.1)));
            }
        }
        Some((act.name.clone(), f0, MTrack { obj: obj.to_string(), names: usable.iter().map(|k| self.blocks[*k].name.clone()).collect(), times, vals, step: false }))
    }
}

pub struct KeyDrv {
    pub rig: usize,
    pub obj: String,
    pub key: String,
    pub range: (f32, f32),
    pub stored: f32,
    pub drv: crate::blend_drv::Driver,
}

pub fn drivers(b: &Blend, me: &View, arms: &[crate::blend_rig::Arm], obj: &str, keys: &Keys) -> Result<(Vec<KeyDrv>, usize), ApiError> {
    let (mut out, mut skipped) = (Vec::new(), 0usize);
    let Some(key) = (if me.has("key") { me.deref("key", "Key")? } else { None }) else { return Ok((out, 0)) };
    let Some(adt) = (if key.has("adt") { key.deref("adt", "AnimData")? } else { None }) else { return Ok((out, 0)) };
    let usable = keys.usable();
    let tar_size = b.dna.find("DriverTarget").map_or(0, |s| b.dna.structs[s].size);
    for f in adt.list("drivers", "FCurve", 1_000_000)? {
        let Some(d) = f.deref("driver", "ChannelDriver")? else { continue };
        let curve = crate::blend_anim::curve(&f, 0)?;
        if curve.muted || d.int("flag")? & 1 != 0 {
            continue;
        }
        let Some(k) = usable.iter().copied().find(|k| curve.path == format!("key_blocks[\"{}\"].value", keys.blocks[*k].name.replace('\\', "\\\\").replace('"', "\\\""))) else {
            skipped += 1;
            continue;
        };
        let mut rig = None;
        for v in d.list("variables", "DriverVar", 4096)? {
            let first = v.sub("targets")?;
            for t in 0..v.int("num_targets")?.clamp(0, 8) as usize {
                let id = View { b, st: first.st, at: first.at + t * tar_size }.ptr("id")?;
                rig = rig.or(arms.iter().position(|a| a.ob == id));
            }
        }
        let Some(r) = rig else {
            skipped += 1;
            continue;
        };
        let (ty, vars, expr, python) = crate::blend_drv::body(b, &d, arms[r].ob, &arms[r].bones, &arms[r].chans)?;
        if python {
            skipped += 1;
            continue;
        }
        let kb = &keys.blocks[k];
        out.push(KeyDrv { rig: r, obj: obj.to_string(), key: kb.name.clone(), range: kb.range, stored: kb.value, drv: crate::blend_drv::Driver { prop: crate::blend_drv::Prop::Other, ty, expr, vars, curve, lag: false } });
    }
    Ok((out, skipped))
}
