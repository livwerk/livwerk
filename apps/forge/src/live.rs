use crate::voice;
use engine_api::{Plugin, Value, json};
use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant, SystemTime};

const IDLE: u64 = 900;
const REST: Duration = Duration::from_millis(600);

static HOST: OnceLock<[PathBuf; 3]> = OnceLock::new();

pub fn hosted(files: [PathBuf; 3]) {
    let _ = HOST.set(files);
}

fn files() -> Vec<PathBuf> {
    HOST.get().map_or_else(|| std::env::current_exe().into_iter().collect(), |f| f.to_vec())
}

fn command(lead: &[&str]) -> Option<Command> {
    let mut words = lead.iter().map(PathBuf::from).chain(files().into_iter().take(2));
    let mut c = Command::new(words.next()?);
    c.args(words);
    Some(c)
}

fn stamp() -> String {
    let own: String = files().iter().map(|f| {
        let m = std::fs::metadata(f).ok();
        let when = m.as_ref().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
        format!("{}{}{when}", f.display(), m.map_or(0, |m| m.len()))
    }).collect();
    let mut env: Vec<String> = std::env::vars().filter(|(k, _)| k.starts_with("LIVWERK_") || k.starts_with("FORGE_")).map(|(k, v)| format!("{k}={v}")).collect();
    env.sort();
    format!("{:016x}", crate::fnv(format!("{own}{env:?}").as_bytes()))
}

fn home() -> Option<PathBuf> {
    let d = crate::keep::dir_default().unwrap_or_else(|| crate::temp().join("livwerk-cache"));
    std::fs::create_dir_all(&d).ok()?;
    Some(d)
}

fn reach(p: &Path) -> Option<(TcpStream, String)> {
    let j: Value = serde_json::from_str(&std::fs::read_to_string(p).ok()?).ok()?;
    let to = std::net::SocketAddr::from(([127, 0, 0, 1], j["port"].as_u64()? as u16));
    let s = TcpStream::connect_timeout(&to, Duration::from_millis(400)).ok()?;
    let _ = s.set_nodelay(true);
    Some((s, j["token"].as_str()?.to_string()))
}

fn start(stamp: &str) -> Option<()> {
    engine_core_lane::detach_streams();
    let mut c = command(&[])?;
    c.args(["--resident", stamp]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut c, 0);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
    c.spawn().ok().map(drop)
}

fn talk((mut s, token): (TcpStream, String), ask: Value) -> Option<Value> {
    let mut a = ask;
    a["token"] = json!(token);
    writeln!(s, "{a}").ok()?;
    let mut line = String::new();
    BufReader::new(s).read_line(&mut line).ok()?;
    serde_json::from_str(&line).ok()
}

pub fn send(argv: &[String]) -> Option<i32> {
    if argv.iter().any(|a| a == "-") {
        return None;
    }
    let (stamp, dir) = (stamp(), home()?);
    let at = dir.join(format!("live-{stamp}.json"));
    let mut line = reach(&at);
    if line.is_none() {
        start(&stamp)?;
        let t = Instant::now();
        while line.is_none() && t.elapsed() < Duration::from_secs(8) {
            std::thread::sleep(Duration::from_millis(15));
            line = reach(&at);
        }
    }
    let r = talk(line?, json!({"argv": argv, "cwd": std::env::current_dir().ok()?.display().to_string()}))?;
    voice::pour(&mut std::io::stdout().lock(), r["out"].as_str().unwrap_or_default().as_bytes());
    voice::pour(&mut std::io::stderr().lock(), r["err"].as_str().unwrap_or_default().as_bytes());
    Some(r["code"].as_i64().unwrap_or(1) as i32)
}

pub fn stop() -> usize {
    let Some(l) = home().and_then(|d| std::fs::read_dir(d).ok()) else { return 0 };
    l.flatten().map(|e| e.path()).filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("live-"))).filter(|p| {
        let got = reach(p).and_then(|l| talk(l, json!({"stop": true}))).is_some();
        let _ = std::fs::remove_file(p);
        got
    }).count()
}

