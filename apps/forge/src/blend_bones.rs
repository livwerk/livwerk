use crate::blend::{Blend, View};
use crate::blend_anim::{self, Act};
use crate::blend_assets::to_engine;
use crate::blend_mesh::{self as bm, M4};
use crate::blend_rig::{self, Arm};
use crate::blend_skin;
use crate::glb_in::Loaded;
use engine_api::ApiError;

pub struct Bones {
    id: String,
    pub(crate) arms: Vec<Arm>,
    pub(crate) acts: Vec<Act>,
    pub morph_tracks: Vec<crate::blend_clips::MorphJob>,
    pub key_drivers: Vec<crate::blend_keys::KeyDrv>,
    used: Vec<bool>,
    pub(crate) fps: f32,
    pub notes: Vec<String>,
    skinned: usize,
    over4: usize,
    lost_max: f32,
    unbound: usize,
    dual_quat: usize,
    mirrored: usize,
    followers: usize,
    solve: bool,
    baked: Option<crate::blend_clips::Baked>,
}

pub type Skin = (String, Vec<[u16; 4]>, Vec<[f32; 4]>);

impl Bones {
    pub fn new(b: &Blend, id: &str, solve: bool, baked: Option<&std::path::Path>) -> Result<Bones, ApiError> {
        let baked = match baked {
            Some(p) => {
                let bytes = std::fs::read(p).map_err(|e| crate::cmd_io::io_err("read file", p, e))?;
                Some(crate::npz::read(&bytes).map_err(|e| ApiError::new("bad_file", format!("Cannot read the baked poses: {e}")))?)
            }
            None => None,
        };
        let arms = blend_rig::armatures(b)?;
        let used = vec![false; arms.len()];
        Ok(Bones { id: id.to_string(), arms, acts: blend_anim::actions(b)?, morph_tracks: Vec::new(), key_drivers: Vec::new(), used, fps: crate::blend_rigrep::timing(b)?.0, notes: Vec::new(), skinned: 0, over4: 0, lost_max: 0.0, unbound: 0, dual_quat: 0, mirrored: 0, followers: 0, solve, baked })
    }

