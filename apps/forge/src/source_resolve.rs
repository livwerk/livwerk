use super::*;
use remote::{Address, Registry};

type Rank<'a> = ([u64; 3], bool, &'a str);

fn rank(version: &str) -> Option<Rank<'_>> {
    let version = version.split('+').next()?;
    let (core, pre) = version.split_once('-').unwrap_or((version, ""));
    let mut parts = core.split('.').map(|n| n.parse().ok());
    let core = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some((core, pre.is_empty(), pre))
}

pub(super) fn newer(a: &str, b: &str) -> bool { a != b && rank(a) > rank(b) }

pub(super) fn fits(have: &str, need: &str) -> bool {
    if have == need { return true; }
    let (Some((h, true, _)), Some((n, true, _))) = (rank(have), rank(need)) else { return false };
    h >= n && h[0] == n[0] && (h[0] > 0 || h[1] == n[1])
}

fn named(name: &str, cards: &[Value], word: &str) -> bool {
    let bare = |s: &str| s == word || (s.starts_with('@') && s.split_once('/').is_some_and(|x| x.1 == word));
    bare(name) || cards.iter().any(|c| c["package"]["import"].as_str().is_some_and(bare))
}

fn only<'a>(mut names: Vec<&'a str>, word: &str, help: &str) -> Result<&'a str> {
    match names.len() {
        0 => Err(bad(format!("Unknown part {word}. {help}"))),
        1 => Ok(names.remove(0)),
        _ => Err(bad(format!("Several parts match {word}: {}", names.join(", ")))),
    }
}

fn spec(item: &Item, name: &str, word: &str) -> Result<String> {
    let all: Vec<&str> = item.cards.iter().filter_map(|c| c["package"]["import"].as_str()).collect();
    if let Some(s) = all.iter().find(|s| **s == word || s.split_once('/').is_some_and(|x| x.1 == word)) { return Ok((*s).into()); }
    if all.contains(&name) { return Ok(name.into()); }
    Err(bad(format!("{name} has no default part. Choose one of: {}", all.join(", "))))
}

fn inside(registry: &Registry, word: &str, from: &str) -> Result<(Pick, String)> {
    let catalog = &registry.catalog;
    let names: Vec<&str> = catalog.iter().filter(|(n, i)| word.is_empty() || named(n, &i.cards, word)).map(|(n, _)| n.as_str()).collect();
    let help = format!("{} offers: {}", registry.origin.registry, catalog.keys().cloned().collect::<Vec<_>>().join(", "));
    let name = only(names, if word.is_empty() { from } else { word }, &help)?;
    let item = catalog[name].clone();
    let spec = spec(&item, name, word)?;
    Ok((Pick { item, origin: registry.origin.clone(), from: from.into() }, spec))
}

pub(super) fn target(store: &mut Store, word: &str, source: Option<&str>) -> Result<(Pick, String)> {
    if source.is_none() && !word.starts_with('@') && word.contains('/') {
        let a = Address::parse(word).ok_or_else(|| bad(format!("Expected owner/repository/part: {word}")))?;
        let from = a.rev.as_ref().map_or_else(|| a.floating(), |rev| format!("{}#{rev}", a.floating()));
        let Source::Registry(r) = store.open(&from)? else { return Err(bad(USAGE)) };
        return inside(&r, &a.item, &from);
    }
    lookup(store, word, source.unwrap_or(DIRECTORY))
}

pub(super) fn lookup(store: &mut Store, word: &str, from: &str) -> Result<(Pick, String)> {
    let from = match Address::parse(from) {
        Some(a) if a.item.is_empty() && !from.starts_with("github:") && !Path::new(from).exists() && !from.ends_with(".json") => &format!("github:{from}"),
        _ => from,
    };
    match store.open(from)? {
        Source::Registry(r) => inside(&r, word, from),
        Source::Index(list) => {
            let names = list.iter().filter(|e| named(&e.name, &e.cards, word)).map(|e| e.name.as_str()).collect();
            let name = only(names, word, "Try livwerk search")?;
            let entry = list.iter().find(|e| e.name == name).unwrap();
            let registry = store.pinned(&entry.origin)?;
            let item = registry.catalog.get(name).filter(|i| i.cards == entry.cards).ok_or_else(|| bad(format!("{name} differs from its directory listing")))?.clone();
            let spec = spec(&item, name, word)?;
            Ok((Pick { item, origin: entry.origin.clone(), from: from.into() }, spec))
        }
    }
}

fn require(store: &mut Store, pick: &Pick, dep: &str, version: &str) -> Result<Pick> {
    let wrong = || bad(format!("Cannot find {dep}@{version}, required by {}", pick.item.manifest["name"].as_str().unwrap()));
    if let Some(link) = pick.item.origins.get(dep) {
        let registry = store.pinned(link)?;
        let item = registry.catalog.get(dep).filter(|i| fits(i.version(), version)).ok_or_else(wrong)?.clone();
        let from = if link.official() || pick.from == DIRECTORY { DIRECTORY.into() } else { Address::parse(&link.registry).ok_or_else(wrong)?.floating() };
        return Ok(Pick { item, origin: link.clone(), from });
    }
    let home = if pick.origin.registry.starts_with("github:") { store.pinned(&pick.origin)? } else {
        match store.open(&pick.origin.registry)? { Source::Registry(r) => r, Source::Index(_) => return Err(wrong()) }
    };
    let item = home.catalog.get(dep).filter(|i| fits(i.version(), version)).ok_or_else(wrong)?.clone();
    Ok(Pick { item, origin: pick.origin.clone(), from: pick.from.clone() })
}

#[derive(Default)]
pub(super) struct Set {
    pub picks: Picks,
}

impl Set {
    pub fn put(&mut self, store: &mut Store, pick: Pick) -> Result<()> {
        let name = pick.item.manifest["name"].as_str().unwrap().to_owned();
        if let Some(old) = self.picks.get(&name) {
            let (have, want) = (old.item.version(), pick.item.version());
            if have == want && old.item.hash != pick.item.hash { return Err(bad(format!("{name}@{want} has different contents in two sources"))); }
            if fits(have, want) { return Ok(()); }
            if !fits(want, have) { return Err(bad(format!("The selected parts need both {name}@{have} and {name}@{want}"))); }
        }
        let requires = pick.item.requires.clone();
        self.picks.insert(name, pick.clone());
        for (dep, version) in &requires {
            let found = require(store, &pick, dep, version)?;
            self.put(store, found)?;
        }
        Ok(())
    }
}
