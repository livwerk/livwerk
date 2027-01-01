use crate::voice::{cry, tell};
use engine_api::{Value, json};
use std::path::{Path, PathBuf};
#[path = "setup_json.rs"]
mod text;
#[path = "setup_skill.rs"]
mod skill;
#[path = "setup_toml.rs"]
mod toml;

const HELP: &str = "livwerk setup [claude] [codex] [cursor] [--global] [--dry-run] [--remove]
  Connects Livwerk to your coding agents: adds the MCP server to their config and installs the livwerk skill.
  No names: the agents found on this machine or in this project.
  --global   your user config instead of the current project
  --dry-run  print the changes without writing
  --remove   take out the server and the skill, keep everything else
Files: .mcp.json, .claude/skills (Claude Code); .codex/config.toml, .agents/skills (Codex); .cursor/mcp.json, .agents/skills (Cursor).
Safe to repeat. Run it again after updating Livwerk.";

#[derive(Clone, Copy, PartialEq)]
enum Agent {
    Claude,
    Codex,
    Cursor,
}

const ALL: [Agent; 3] = [Agent::Claude, Agent::Codex, Agent::Cursor];

pub(crate) struct Change {
    pub path: PathBuf,
    pub before: Option<String>,
    pub after: Option<String>,
}

struct Plan {
    home: PathBuf,
    base: PathBuf,
    global: bool,
}

pub(crate) fn read(p: &Path) -> Result<Option<String>, String> {
    match std::fs::read(p) {
        Ok(b) => String::from_utf8(b).map(Some).map_err(|_| format!("{} is not UTF-8 text", p.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("Cannot read {}: {e}", p.display())),
    }
}

fn env(key: &str) -> Option<PathBuf> {
    std::env::var_os(key).filter(|v| !v.is_empty()).map(PathBuf::from)
}

impl Agent {
    fn id(self) -> &'static str {
        match self { Agent::Claude => "claude", Agent::Codex => "codex", Agent::Cursor => "cursor" }
    }

    fn title(self) -> &'static str {
        match self { Agent::Claude => "Claude Code", Agent::Codex => "Codex", Agent::Cursor => "Cursor" }
    }

    fn config(self, p: &Plan) -> PathBuf {
        match (self, p.global) {
            (Agent::Claude, false) => p.base.join(".mcp.json"),
            (Agent::Claude, true) => env("CLAUDE_CONFIG_DIR").unwrap_or(p.home.clone()).join(".claude.json"),
            (Agent::Codex, false) => p.base.join(".codex/config.toml"),
            (Agent::Codex, true) => env("CODEX_HOME").unwrap_or(p.home.join(".codex")).join("config.toml"),
            (Agent::Cursor, _) => p.base.join(".cursor/mcp.json"),
        }
    }

    fn skills(self, p: &Plan) -> PathBuf {
        let root = match self {
            Agent::Claude if p.global => env("CLAUDE_CONFIG_DIR").unwrap_or(p.home.join(".claude")),
            Agent::Claude => p.base.join(".claude"),
            _ => p.base.join(".agents"),
        };
        root.join("skills/livwerk")
    }

    fn found(self, p: &Plan) -> bool {
        let here = |s: &str| !p.global && p.base.join(s).exists();
        match self {
            Agent::Claude => here(".claude") || here(".mcp.json") || here("CLAUDE.md") || env("CLAUDE_CONFIG_DIR").unwrap_or(p.home.join(".claude")).is_dir(),
            Agent::Codex => here(".codex") || env("CODEX_HOME").unwrap_or(p.home.join(".codex")).is_dir(),
            Agent::Cursor => here(".cursor") || p.home.join(".cursor").is_dir(),
        }
    }

    fn entry(self, p: &Plan, launch: &[String]) -> Vec<(&'static str, Value)> {
        let mut args = launch[1..].to_vec();
        if self == Agent::Cursor && !p.global {
            args.extend(["--root".into(), "${workspaceFolder}".into()]);
        }
        let own = [("command", json!(launch[0])), ("args", json!(args))];
        match self {
            Agent::Codex => own.into_iter().chain([("startup_timeout_sec", json!(60)), ("tool_timeout_sec", json!(600))]).collect(),
            _ => [("type", json!("stdio"))].into_iter().chain(own).collect(),
        }
    }

    fn edit(self, path: &Path, old: Option<&str>, entry: Option<&[(&str, Value)]>) -> Result<Option<String>, String> {
        let named = |e: String| format!("{}: {e}. Nothing was changed", slashed(path));
        if self == Agent::Codex {
            return toml::edit(old, entry).map_err(named);
        }
        let (mark, body) = old.map_or(("", ""), |t| t.strip_prefix('\u{feff}').map_or(("", t), |t| ("\u{feff}", t)));
        let blank = body.trim().is_empty();
        let mut now = if blank { "{}\n".to_string() } else { body.to_string() };
        text::check(&now).map_err(named)?;
        const AT: [&str; 2] = ["mcpServers", "livwerk"];
        match entry {
            Some(entry) => {
                if text::has(&now, &[AT[0], AT[1], "url"]).map_err(named)? {
                    return Err(named("a remote server named livwerk is already configured. Remove it first".into()));
                }
                for (k, v) in entry {
                    now = text::put(&now, &[AT[0], AT[1], k], v).map_err(named)?;
                }
            }
            None => {
                let had = text::has(&now, &AT).map_err(named)?;
                now = text::cut(&now, &AT).map_err(named)?;
                if had && text::bare(&now, &AT[..1]).map_err(named)? {
                    now = text::cut(&now, &AT[..1]).map_err(named)?;
                }
                if old.is_none() || had && text::bare(&now, &[]).map_err(named)? {
                    return Ok(None);
                }
                if !had {
                    return Ok(old.map(String::from));
                }
            }
        }
        text::check(&now).map_err(named)?;
        Ok(Some(format!("{mark}{now}")))
    }

    fn listed(self, p: &Plan) -> bool {
        read(&self.config(p)).ok().flatten().is_some_and(|t| if self == Agent::Codex { toml::has(&t) } else { text::has(&t, &["mcpServers", "livwerk"]).unwrap_or(false) })
    }
}