fn warm(argv: &[String]) -> Option<std::process::Child> {
    let args: Vec<&str> = std::iter::once("warm").chain(argv.iter().skip(1).map(String::as_str)).collect();
    let quiet = |c: &mut Command| c.args(&args).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().ok();
    #[cfg(unix)]
    if let Some(c) = quiet(&mut command(&["nice", "-n10"])?) {
        return Some(c);
    }
    let mut c = command(&[])?;
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_4000);
    quiet(&mut c)
}

static ON: AtomicBool = AtomicBool::new(false);

pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

fn watch(s: TcpStream, at: PathBuf) -> Arc<AtomicBool> {
    let done = Arc::new(AtomicBool::new(false));
    let over = done.clone();
    std::thread::spawn(move || {
        loop {
            let gone = match s.peek(&mut [0]) {
                Ok(n) => n == 0,
                Err(e) => !matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted),
            };
            if over.load(Ordering::Acquire) {
                return;
            }
            if gone {
                let _ = std::fs::remove_file(&at);
                std::process::exit(1);
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    });
    done
}

pub fn serve(stamp: &str, extra: &[&dyn Plugin]) -> i32 {
    ON.store(true, Ordering::Relaxed);
    let (Some(dir), Ok(l)) = (home(), TcpListener::bind(("127.0.0.1", 0))) else { return 1 };
    let token = format!("{:016x}{:016x}", dice(), dice());
    let at = dir.join(format!("live-{stamp}.json"));
    let port = l.local_addr().map_or(0, |a| a.port());
    if l.set_nonblocking(true).is_err() || std::fs::write(&at, json!({"port": port, "token": token, "pid": std::process::id()}).to_string()).is_err() {
        return 1;
    }
    let mut last = Instant::now();
    let (mut next, mut child): (Option<Vec<String>>, Option<std::process::Child>) = (None, None);
    while last.elapsed().as_secs() < IDLE {
        let Ok((s, _)) = l.accept() else {
            if last.elapsed() > REST && let Some(a) = next.take() {
                child = warm(&a);
            }
            std::thread::sleep(Duration::from_millis(if last.elapsed().as_secs() < 60 { 4 } else { 30 }));
            continue;
        };
        next = None;
        if let Some(mut c) = child.take() {
            let _ = (c.kill(), c.wait());
        }
        let _ = (s.set_nonblocking(false), s.set_nodelay(true), s.set_read_timeout(Some(Duration::from_secs(5))));
        let mut line = String::new();
        let Ok(mut back) = s.try_clone() else { continue };
        if BufReader::new(s).read_line(&mut line).is_err() {
            continue;
        }
        let Ok(a) = serde_json::from_str::<Value>(&line) else { continue };
        if a["token"] != json!(token) {
            continue;
        }
        if a["stop"] == true {
            let _ = std::fs::remove_file(&at);
            let _ = writeln!(back, "{{}}");
            return 0;
        }
        let _ = std::env::set_current_dir(a["cwd"].as_str().unwrap_or("."));
        let argv: Vec<String> = a["argv"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect();
        let again = argv.first().is_some_and(|a| a == "ask" || a == "inspect").then(|| argv.clone());
        let over = HOST.get().and_then(|_| back.try_clone().ok()).map(|s| watch(s, at.clone()));
        voice::hold();
        crate::solid::next_turn();
        let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| crate::cli::main_with(argv, extra)));
        let [out, err] = voice::take();
        if let Some(o) = over {
            o.store(true, Ordering::Release);
        }
        let bad = done.is_err();
        let _ = writeln!(back, "{}", json!({"code": done.unwrap_or(1), "out": out, "err": if bad { err + "Error: this run crashed and the resident process has exited. Run again to start a new one\n" } else { err }}));
        if bad {
            break;
        }
        crate::book::trim();
        (last, next) = (Instant::now(), again);
    }
    if let Some(mut c) = child {
        let _ = (c.kill(), c.wait());
    }
    let _ = std::fs::remove_file(&at);
    0
}

fn dice() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    std::collections::hash_map::RandomState::new().build_hasher().finish()
}
