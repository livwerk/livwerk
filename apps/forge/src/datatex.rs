use crate::stage::{Stage, Tex};
use engine_api::ApiError;
use engine_assets::datamap::DataPacker;
use std::sync::Arc;

pub fn from_mr(st: &mut Stage, mr: &str, ao: Option<&str>) -> Result<String, ApiError> {
    let m = st.tex(mr)?.clone();
    let a = ao.map(|n| st.tex(n).cloned()).transpose()?;
    let pack = DataPacker::new(1.0, 1.0, if a.is_some() { 1.0 } else { 0.0 });
    let mut out = Tex::new(m.w, m.h, false);
    for y in 0..m.h {
        for x in 0..m.w {
            let o = a.as_ref().map(|t| t.at(x * t.w / m.w.max(1), y * t.h / m.h.max(1))[0]);
            out.put(x, y, pack.texel(Some(m.at(x, y)), o, None));
        }
    }
    let name = format!("{mr}.data");
    st.texs.insert(name.clone(), Arc::new(out));
    Ok(name)
}

