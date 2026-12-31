use std::any::{Any, TypeId, type_name};
use std::collections::HashMap;

#[derive(Default)]
pub struct Ctx {
    res: HashMap<TypeId, (&'static str, Box<dyn Any>)>,
    picked: Option<(String, Vec<Vec<String>>)>,
}

impl Ctx {
    pub fn new() -> Ctx {
        Ctx::default()
    }

    pub fn len(&self) -> usize {
        self.res.len()
    }

    pub fn is_empty(&self) -> bool {
        self.res.is_empty()
    }

    pub fn names(&self) -> Vec<&'static str> {
        let mut v: Vec<&'static str> = self.res.values().map(|(n, _)| *n).collect();
        v.sort_unstable();
        v
    }

    pub fn insert<T: Any>(&mut self, v: T) -> Option<T> {
        self.res.insert(TypeId::of::<T>(), (type_name::<T>(), Box::new(v))).map(|(_, b)| *b.downcast::<T>().expect("类型表坏了"))
    }

    pub fn try_get<T: Any>(&self) -> Option<&T> {
        self.res.get(&TypeId::of::<T>()).and_then(|(_, b)| b.downcast_ref())
    }

    pub fn try_get_mut<T: Any>(&mut self) -> Option<&mut T> {
        self.res.get_mut(&TypeId::of::<T>()).and_then(|(_, b)| b.downcast_mut())
    }

    pub fn get<T: Any>(&self) -> &T {
        self.try_get().unwrap_or_else(|| panic!("上下文里没有资源 {}", type_name::<T>()))
    }

    pub fn get_mut<T: Any>(&mut self) -> &mut T {
        self.try_get_mut().unwrap_or_else(|| panic!("上下文里没有资源 {}", type_name::<T>()))
    }

    pub fn remove<T: Any>(&mut self) -> Option<T> {
        self.res.remove(&TypeId::of::<T>()).map(|(_, b)| *b.downcast::<T>().expect("类型表坏了"))
    }

    pub fn wants(&self, command: &str, path: &str) -> bool {
        match &self.picked {
            Some((c, paths)) if c == command => paths.iter().any(|p| p.iter().zip(path.split('.')).all(|(a, b)| a == b || b == "*")),
            _ => true,
        }
    }

    pub fn set_picked(&mut self, picked: Option<(String, Vec<Vec<String>>)>) -> Option<(String, Vec<Vec<String>>)> {
        std::mem::replace(&mut self.picked, picked)
    }
}
