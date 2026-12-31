use crate::digest::Sink;
use std::collections::{BTreeMap, BTreeSet, btree_map};
use std::sync::Mutex;

#[derive(Default, Clone)]
pub struct Log {
    on: bool,
    pub all: bool,
    pub names: bool,
    pub read: BTreeSet<String>,
    pub wrote: BTreeSet<String>,
    was: BTreeMap<String, Option<u128>>,
    keys: Option<u128>,
}

pub trait Digest {
    fn digest(&self) -> u128;
}

pub struct Shelf<V> {
    map: BTreeMap<String, V>,
    memo: Mutex<BTreeMap<String, u128>>,
    log: Mutex<Log>,
}

impl<V> Default for Shelf<V> {
    fn default() -> Shelf<V> {
        Shelf { map: BTreeMap::new(), memo: Mutex::default(), log: Mutex::default() }
    }
}

impl<V: Clone> Clone for Shelf<V> {
    fn clone(&self) -> Shelf<V> {
        self.saw_all();
        Shelf { map: self.map.clone(), memo: Mutex::new(self.memo.lock().map(|m| m.clone()).unwrap_or_default()), log: Mutex::default() }
    }
}

impl<V: std::fmt::Debug> std::fmt::Debug for Shelf<V> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.map.fmt(f)
    }
}

impl<V> Shelf<V> {
    fn note(&self, f: impl FnOnce(&mut Log)) {
        if let Ok(mut l) = self.log.lock()
            && l.on
        {
            f(&mut l);
        }
    }

    fn saw(&self, k: &str) {
        self.note(|l| {
            if !l.wrote.contains(k) && !l.read.contains(k) {
                l.read.insert(k.to_string());
            }
        });
    }

    fn saw_all(&self) {
        self.note(|l| l.all = true);
    }

    pub fn len(&self) -> usize {
        self.note(|l| l.names = true);
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn contains_key<Q: AsRef<str> + ?Sized>(&self, k: &Q) -> bool {
        self.saw(k.as_ref());
        self.map.contains_key(k.as_ref())
    }

    pub fn get<Q: AsRef<str> + ?Sized>(&self, k: &Q) -> Option<&V> {
        self.saw(k.as_ref());
        self.map.get(k.as_ref())
    }

    pub fn get_key_value<Q: AsRef<str> + ?Sized>(&self, k: &Q) -> Option<(&String, &V)> {
        self.saw(k.as_ref());
        self.map.get_key_value(k.as_ref())
    }

    pub fn keys(&self) -> btree_map::Keys<'_, String, V> {
        self.note(|l| l.names = true);
        self.map.keys()
    }

    pub fn values(&self) -> btree_map::Values<'_, String, V> {
        self.saw_all();
        self.map.values()
    }

    pub fn iter(&self) -> btree_map::Iter<'_, String, V> {
        self.saw_all();
        self.map.iter()
    }

    pub fn peek(&self, k: &str) -> Option<&V> {
        self.map.get(k)
    }
}

impl<V: Digest> Shelf<V> {
    fn touch(&self, k: &str, reads: bool) {
        let on = self.log.lock().map(|l| l.on && !l.wrote.contains(k)).unwrap_or(false);
        if on {
            let was = self.digest_of(k);
            self.note(|l| {
                if l.keys.is_none() {
                    l.keys = Some(names(&self.map));
                }
                l.was.insert(k.to_string(), was);
                if reads {
                    l.read.insert(k.to_string());
                }
                l.wrote.insert(k.to_string());
            });
        }
        if let Ok(mut m) = self.memo.lock() {
            m.remove(k);
        }
    }

    pub fn get_mut<Q: AsRef<str> + ?Sized>(&mut self, k: &Q) -> Option<&mut V> {
        self.touch(k.as_ref(), true);
        self.map.get_mut(k.as_ref())
    }

