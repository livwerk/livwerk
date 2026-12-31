use crate::scene::RScene;
use engine_core_trace::{Frame, Shot};

pub fn render(shot: &Shot, sc: &RScene, w: u32, h: u32, spp: u32) -> Result<(Frame,u64),String> {
    let s = &sc.soup;
    let (kinds, copies) = crowds(sc);
    let soup = livwerk_gpu::Soup { pos:&s.pos, nrm:&s.nrm, uv:&s.uv, col:&s.col, mat:&s.mat, obj:&s.obj, live:&[], kinds, copies, lo:sc.lo, hi:sc.hi };
    livwerk_gpu::render(shot,&soup,&sc.sc,w,h,spp)
}

fn crowds(sc: &RScene) -> (Vec<livwerk_gpu::Kind<'_>>, Vec<livwerk_gpu::Copied>) {
    let kinds = sc.bvh.protos.iter().map(|p| livwerk_gpu::Kind { pos: &p.soup.pos, nrm: &p.soup.nrm, uv: &p.soup.uv, col: &p.soup.col, mat: &p.soup.mat }).collect();
    (kinds, sc.bvh.list.iter().map(|x| livwerk_gpu::Copied { kind: x.proto, xf: x.xf, mat: x.mat, obj: x.obj }).collect())
}