    fn rig_name(&self, k: usize) -> String {
        format!("{}.{}", self.id, self.arms[k].ob_name)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn skin(&mut self, ob: &View, me: &View, name: &str, src: &[u32], origin: Option<&[(u32, u8)]>, mirrors: usize, pos: &[[f32; 3]], obw: &M4) -> Result<Option<Skin>, ApiError> {
        let Some(am) = blend_skin::arm_mod(ob)? else { return Ok(None) };
        let Some(k) = self.arms.iter().position(|a| a.ob == am.target) else { return Ok(None) };
        if self.arms[k].world.is_none() {
            self.notes.push(format!("Object {name}: its armature {} hangs on a bone or vertex of something else, so its place cannot be computed. Read without the armature", self.arms[k].ob_name));
            return Ok(None);
        }
        let Some(dv) = blend_skin::dverts(me)? else {
            self.notes.push(format!("Object {name} has an armature modifier but no vertex group weights. Read without the armature"));
            return Ok(None);
        };
        let groups = blend_skin::groups(ob, me)?;
        let a = &self.arms[k];
        let bone_of: Vec<Option<u16>> = groups.iter().map(|g| a.bones.iter().position(|x| x.deform() && &x.name == g).map(|i| (i + 1) as u16)).collect();
        let (per, stray) = blend_skin::resolve(&dv, &bone_of);
        let variants = origin.map(|_| {
            let fm = blend_skin::flip_map(&groups);
            let flipped: Vec<Option<u16>> = (0..groups.len()).map(|g| bone_of[fm[g]]).collect();
            let merged: Vec<Vec<(u32, f32)>> = dv.iter().map(|ws| blend_skin::flip_merged(ws, &fm)).collect();
            (blend_skin::resolve(&dv, &flipped).0, blend_skin::resolve(&merged, &bone_of).0)
        });
        let (_, segs) = crate::blend_bbskin::plan(a);
        let to_arm = a.world.and_then(|w| bm::invert(&w)).map(|iw| bm::mul(&iw, obw));
        let mut st = blend_skin::Stats { stray_groups: stray, ..blend_skin::Stats::default() };
        let (mut joints, mut weights) = (Vec::with_capacity(src.len()), Vec::with_capacity(src.len()));
        for v in src {
            let (o, how) = origin.and_then(|og| og.get(*v as usize).copied()).unwrap_or((*v, 0));
            let from = match (how, &variants) {
                (1, Some(x)) => &x.0,
                (2, Some(x)) => &x.1,
                _ => &per,
            };
            let mut hit: Vec<(u16, f32)> = Vec::new();
            let mut pairs: Vec<(usize, usize)> = Vec::new();
            for &(j, w) in from.get(o as usize).map_or(&[][..], |l| l.as_slice()) {
                match (segs.iter().find(|s| s.bone + 1 == j as usize), &to_arm, pos.get(*v as usize)) {
                    (Some(s), Some(m), Some(p)) => {
                        let (idx, t) = crate::blend_bbskin::split(&a.bones[s.bone], s.n, bm::apply(m, *p));
                        hit.push(((s.first + idx + 1) as u16, w * (1.0 - t)));
                        if t > 0.0 {
                            hit.push(((s.first + idx + 2) as u16, w * t));
                            pairs.push((hit.len() - 2, hit.len() - 1));
                        }
                    }
                    _ => hit.push((j, w)),
                }
            }
            while hit.iter().filter(|h| h.1 > 0.0).count() > 4 && !pairs.is_empty() {
                let k = (0..pairs.len()).min_by(|x, y| hit[pairs[*x].0].1.min(hit[pairs[*x].1].1).total_cmp(&hit[pairs[*y].0].1.min(hit[pairs[*y].1].1))).unwrap();
                let (p, q) = pairs.swap_remove(k);
                let (keep, drop) = if hit[p].1 >= hit[q].1 { (p, q) } else { (q, p) };
                hit[keep].1 += hit[drop].1;
                hit[drop].1 = 0.0;
            }
            hit.retain(|h| h.1 > 0.0);
            let (j, w) = blend_skin::cap(hit, &mut st);
            joints.push(j);
            weights.push(w);
        }
        self.used[k] = true;
        self.skinned += 1;
        self.over4 += st.over4;
        self.lost_max = self.lost_max.max(st.lost_max);
        self.unbound += st.unbound;
        self.dual_quat += (am.deformflag & 4 != 0) as usize;
        let mut left = mirrors;
        let before: Vec<&String> = am.before.iter().filter(|m| !(m.as_str() == "Mirror" && left > 0 && { left -= 1; true })).collect();
        if !before.is_empty() {
            self.notes.push(format!("Object {name}: {} before the armature modifier was not applied (a mirrored mesh stays half, a subdivided one stays coarse)", before.iter().map(|s| s.as_str()).collect::<Vec<_>>().join("、")));
        }
        if mirrors > 0 {
            self.mirrored += 1;
        }
        if am.deformflag & 2 != 0 && st.unbound > 0 {
            self.notes.push(format!("Object {name}: {} vertices have no vertex group and follow bone envelopes in Blender, which is not supported. They stay still", st.unbound));
        }
        if am.count > 1 || !am.mask.is_empty() {
            self.notes.push(format!("Object {name} has {} armature modifiers{}. Only the first is used, without its mask", am.count, if am.mask.is_empty() { String::new() } else { format!(", mask group {}", am.mask) }));
        }
        Ok(Some((self.rig_name(k), joints, weights)))
    }

    pub fn follow(&mut self, ob: &View) -> Result<Option<(M4, String, String)>, ApiError> {
        if ob.int("partype")? & 15 != 7 {
            return Ok(None);
        }
        let parent = ob.ptr("parent")?;
        let Some(k) = self.arms.iter().position(|a| a.ob == parent) else { return Ok(None) };
        let a = &self.arms[k];
        let (Some(world), bone) = (a.world, ob.text("parsubstr")?) else { return Ok(None) };
        let Some(x) = a.bones.iter().find(|x| x.name == bone) else { return Ok(None) };
        let mut t = x.arm;
        if x.flag & (1 << 23) == 0 {
            t[3] = [x.tail[0], x.tail[1], x.tail[2], 1.0];
        } else {
            t = crate::blend_mesh::ID4;
            t[3] = x.arm[3];
        }
        let m = bm::mul(&bm::mul(&bm::mul(&world, &t), &crate::blend_rig::m4(&ob.f32n("parentinv", 16)?)), &bm::local(ob)?);
        self.used[k] = true;
        self.followers += 1;
        Ok(Some((m, self.rig_name(k), bone)))
    }

    pub fn sticks(&mut self, out: &mut Loaded) {
        for k in 0..self.arms.len() {
            let a = &self.arms[k];
            let Some(world) = a.world else { continue };
            if a.bones.is_empty() {
                continue;
            }
            let mut mesh = engine_core_mesh::Mesh::new();
            let mi = mesh.mat(&format!("{}.default", self.id));
            let (mut joints, mut weights) = (Vec::new(), Vec::new());
            for (i, x) in a.bones.iter().enumerate() {
                let (head, tail) = ([x.arm[3][0], x.arm[3][1], x.arm[3][2]], x.tail);
                let (ax, az) = ([x.arm[0][0], x.arm[0][1], x.arm[0][2]], [x.arm[2][0], x.arm[2][1], x.arm[2][2]]);
                let r = x.length * 0.1;
                let mid: [f32; 3] = [0, 1, 2].map(|c| head[c] + (tail[c] - head[c]) * 0.1);
                let ring: Vec<[f32; 3]> = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)].iter().map(|(u, v)| [0, 1, 2].map(|c| mid[c] + (ax[c] * u + az[c] * v) * r)).collect();
                let base = mesh.nv() as u32;
                for p in [head, ring[0], ring[1], ring[2], ring[3], tail] {
                    mesh.push(to_engine(bm::apply(&world, p)), [0.0, 1.0, 0.0], [0.0, 0.0], [255; 4]);
                    joints.push([(i + 1) as u16, 0, 0, 0]);
                    weights.push([1.0, 0.0, 0.0, 0.0]);
                }
                for q in 0..4u32 {
                    let (p0, p1) = (base + 1 + q, base + 1 + (q + 1) % 4);
                    mesh.push_tri(base, p0, p1, mi);
                    mesh.push_tri(base + 5, p1, p0, mi);
                }
            }
            (mesh.joints, mesh.weights) = (joints, weights);
            engine_core_mesh::normals::auto(&mut mesh, 0.0);
            let mut obj = crate::stage::Obj::new(mesh);
            obj.rig = Some(self.rig_name(k));
            out.objs.push((format!("{}.{}.bones", self.id, a.ob_name), obj));
            self.used[k] = true;
            self.notes.push(format!("Armature {}: the file has no mesh for it (motion capture files hold only a skeleton), so stick bones were added as {}.{}.bones (one octahedron per bone) to make the motion visible", a.ob_name, self.id, a.ob_name));
        }
    }

    pub fn finish(mut self, b: &Blend, out: &mut Loaded) {
        if self.skinned > 0 {
            let mut s = format!("Skinned: {} objects", self.skinned);
            if self.over4 > 0 {
                s += &format!("; {} vertices follow more than 4 bones, the 4 strongest were kept (the worst vertex lost {:.0}% of its weight)", self.over4, self.lost_max * 100.0);
            }
            if self.unbound > 0 {
                s += &format!("; {} vertices match no deforming bone (they stay with the armature object)", self.unbound);
            }
            if self.dual_quat > 0 {
                s += &format!("; {} objects preserve volume in Blender (dual quaternions). Here skinning is linear: strongly bent joints get thinner", self.dual_quat);
            }
            self.notes.push(s);
        }
        if self.mirrored > 0 {
            self.notes.push(format!("{} skinned objects have a mirror modifier before the armature: it was applied, and the mirrored half uses the vertex groups of the other side", self.mirrored));
        }
        if self.followers > 0 {
            self.notes.push(format!("{} objects are parented to bones (robot parts, props): each moves with its bone as a whole", self.followers));
        }
        out.notes.append(&mut self.notes);
        crate::blend_clips::build(b, &self.id, &self.arms, &self.acts, &self.used, self.fps, self.solve, self.baked.as_ref(), &self.morph_tracks, &self.key_drivers, out);
    }
}
