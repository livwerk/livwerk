use crate::blend_concurve::{CurveNow, CurveShape, Hook};
use crate::blend_obj::Scene;
use std::rc::Rc;

impl Scene<'_> {
    pub(crate) fn curve_now(&self, ob: u64) -> Option<Rc<CurveNow>> {
        let shape = self.curves.borrow().get(&ob).cloned();
        let shape = match shape {
            Some(s) => s,
            None => {
                let s = self.read_curve(ob).ok().flatten().map(Rc::new);
                self.curves.borrow_mut().insert(ob, s.clone());
                s
            }
        }?;
        let mut ctime = shape.ctime;
        if let Some((act, slot)) = shape.time_action {
            if let Some(a) = self.acts.iter().find(|a| a.addr == act) {
                if let Some(c) = a.curves.iter().find(|c| c.path == "eval_time" && !c.muted && (!a.layered || c.slot == slot)) {
                    ctime = c.eval(self.frame.get());
                }
            }
        }
        Some(Rc::new(CurveNow { shape, world: self.world(ob)?, ctime }))
    }

    fn read_curve(&self, ob: u64) -> Result<Option<CurveShape>, engine_api::ApiError> {
        let b = self.b;
        let Some(o) = b.view_as(ob, "Object")? else { return Ok(None) };
        let data = o.ptr("data")?;
        if b.block_at(data).map(|k| &k.code[..2]) != Some(b"CU") {
            return Ok(None);
        }
        let Some(cu) = b.view_as(data, "Curve")? else { return Ok(None) };
        let c = crate::blend_curve::read(b, &cu)?;
        let mut time_action = None;
        if let Some(adt) = if cu.has("adt") { cu.deref("adt", "AnimData")? } else { None } {
            let a = adt.ptr("action")?;
            if a != 0 {
                time_action = Some((a, if adt.has("slot_handle") { adt.int("slot_handle")? } else { 0 }));
            }
        }
        let mut hooks = Vec::new();
        for (st, md) in o.list_at("modifiers", "ModifierData", 1000)? {
            if md.int("mode")? & 3 == 0 {
                continue;
            }
            if st != "HookModifierData" {
                self.odd.borrow_mut().insert(format!("{} (the {} modifier on the curve was not applied)", crate::cmd_blend::id_name(&o)?, st.strip_suffix("ModifierData").unwrap_or(st)));
                continue;
            }
            let Some(h) = b.view_as(b.addr_at(md.at), "HookModifierData")? else { continue };
            let n = h.pick(&["indexar_num", "totindex"]).map_or(Ok(0), |f| h.int(f))?.clamp(0, 1 << 20) as usize;
            let mut index = Vec::new();
            if let Some(blk) = b.block_at(h.ptr("indexar")?).filter(|k| k.len >= n * 4) {
                for i in 0..n {
                    index.push(b.u32_at(blk.start + i * 4)?);
                }
            }
            hooks.push(Hook { ob: h.ptr("object")?, sub: h.text("subtarget")?, parentinv: crate::blend_rig::m4(&h.f32n("parentinv", 16)?), force: h.f32("force")?, falloff: h.f32("falloff")? != 0.0 && h.int("falloff_type")? != 0, index });
        }
        Ok(Some(CurveShape { path: c.path(), bounds: c.bounds(), pathlen: c.pathlen, cyclic: c.nurbs.first().is_some_and(|n| n.cyclic), clamp: c.flag & (1 << 5) != 0, ctime: c.ctime, time_action, hooks, curve: c }))
    }
}
