use crate::disk::{self, touch};
use crate::digest::{Hash, In, Out, Pack, Sink};
use crate::shelf::{Digest, Log, Shelf};
use crate::solid::Memo;
use crate::stage::{Alpha, Stage};
use engine_api::{Command, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

#[path = "keep_hold.rs"]
mod hold;
use hold::reads;

const FILES: usize = 20_000;
const TRACES: usize = 12;
const LEAST_MS: f64 = 40.0;

const NEVER: &[&str] = &["clean.low", "figure.", "hair.", "fur.", "clip.", "shapekey.", "head.", "shape.", "file.", "ref.", "img.", "mat.", "stage.list", "stage.shade", "stage.contact", "stage.note", "stage.gear", "stage.links", "stage.names", "stage.wear", "stage.spot", "film.frames", "film.video", "film.sky", "film.mark", "film.clash", "film.cut", "tex.save", "sculpt.probe", "stock.plan", "mesh.box", "mesh.cylinder", "mesh.sphere", "mesh.torus", "mesh.capsule", "mesh.plane", "mesh.raw", "mesh.delete", "mesh.move", "mesh.copy", "mesh.place", "mesh.array", "mesh.lathe", "mesh.extrude", "mesh.sweep", "mesh.check", "view.pick", "sim."];
const SEEN: &[&str] = &["film.", "view."];

pub fn alpha_out(a: Alpha) -> f32 {
    match a {
        Alpha::Opaque => -1.0,
        Alpha::Blend => -2.0,
        Alpha::Mask(x) => x.max(0.0),
    }
}

pub fn alpha_in(x: f32) -> Option<Alpha> {
    Some(if x == -1.0 { Alpha::Opaque } else if x == -2.0 { Alpha::Blend } else { Alpha::Mask(x) })
}

pub struct Keep {
    dir: PathBuf,
    maker: u128,
    mood: u128,
    pub hits: usize,
    pub saved_ms: f64,
}

struct Trace {
    reads: Vec<(u32, String, Option<u128>)>,
    names: Vec<(u32, u128)>,
    load: u128,
}

fn put_h(h: u128, s: &mut impl Sink) {
    (0..4).for_each(|k| s.word((h >> (k * 32)) as u32));
}

fn get_h(r: &mut In) -> Option<u128> {
    (0..4).try_fold(0u128, |h, k| Some(h | (r.word()? as u128) << (k * 32)))
}

fn file_mark(p: &Path, h: &mut Hash) {
    if let Ok(b) = std::fs::read(p) {
        h.word(b.len() as u32);
        h.bytes(&b);
    }
}

fn walk(v: &Value, key: &str, seen: bool, h: &mut Hash) {
    h.word(match v { Value::Null => 0, Value::Bool(_) => 1, Value::Number(_) => 2, Value::String(_) => 3, Value::Array(_) => 4, Value::Object(m) => 5 + m.len() as u32 });
    match v {
        Value::Object(m) => m.iter().for_each(|(k, x)| {
            h.text(k);
            walk(x, k, seen, h);
        }),
        Value::Array(l) => {
            h.word(l.len() as u32);
            l.iter().for_each(|x| walk(x, key, seen, h));
        }
        Value::String(s) => {
            h.text(s);
            if !(seen && ["path", "dir", "out", "passes"].contains(&key)) && s.len() < 1000 && s.contains('.') && Path::new(s).is_file() {
                file_mark(Path::new(s), h);
            }
        }
        x => h.text(&x.to_string()),
    }
}

pub fn dir_default() -> Option<PathBuf> {
    if cfg!(target_arch = "wasm32") {
        return Some("/cache".into());
    }
    if let Some(d) = crate::setting("CACHE").and_then(|v| v.into_string().ok()) {
        return (!d.is_empty() && d != "0").then(|| PathBuf::from(d));
    }
    let base = std::env::var("LOCALAPPDATA").ok().or_else(|| std::env::var("XDG_CACHE_HOME").ok()).map(PathBuf::from).or_else(|| std::env::var("HOME").ok().map(|h| PathBuf::from(h).join(".cache")))?;
    Some(base.join("livwerk-cache"))
}

static ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn shared() -> Option<Keep> {
    if !ON.load(std::sync::atomic::Ordering::Relaxed) {
        return None;
    }
    dir_default().and_then(Keep::open)
}

pub fn share(on: bool) {
    ON.store(on, std::sync::atomic::Ordering::Relaxed);
}

impl Keep {
    pub fn open(dir: PathBuf) -> Option<Keep> {
        std::fs::create_dir_all(&dir).ok()?;
        let mut h = Hash::default();
        h.text("local-2");
        h.text(&crate::version::line(true));
        if let Some(m) = std::env::current_exe().ok().and_then(|p| std::fs::metadata(p).ok()) {
            h.word(m.len() as u32);
            h.word(m.modified().ok().and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as u32));
        }
        Some(Keep { dir, maker: h.end(), mood: 0, hits: 0, saved_ms: 0.0 })
    }

    pub fn also(&mut self, more: &str) {
        let mut h = Hash::default();
        put_h(self.maker, &mut h);
        h.text(more);
        self.maker = h.end();
    }

    pub fn stamp(&self, h: &mut Hash) {
        put_h(self.maker, h);
    }

    pub fn load(&self, key: u128, ext: &str) -> Option<Vec<u8>> {
        let p = self.at(key, ext);
        let b = disk::read(&p).ok()?;
        let (sum, body) = b.split_at_checked(16)?;
        let mut h = Hash::default();
        h.bytes(body);
        if sum != h.end().to_le_bytes() {
            disk::drop_file(&p);
            return None;
        }
        touch(&p);
        Some(body.to_vec())
    }

    pub fn save(&self, key: u128, ext: &str, body: &[u8]) {
        if cfg!(target_arch = "wasm32") && ["u", "h"].contains(&ext) {
            return;
        }
        let mut h = Hash::default();
        h.bytes(body);
        self.write(&self.at(key, ext), &[&h.end().to_le_bytes(), body].concat());
    }

    pub fn feel(&mut self, c: Option<&Command>, name: &str, args: &Value) {
        if name == "film.sky" || name.starts_with("ref.") || c.is_some_and(|c| c.plugin != "forge" && !c.readonly) {
            let mut h = Hash::default();
            put_h(self.mood, &mut h);
            h.text(name);
            walk(args, "", false, &mut h);
            self.mood = h.end();
        }
    }

    pub fn key(&self, c: Option<&Command>, name: &str, args: &Value) -> Option<u128> {
        if c?.plugin != "forge" || NEVER.iter().any(|p| name == *p || p.ends_with('.') && name.starts_with(p)) {
            return None;
        }
        let seen = SEEN.iter().any(|p| name.starts_with(p));
        let mut h = Hash::default();
        put_h(self.maker, &mut h);
        h.text(name);
        walk(args, "", seen, &mut h);
        if seen && name != "film.shot" {
            put_h(self.mood, &mut h);
        }
        let quick = if name == "tex.surface" { crate::surface::QUICK.load(std::sync::atomic::Ordering::Relaxed) } else { 0 };
        let whole = h.end();
        if quick == 0 || disk::has(&self.at(whole, "t")) {
            return Some(whole);
        }
        let mut h = Hash::default();
        put_h(whole, &mut h);
        h.word(quick as u32);
        Some(h.end())
    }

    fn at(&self, h: u128, ext: &str) -> PathBuf {
        self.dir.join(format!("{h:032x}.{ext}"))
    }

    fn traces(&self, key: u128) -> Vec<Trace> {
        let Ok(b) = disk::read(&self.at(key, "t")) else { return Vec::new() };
        let mut r = In(&b);
        let mut out = Vec::new();
        while let Some(n) = r.word() {
            let one = (|| {
                let reads = (0..n).map(|_| Some((r.word()?, r.text()?, if r.word()? == 1 { Some(get_h(&mut r)?) } else { None }))).collect::<Option<Vec<_>>>()?;
                let k = r.word()?;
                let names = (0..k).map(|_| Some((r.word()?, get_h(&mut r)?))).collect::<Option<Vec<_>>>()?;
                Some(Trace { reads, names, load: get_h(&mut r)? })
            })();
            match one {
                Some(t) => out.push(t),
                None => break,
            }
        }
        out
    }

    pub fn own(&self, k: u128) -> u128 {
        let mut h = Hash::default();
        put_h(self.maker, &mut h);
        put_h(k, &mut h);
        h.end()
    }

    pub fn find(&mut self, key: u128, st: &mut Stage) -> Option<Value> {
        let t = self.traces(key).into_iter().find(|t| t.reads.iter().all(|(s, k, h)| st.digest_at(*s, k) == *h) && t.names.iter().all(|(s, h)| st.names_at(*s) == Some(*h)))?;
        if let Some(had) = BODY.get(t.load) {
            had.puts.iter().for_each(|x| x.clone().lay(st));
            self.hits += 1;
            self.saved_ms += had.ms as f64;
            return Some(had.told.clone());
        }
        let p = self.at(t.load, "b");
        let b = disk::read(&p).ok()?;
        touch(&p);
        let mut r = In(&b);
        let ms = f32::get(&mut r)?;
        let v: Value = serde_json::from_str(&r.text()?).ok()?;
        let n = r.word()?;
        let mut puts: Vec<Put> = Vec::new();
        for _ in 0..n {
            let (s, k) = (r.word()?, r.text()?);
            puts.push(match s {
                0 => Put::Obj(k, held(&mut r)?),
                1 => Put::Mat(k, held(&mut r)?),
                2 => Put::Tex(k, held(&mut r)?),
                3 => Put::Tile(k, held(&mut r)?),
                _ => return None,
            });
        }
        let n = r.word()?;
        for _ in 0..n {
            let (path, len) = (r.text()?, r.word()? as usize);
            std::fs::write(&path, r.take(len)?).ok()?;
        }
        if n == 0 {
            BODY.put(t.load, Arc::new(Body { puts: puts.clone(), told: v.clone(), ms }));
        }
        puts.into_iter().for_each(|x| x.lay(st));
        touch(&p);
        self.hits += 1;
        self.saved_ms += ms as f64;
        Some(v)
    }

    pub fn store(&mut self, key: u128, st: &Stage, logs: [Log; 6], v: &Value, files: &[PathBuf], ms: f64) {
        if ms < LEAST_MS && v["rough"] != true || !logs[4].wrote.is_empty() || !logs[5].wrote.is_empty() {
            return;
        }
        #[cfg(target_arch = "wasm32")]
        if files.is_empty() {
            return self.hold(key, st, &logs, v, ms);
        }
        let mut o = Out::default();
        (ms as f32).put(&mut o);
        o.text(&v.to_string());
        o.word(logs[..4].iter().map(|l| l.wrote.len() as u32).sum());
        fn all<V: Pack + Digest>(o: &mut Out, k: u32, l: &Log, s: &Shelf<V>) {
            for n in &l.wrote {
                o.word(k);
                o.text(n);
                match s.peek(n) {
                    Some(x) => {
                        o.word(1);
                        x.put(o);
                    }
                    None => o.word(0),
                }
            }
        }
        all(&mut o, 0, &logs[0], &st.objs);
        all(&mut o, 1, &logs[1], &st.mats);
        all(&mut o, 2, &logs[2], &st.texs);
        all(&mut o, 3, &logs[3], &st.tiles);
        o.word(files.len() as u32);
        for f in files {
            let Ok(b) = std::fs::read(f) else { return };
            o.text(&f.display().to_string());
            o.word(b.len() as u32);
            o.bytes(&b);
        }
        if ms < o.0.len() as f64 / 4e5 && v["rough"] != true {
            return;
        }
        let (id, mut t) = reads(key, st, &logs);
        if !self.write(&self.at(id, "b"), &o.0) {
            return;
        }
        self.trace(key, &mut t);
    }

    fn trace(&self, key: u128, t: &mut Out) {
        let p = self.at(key, "t");
        let old = disk::read(&p).unwrap_or_default();
        if self.traces(key).len() < TRACES {
            t.0.extend_from_slice(&old);
        }
        self.write(&p, &t.0);
    }

    fn write(&self, p: &Path, b: &[u8]) -> bool {
        disk::write(p, b)
    }

    pub fn tidy(&self, since: SystemTime) {
        #[cfg(target_arch = "wasm32")]
        disk::tidy(48_000_000);
        let Ok(l) = std::fs::read_dir(&self.dir) else { return };
        let mut all: Vec<(SystemTime, u64, PathBuf)> = l.flatten().filter_map(|e| {
            let m = e.metadata().ok()?;
            m.is_file().then(|| (m.modified().unwrap_or(SystemTime::UNIX_EPOCH), m.len(), e.path()))
        }).collect();
        let limit = crate::setting("CACHE_GB").and_then(|v| v.to_str()?.parse().ok()).map_or(2e9, |g: f64| g * 1e9) as u64;
        let mut sum: u64 = all.iter().map(|x| x.1).sum();
        if sum <= limit && all.len() <= FILES {
            return;
        }
        all.sort();
        let mut n = all.len();
        for (when, size, p) in all {
            if when >= since || sum <= limit / 4 * 3 && n <= FILES / 4 * 3 {
                break;
            }
            if std::fs::remove_file(p).is_ok() {
                sum -= size;
                n -= 1;
            }
        }
    }
}