fn launch(bun: bool) -> Vec<String> {
    let own = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    if cfg!(feature = "node") {
        let pkg = concat!("@livwerk/cli@", env!("CARGO_PKG_VERSION"));
        let by_bun = std::env::var("npm_config_user_agent").is_ok_and(|a| a.starts_with("bun"));
        return if bun { own(&["bunx", "--bun", pkg, "mcp"]) } else if by_bun { own(&["bunx", pkg, "mcp"]) } else { own(&["npx", "-y", pkg, "mcp"]) };
    }
    let exe = std::env::current_exe().unwrap_or_else(|_| "livwerk".into());
    let real = |p: &Path| p.canonicalize().ok();
    let name = format!("livwerk{}", std::env::consts::EXE_SUFFIX);
    let first = std::env::var_os("PATH").and_then(|l| std::env::split_paths(&l).map(|d| d.join(&name)).find(|f| f.is_file()));
    if first.is_some_and(|f| real(&f).is_some() && real(&f) == real(&exe)) { own(&["livwerk", "mcp"]) } else { vec![exe.display().to_string(), "mcp".into()] }
}

pub(crate) fn slashed(p: &Path) -> String {
    p.display().to_string().replace('\\', "/")
}

fn shown(c: &Change) -> String {
    let (a, b): (Vec<&str>, Vec<&str>) = (c.before.as_deref().unwrap_or("").lines().collect(), c.after.as_deref().unwrap_or("").lines().collect());
    let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let tail = a[head..].iter().rev().zip(b[head..].iter().rev()).take_while(|(x, y)| x == y).count();
    let rows = |l: &[&str], m: char| l[head..l.len() - tail].iter().map(|r| format!("  {m} {r}\n")).collect::<String>();
    rows(&a, '-') + &rows(&b, '+')
}

fn save(c: &Change) -> Result<(), String> {
    let real = c.path.canonicalize().unwrap_or_else(|_| c.path.clone());
    let bad = |e: std::io::Error| format!("Cannot write {}: {e}", c.path.display());
    let Some(text) = &c.after else { return std::fs::remove_file(&c.path).map_err(bad) };
    std::fs::create_dir_all(real.parent().unwrap_or(Path::new("."))).map_err(bad)?;
    let tmp = PathBuf::from(format!("{}.{}.tmp", real.display(), crate::pid()));
    let kept = std::fs::metadata(&real).map(|m| m.permissions());
    let done = std::fs::write(&tmp, text).and_then(|_| kept.map_or(Ok(()), |p| std::fs::set_permissions(&tmp, p))).and_then(|_| std::fs::rename(&tmp, &real));
    done.map_err(|e| { let _ = std::fs::remove_file(&tmp); bad(e) })
}

fn swept(from: &Path, top: &Path) {
    let mut dir = from.parent();
    while let Some(d) = dir.filter(|d| d.starts_with(top) && *d != top) {
        if std::fs::remove_dir(d).is_err() {
            return;
        }
        dir = d.parent();
    }
}

