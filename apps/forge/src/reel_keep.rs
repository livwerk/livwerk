use crate::digest::{Hash, Sink};
use crate::stage::{Stage, Tex};
use engine_api::Value;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

pub struct Roll {
    dir: PathBuf,
    size: (u32, u32),
}

const OLD: Duration = Duration::from_secs(14 * 86400);

fn key(st: &Stage, look: &str, a: &Value) -> Option<u128> {
    let mut h = Hash::default();
    crate::keep::shared()?.stamp(&mut h);
    h.text(look);
    for (k, v) in a.as_object()?.iter().filter(|(k, _)| k.as_str() != "path") {
        h.text(k);
        h.text(&v.to_string());
    }
    for shelf in 0..6 {
        let names: Vec<&String> = match shelf { 0 => st.objs.keys().collect(), 1 => st.mats.keys().collect(), 2 => st.texs.keys().collect(), 3 => st.tiles.keys().collect(), 4 => st.rigs.keys().collect(), _ => st.clips.keys().collect() };
        for n in names {
            h.text(n);
            let d = st.digest_at(shelf, n).unwrap_or(0);
            (0..4).for_each(|i| h.word((d >> (i * 32)) as u32));
        }
    }
    Some(h.end())
}

impl Roll {
    pub fn open(st: &Stage, look: &str, a: &Value, size: (u32, u32)) -> Option<Roll> {
        if cfg!(target_arch = "wasm32") || a["hdr"] == true {
            return None;
        }
        let all = crate::keep::dir_default()?.join("rolls");
        let now = SystemTime::now();
        for d in std::fs::read_dir(&all).into_iter().flatten().flatten() {
            if d.metadata().and_then(|m| m.modified()).is_ok_and(|t| now.duration_since(t).is_ok_and(|x| x > OLD)) {
                let _ = std::fs::remove_dir_all(d.path());
            }
        }
        let dir = all.join(format!("{:032x}", key(st, look, a)?));
        std::fs::create_dir_all(&dir).ok()?;
        Some(Roll { dir, size })
    }

    fn at(&self, i: usize) -> PathBuf {
        self.dir.join(format!("{i:05}.png"))
    }

    pub fn state(&self) -> Option<[f32; 2]> {
        let b = std::fs::read(self.dir.join("state")).ok()?;
        let at = |k: usize| Some(f32::from_le_bytes(b.get(k..k + 4)?.try_into().ok()?));
        Some([at(0)?, at(4)?])
    }

    pub fn have(&self, n: usize) -> usize {
        if self.state().is_none() {
            return 0;
        }
        (0..n).take_while(|i| self.at(*i).is_file()).count()
    }

    pub fn get(&self, i: usize) -> Option<Vec<u8>> {
        let im = engine_assets::img::decode(&std::fs::read(self.at(i)).ok()?).ok()?;
        (im.width == self.size.0 && im.height == self.size.1).then(|| im.data.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect())
    }

    pub fn put(&self, i: usize, px: &[u8], state: [f32; 2]) {
        if i == 0 {
            let _ = std::fs::write(self.dir.join("state"), state.map(f32::to_le_bytes).concat());
        }
        let t = Tex { w: self.size.0, h: self.size.1, px: px.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(), srgb: true };
        let part = self.dir.join("part.png");
        if crate::cmd_io::save_png(&part, &t).is_ok() {
            let _ = std::fs::rename(&part, self.at(i));
        }
    }

    pub fn done(self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}
