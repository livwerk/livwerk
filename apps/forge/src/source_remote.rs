use super::*;
use std::process::{Command, Stdio};

const LIMIT: u64 = 8 << 20;
pub(super) const DIRECTORY: &str = "directory";
const BRANCH: &str = "catalog";

fn curl(url: &str) -> Result<Vec<u8>> {
    #[cfg(windows)]
    let program = PathBuf::from(std::env::var_os("SystemRoot").ok_or_else(|| bad("Missing SystemRoot"))?).join("System32/curl.exe");
    #[cfg(not(windows))]
    let program = "/usr/bin/curl";
    let mut child = Command::new(program).args(["-q", "--proto", "=https", "-gfsS", "--connect-timeout", "8", "--max-time", "40", "--max-filesize", &LIMIT.to_string(), "--url", url])
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| bad(format!("Cannot launch system curl: {e}")))?;
    let mut bytes = Vec::new();
    let received = child.stdout.take().unwrap().take(LIMIT + 1).read_to_end(&mut bytes);
    let done = child.wait_with_output().map_err(io)?;
    received.map_err(io)?;
    if bytes.len() as u64 > LIMIT { return Err(bad(format!("{url} exceeds 8 MiB"))); }
    if !done.status.success() || bytes.is_empty() {
        return Err(bad(format!("Cannot download {url}: {}", String::from_utf8_lossy(&done.stderr).trim())));
    }
    Ok(bytes)
}

fn download(url: &str) -> Result<Vec<u8>> {
    let host = url[8..].split('/').next().unwrap_or_default();
    if host.is_empty() || host.contains('@') || url.contains(['?', '#', '\\']) || url.chars().any(char::is_whitespace) {
        return Err(bad("Expected a public HTTPS registry URL without credentials or query parameters"));
    }
    curl(url)
}

pub(super) struct Address {
    pub repo: String,
    pub rev: Option<String>,
    pub item: String,
}

fn sha(s: &str) -> bool { s.len() == 40 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) }

impl Address {
    pub fn parse(text: &str) -> Option<Address> {
        let text = text.strip_prefix("github:").unwrap_or(text);
        let (path, rev) = text.split_once('#').map_or((text, None), |(a, b)| (a, Some(b)));
        let mut bits = path.splitn(3, '/');
        let (owner, name, item) = (bits.next()?, bits.next()?, bits.next());
        let plain = |s: &str, extra: &[u8]| !s.is_empty() && s.len() <= 100 && s.bytes().all(|b| b.is_ascii_alphanumeric() || extra.contains(&b));
        if !plain(owner, b"-") || owner.starts_with('-') || !plain(name, b"-_.") || name.trim_matches('.').is_empty() { return None; }
        if item.is_some_and(|s| !clean(s) || s.ends_with('/')) { return None; }
        if rev.is_some_and(|r| !plain(r, b"-_./") || r.starts_with(['-', '/', '.']) || r.contains("..")) { return None; }
        Some(Address { repo: format!("{owner}/{name}"), rev: rev.map(Into::into), item: item.unwrap_or_default().into() })
    }

    pub fn pinned(&self) -> bool { self.rev.as_deref().is_some_and(sha) }

    pub fn floating(&self) -> String { format!("github:{}", self.repo) }

    pub fn scope(&self) -> String { format!("@{}/", self.repo.split('/').next().unwrap().to_ascii_lowercase()) }

    fn commit(&self) -> Result<String> {
        let want = self.rev.as_deref().unwrap_or("HEAD");
        if sha(want) { return Ok(want.into()); }
        let refs = curl(&format!("https://github.com/{}/info/refs?service=git-upload-pack", self.repo)).map_err(|e| e.hint(format!("Check that github.com/{} is a public repository", self.repo)))?;
        let refs = String::from_utf8_lossy(&refs);
        let mut known = BTreeMap::new();
        for line in refs.lines() {
            let Some((left, name)) = line.split_once(' ') else { continue };
            let Some(id) = left.len().checked_sub(40).and_then(|at| left.get(at..)).filter(|s| sha(s)) else { continue };
            known.insert(name.split('\0').next().unwrap_or_default(), id);
        }
        let names = [format!("refs/tags/{want}^{{}}"), format!("refs/tags/{want}"), format!("refs/heads/{want}"), want.to_owned()];
        names.iter().find_map(|n| known.get(n.as_str())).map(|s| (*s).into()).ok_or_else(|| bad(format!("github.com/{} has no branch, tag or commit {want}", self.repo)))
    }
}

