#[derive(Debug, Clone)]
pub struct History<T> {
    undo: Vec<T>,
    redo: Vec<T>,
    limit: usize,
}

impl<T: Clone> History<T> {
    pub fn new(limit: usize) -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            limit: limit.max(1),
        }
    }

    pub fn record(&mut self, entry: T) {
        self.undo.push(entry);
        self.redo.clear();
        if self.undo.len() > self.limit {
            self.undo.remove(0);
        }
    }

    pub fn peek_undo(&self) -> Option<&T> {
        self.undo.last()
    }

    pub fn peek_redo(&self) -> Option<&T> {
        self.redo.last()
    }

    pub fn undo(&mut self) -> Option<T> {
        let entry = self.undo.pop()?;
        self.redo.push(entry.clone());
        Some(entry)
    }

    pub fn redo(&mut self) -> Option<T> {
        let entry = self.redo.pop()?;
        self.undo.push(entry.clone());
        Some(entry)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo_len(&self) -> usize {
        self.undo.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo.len()
    }

    pub fn entries(&self) -> impl Iterator<Item = &T> {
        self.undo.iter().chain(self.redo.iter())
    }

    pub fn undo_entries_mut(&mut self) -> &mut [T] {
        &mut self.undo
    }

    pub fn redo_entries_mut(&mut self) -> &mut [T] {
        &mut self.redo
    }

    pub fn into_stacks(self) -> (Vec<T>, Vec<T>) {
        (self.undo, self.redo)
    }

    pub fn retain(&mut self, mut keep: impl FnMut(&T) -> bool) {
        self.undo.retain(&mut keep);
        self.redo.retain(keep);
    }

    pub fn from_stacks(undo: Vec<T>, redo: Vec<T>, limit: usize) -> Result<Self, &'static str> {
        let limit = limit.max(1);
        if undo.len() > limit || redo.len() > limit || undo.len().saturating_add(redo.len()) > limit
        {
            return Err("history stacks exceed the configured limit");
        }
        Ok(Self { undo, redo, limit })
    }
}

impl<T: Clone> Default for History<T> {
    fn default() -> Self {
        Self::new(1000)
    }
}