fn run(args: &[String]) -> Result<(), String> {
    let (mut named, mut global, mut dry, mut remove, mut bun) = (Vec::new(), false, false, false, false);
    for a in args {
        match a.as_str() {
            "--global" => global = true,
            "--dry-run" => dry = true,
            "--remove" => remove = true,
            "--bun" => bun = true,
            a => named.push(*ALL.iter().find(|x| x.id() == a).ok_or_else(|| format!("Unknown option {a}. See livwerk setup --help"))?),
        }
    }
    let home = std::env::home_dir().filter(|h| h.is_absolute()).ok_or("Cannot find your home directory")?;
    let here = std::env::current_dir().map_err(|e| e.to_string())?;
    if !global && here == home {
        return Err("This is your home directory. Run it in a project folder, or add --global".into());
    }
    let plan = Plan { base: if global { home.clone() } else { here }, home, global };
    let mut list: Vec<Agent> = ALL.into_iter().filter(|a| if named.is_empty() { remove || a.found(&plan) } else { named.contains(a) }).collect();
    if list.is_empty() {
        if global {
            return Err("No agent found. Name one: livwerk setup claude --global".into());
        }
        list = ALL.to_vec();
    }
    let launch = launch(bun);
    let (mut all, mut notes): (Vec<Change>, Vec<String>) = (Vec::new(), Vec::new());
    for a in &list {
        let path = a.config(&plan);
        let before = read(&path)?;
        let entry = (!remove).then(|| a.entry(&plan, &launch));
        let after = a.edit(&path, before.as_deref(), entry.as_deref())?;
        all.push(Change { path, before, after });
        let dir = a.skills(&plan);
        let shared = remove && ALL.iter().any(|b| !list.contains(b) && b.skills(&plan) == dir && b.listed(&plan));
        if !shared && !all.iter().any(|c| c.path.starts_with(&dir)) {
            all.extend(skill::plan(&dir, remove, &mut notes)?);
        }
    }
    let moved: Vec<&Change> = all.iter().filter(|c| c.before != c.after).collect();
    let skill = |c: &Change| c.path.ancestors().find(|d| d.ends_with("skills/livwerk")).map(Path::to_path_buf);
    let mut last = None;
    for c in &moved {
        let dir = skill(c);
        if dir.is_none() || dir != last {
            let same: Vec<&&Change> = moved.iter().filter(|x| if dir.is_some() { skill(x) == dir } else { x.path == c.path }).collect();
            let word = if same.iter().all(|x| x.before.is_none()) { "create" } else if same.iter().all(|x| x.after.is_none()) { "delete" } else { "update" };
            let many = if dir.is_some() { format!("/ ({} files)", same.len()) } else { String::new() };
            tell!("{}{word} {}{many}", if dry { "would " } else { "" }, slashed(dir.as_deref().unwrap_or(&c.path)));
        }
        if dry && dir.is_none() {
            tell!("{}", shown(c).trim_end());
        }
        last = dir;
        if !dry {
            save(c)?;
            if c.after.is_none() {
                let top = if c.path.starts_with(&plan.base) { Some(plan.base.as_path()) } else { c.path.ancestors().skip(1).find(|d| d.join("skills").is_dir()) };
                top.into_iter().for_each(|t| swept(&c.path, t));
            }
        }
    }
    notes.iter().for_each(|n| tell!("{n}"));
    let who = list.iter().map(|a| a.title()).collect::<Vec<_>>().join(", ");
    if moved.is_empty() {
        tell!("{who}: {}", if remove { "nothing to remove" } else { "already set up, no changes" });
    } else if dry {
        tell!("Nothing was written. Run again without --dry-run to apply");
    } else if remove {
        tell!("Removed Livwerk from {who}");
    } else {
        tell!("Livwerk is set up for {who}. Restart the agent, then ask it to model something");
    }
    if !remove && !global && !moved.is_empty() {
        list.iter().for_each(|a| match a {
            Agent::Claude => tell!("Claude Code asks once to approve the livwerk server in .mcp.json"),
            Agent::Codex => tell!("Codex reads .codex/config.toml only in projects you trust"),
            Agent::Cursor => tell!("Cursor lists the server under Customize; enable it there if it is off"),
        });
        if Path::new(&launch[0]).is_absolute() {
            tell!("The config holds the full path of this program. Put its folder on PATH and run setup again to share the files with others");
        }
    }
    Ok(())
}

pub fn main(args: &[String]) -> i32 {
    if args.iter().any(|a| a == "--help" || a == "-h") {
        tell!("{HELP}");
        return 0;
    }
    run(args).map_or_else(|e| { cry!("Error: {e}"); 1 }, |_| 0)
}