type Held<V> = Option<(V, u128)>;

#[derive(Clone)]
enum Put {
    Obj(String, Held<crate::stage::Obj>),
    Mat(String, Held<crate::stage::Mat>),
    Tex(String, Held<Arc<crate::stage::Tex>>),
    Tile(String, Held<[f32; 2]>),
}

struct Body {
    puts: Vec<Put>,
    told: Value,
    ms: f32,
}

static BODY: Memo<Arc<Body>> = Memo::new();

pub fn trim() {
    BODY.trim(3);
}

fn held<V: Pack + Digest>(r: &mut In) -> Option<Held<V>> {
    let v: Option<V> = Pack::get(r)?;
    Some(v.map(|v| { let h = v.digest(); (v, h) }))
}

impl Put {
    fn lay(self, st: &mut Stage) {
        fn set<V: Digest>(s: &mut Shelf<V>, k: String, v: Held<V>) {
            match v {
                Some((v, h)) => s.insert_as(k, v, h),
                None => drop(s.remove(&k)),
            }
        }
        match self {
            Put::Obj(k, v) => set(&mut st.objs, k, v),
            Put::Mat(k, v) => set(&mut st.mats, k, v),
            Put::Tex(k, v) => set(&mut st.texs, k, v),
            Put::Tile(k, v) => set(&mut st.tiles, k, v),
        }
    }
}