    pub fn entry(&mut self, k: String) -> btree_map::Entry<'_, String, V> {
        self.touch(&k, true);
        self.map.entry(k)
    }

    pub fn insert(&mut self, k: String, v: V) -> Option<V> {
        self.touch(&k, false);
        self.map.insert(k, v)
    }

    pub fn insert_as(&mut self, k: String, v: V, h: u128) {
        self.insert(k.clone(), v);
        if let Ok(mut m) = self.memo.lock() {
            m.insert(k, h);
        }
    }

    pub fn remove<Q: AsRef<str> + ?Sized>(&mut self, k: &Q) -> Option<V> {
        self.touch(k.as_ref(), true);
        self.map.remove(k.as_ref())
    }

    pub fn iter_mut(&mut self) -> btree_map::IterMut<'_, String, V> {
        self.saw_all();
        let ks: Vec<String> = self.map.keys().cloned().collect();
        ks.iter().for_each(|k| self.touch(k, true));
        self.map.iter_mut()
    }

    pub fn clear(&mut self) {
        let ks: Vec<String> = self.map.keys().cloned().collect();
        ks.iter().for_each(|k| self.touch(k, false));
        self.note(|l| l.names = true);
        self.map.clear();
    }

    pub fn digest_of(&self, k: &str) -> Option<u128> {
        if let Some(h) = self.memo.lock().ok().and_then(|m| m.get(k).copied()) {
            return Some(h);
        }
        let h = self.map.get(k)?.digest();
        if let Ok(mut m) = self.memo.lock() {
            m.insert(k.to_string(), h);
        }
        Some(h)
    }

    pub fn names_now(&self) -> u128 {
        names(&self.map)
    }

    pub fn start(&self) {
        if let Ok(mut l) = self.log.lock() {
            *l = Log { on: true, ..Log::default() };
        }
    }

    pub fn stop(&self) -> Log {
        self.log.lock().map(|mut l| std::mem::take(&mut *l)).unwrap_or_default()
    }

    pub fn before(&self, l: &Log) -> (Vec<(String, Option<u128>)>, Option<u128>) {
        let mut ks = l.read.clone();
        if l.all {
            ks.extend(self.map.keys().filter(|k| !l.wrote.contains(*k)).cloned());
            ks.extend(l.was.iter().filter(|x| x.1.is_some()).map(|x| x.0.clone()));
        }
        let reads = ks.into_iter().map(|k| {
            let h = l.was.get(&k).copied().unwrap_or_else(|| self.digest_of(&k));
            (k, h)
        }).collect();
        (reads, (l.all || l.names).then(|| l.keys.unwrap_or_else(|| names(&self.map))))
    }
}

fn names<V>(m: &BTreeMap<String, V>) -> u128 {
    let mut h = crate::digest::Hash::default();
    for k in m.keys() {
        h.text(k);
    }
    h.end()
}

impl<V, Q: AsRef<str> + ?Sized> std::ops::Index<&Q> for Shelf<V> {
    type Output = V;
    fn index(&self, k: &Q) -> &V {
        self.get(k).expect("工作台上没有这个名字")
    }
}

impl<'a, V> IntoIterator for &'a Shelf<V> {
    type Item = (&'a String, &'a V);
    type IntoIter = btree_map::Iter<'a, String, V>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<V> IntoIterator for Shelf<V> {
    type Item = (String, V);
    type IntoIter = btree_map::IntoIter<String, V>;
    fn into_iter(self) -> Self::IntoIter {
        self.saw_all();
        self.map.into_iter()
    }
}

impl<V: Digest> Extend<(String, V)> for Shelf<V> {
    fn extend<T: IntoIterator<Item = (String, V)>>(&mut self, it: T) {
        for (k, v) in it {
            self.insert(k, v);
        }
    }
}

impl<V> FromIterator<(String, V)> for Shelf<V> {
    fn from_iter<T: IntoIterator<Item = (String, V)>>(it: T) -> Self {
        Shelf { map: it.into_iter().collect(), ..Shelf::default() }
    }
}