pub(super) struct Registry {
    pub catalog: Catalog,
    pub origin: Origin,
}

pub(super) struct Entry {
    pub name: String,
    pub cards: Vec<Value>,
    pub origin: Origin,
}

#[derive(Clone)]
pub(super) enum Source {
    Registry(Rc<Registry>),
    Index(Rc<Vec<Entry>>),
}

#[derive(Default)]
pub(super) struct Store(BTreeMap<String, Source>);

fn mirrored(repo: &str, rev: &str, file: &str, digest: Option<&str>) -> Result<Vec<u8>> {
    let mut last = None;
    for url in [format!("https://raw.githubusercontent.com/{repo}/{rev}/{file}"), format!("https://cdn.jsdelivr.net/gh/{repo}@{rev}/{file}")] {
        match curl(&url) {
            Ok(bytes) if digest.is_none_or(|d| d == crate::lock::hex(&bytes)) => return Ok(bytes),
            Ok(_) => { last.get_or_insert(bad(format!("{url} does not match its recorded checksum"))); }
            Err(e) => { last.get_or_insert(e); }
        }
    }
    Err(last.unwrap())
}

impl Store {
    pub fn open(&mut self, source: &str) -> Result<Source> {
        if let Some(found) = self.0.get(source) { return Ok(found.clone()); }
        let local = Path::new(source);
        let found = if source == DIRECTORY {
            let bytes = mirrored(OFFICIAL, BRANCH, "index.json", None).map_err(|e| e.hint("The parts directory is unreachable. Use --registry with a GitHub repository or a local file"))?;
            Source::Index(Rc::new(registry::index(&bytes)?))
        } else if source.starts_with("https://") {
            read(&download(source)?, source)?
        } else if let Some(a) = Address::parse(source).filter(|_| source.starts_with("github:") || !(source.ends_with(".json") || local.exists())) {
            if !a.item.is_empty() { return Err(bad(format!("Expected a GitHub owner/repository: {source}"))); }
            self.github(&a, None)?
        } else {
            if source.contains("://") { return Err(bad("Use HTTPS, a GitHub owner/repository or a local registry file")); }
            let mut bytes = Vec::new();
            open_limited(local, false, LIMIT)?.take(LIMIT + 1).read_to_end(&mut bytes).map_err(io)?;
            read(&bytes, source)?
        };
        self.0.insert(source.into(), found.clone());
        Ok(found)
    }

    pub fn pinned(&mut self, origin: &Origin) -> Result<Rc<Registry>> {
        let a = Address::parse(&origin.registry).filter(|a| a.pinned() && a.item.is_empty()).ok_or_else(|| bad(format!("Expected a GitHub commit: {}", origin.registry)))?;
        match self.github(&a, Some(&origin.digest))? {
            Source::Registry(r) => Ok(r),
            Source::Index(_) => unreachable!(),
        }
    }

    fn github(&mut self, a: &Address, digest: Option<&str>) -> Result<Source> {
        let rev = a.commit()?;
        let registry = format!("github:{}#{rev}", a.repo);
        if let Some(Source::Registry(r)) = self.0.get(&registry) {
            if digest.is_some_and(|d| d != r.origin.digest) { return Err(bad(format!("{registry} does not match its recorded checksum"))); }
            return Ok(Source::Registry(r.clone()));
        }
        let bytes = mirrored(&a.repo, &rev, "registry.json", digest).map_err(|e| e.hint(format!("github.com/{} needs a registry.json at its root. Create it with livwerk registry", a.repo)))?;
        let catalog = registry::parse(&bytes)?;
        let scope = a.scope();
        if let Some(name) = catalog.keys().find(|n| !n.starts_with(&scope)) {
            return Err(bad(format!("github.com/{} may only provide {scope}* packages, found {name}", a.repo)));
        }
        let found = Source::Registry(Rc::new(Registry { catalog, origin: Origin { registry: registry.clone(), digest: crate::lock::hex(&bytes) } }));
        self.0.insert(registry, found.clone());
        Ok(found)
    }
}

fn read(bytes: &[u8], source: &str) -> Result<Source> {
    if serde_json::from_slice::<Value>(bytes).is_ok_and(|v| v["format"] == INDEX) {
        return Ok(Source::Index(Rc::new(registry::index(bytes)?)));
    }
    let origin = Origin { registry: source.into(), digest: crate::lock::hex(bytes) };
    Ok(Source::Registry(Rc::new(Registry { catalog: registry::parse(bytes)?, origin })))
}
