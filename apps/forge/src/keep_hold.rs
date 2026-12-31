use super::*;

pub fn reads(key: u128, st: &Stage, logs: &[Log; 6]) -> (u128, Out) {
    let deps = [st.objs.before(&logs[0]), st.mats.before(&logs[1]), st.texs.before(&logs[2]), st.tiles.before(&logs[3]), st.rigs.before(&logs[4]), st.clips.before(&logs[5])];
    let mut t = Out::default();
    t.word(deps.iter().map(|d| d.0.len() as u32).sum());
    for (i, d) in deps.iter().enumerate() {
        for (k, h) in &d.0 {
            t.word(i as u32);
            t.text(k);
            t.word(h.is_some() as u32);
            if let Some(h) = h {
                put_h(*h, &mut t);
            }
        }
    }
    t.word(deps.iter().filter(|d| d.1.is_some()).count() as u32);
    for (i, h) in deps.iter().enumerate().filter_map(|(i, d)| Some((i, d.1?))) {
        t.word(i as u32);
        put_h(h, &mut t);
    }
    let mut id = Hash::default();
    put_h(key, &mut id);
    id.bytes(&t.0);
    let id = id.end();
    put_h(id, &mut t);
    (id, t)
}

#[cfg(target_arch = "wasm32")]
impl Keep {
    pub fn hold(&self, key: u128, st: &Stage, logs: &[Log; 6], v: &Value, ms: f64) {
        fn all<V: Digest + Clone>(l: &Log, s: &Shelf<V>, make: impl Fn(String, Held<V>) -> Put, out: &mut Vec<Put>) {
            out.extend(l.wrote.iter().map(|n| make(n.clone(), s.peek(n).map(|x| (x.clone(), s.digest_of(n).unwrap_or_else(|| x.digest()))))));
        }
        let mut puts = Vec::new();
        all(&logs[0], &st.objs, Put::Obj, &mut puts);
        all(&logs[1], &st.mats, Put::Mat, &mut puts);
        all(&logs[2], &st.texs, Put::Tex, &mut puts);
        all(&logs[3], &st.tiles, Put::Tile, &mut puts);
        let (id, mut t) = reads(key, st, logs);
        BODY.put(id, Arc::new(Body { puts, told: v.clone(), ms: ms as f32 }));
        self.trace(key, &mut t);
    }
}
