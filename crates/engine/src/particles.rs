//! Fixed-capacity particle pool. Order is not preserved on removal (swap-remove).

#[derive(Clone, Debug)]
pub struct Pool<T> {
    items: Vec<T>,
    cap: usize,
}

impl<T> Pool<T> {
    pub fn new(cap: usize) -> Self {
        Self {
            items: Vec::with_capacity(cap),
            cap,
        }
    }

    /// Spawn if there is room. Returns false when full.
    pub fn spawn(&mut self, p: T) -> bool {
        if self.items.len() < self.cap {
            self.items.push(p);
            true
        } else {
            false
        }
    }

    /// Update every particle; drop those for which `f` returns false.
    pub fn update(&mut self, mut f: impl FnMut(&mut T) -> bool) {
        let mut i = 0;
        while i < self.items.len() {
            if f(&mut self.items[i]) {
                i += 1;
            } else {
                self.items.swap_remove(i);
            }
        }
    }

    pub fn iter(&self) -> std::slice::Iter<'_, T> {
        self.items.iter()
    }
    pub fn iter_mut(&mut self) -> std::slice::IterMut<'_, T> {
        self.items.iter_mut()
    }
    pub fn len(&self) -> usize {
        self.items.len()
    }
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
    pub fn capacity(&self) -> usize {
        self.cap
    }
    pub fn set_capacity(&mut self, cap: usize) {
        self.cap = cap;
        self.items.truncate(cap);
    }
    pub fn clear(&mut self) {
        self.items.clear();
    }
}

impl<'a, T> IntoIterator for &'a Pool<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;
    fn into_iter(self) -> Self::IntoIter {
        self.items.iter()
    }
}
