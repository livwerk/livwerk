use std::any::{Any, TypeId, type_name};
use std::collections::HashMap;

#[derive(Default)]
pub struct Ctx {
    res: HashMap<TypeId, Box<dyn Any>>,
}

impl Ctx {
    pub fn new() -> Ctx {
        Ctx::default()
    }

    pub fn insert<T: Any>(&mut self, v: T) {
        self.res.insert(TypeId::of::<T>(), Box::new(v));
    }

    pub fn try_get<T: Any>(&self) -> Option<&T> {
        self.res.get(&TypeId::of::<T>()).and_then(|b| b.downcast_ref())
    }

    pub fn try_get_mut<T: Any>(&mut self) -> Option<&mut T> {
        self.res.get_mut(&TypeId::of::<T>()).and_then(|b| b.downcast_mut())
    }

    pub fn get<T: Any>(&self) -> &T {
        self.try_get().unwrap_or_else(|| panic!("nothing of type {} was inserted", type_name::<T>()))
    }

    pub fn get_mut<T: Any>(&mut self) -> &mut T {
        self.try_get_mut().unwrap_or_else(|| panic!("nothing of type {} was inserted", type_name::<T>()))
    }

    pub fn remove<T: Any>(&mut self) -> Option<T> {
        self.res.remove(&TypeId::of::<T>()).and_then(|b| b.downcast::<T>().ok()).map(|b| *b)
    }
}
