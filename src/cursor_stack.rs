//! The pending cursors of a depth-first walk.

/// Levels of nesting held without a heap allocation.
const INLINE: usize = 3;

/// A stack whose first entries need no heap allocation.
///
/// A scan starts a dozen or more walks for every axiom, and almost every
/// axiom nests only a few levels deep. Deeper nesting spills into a `Vec`.
pub(crate) struct CursorStack<T> {
    inline: [Option<T>; INLINE],
    /// How many inline entries are in use; the spilled ones come on top.
    used: usize,
    // bounded: one cursor per level of nesting of one axiom.
    spilled: Vec<T>,
}

impl<T> CursorStack<T> {
    pub(crate) const fn new() -> Self {
        Self {
            inline: [const { None }; INLINE],
            used: 0,
            spilled: Vec::new(),
        }
    }

    /// A stack holding `root` alone.
    pub(crate) fn of(root: T) -> Self {
        let mut stack = Self::new();
        stack.push(root);
        stack
    }

    pub(crate) fn push(&mut self, cursor: T) {
        match self.inline.get_mut(self.used) {
            Some(slot) => {
                *slot = Some(cursor);
                self.used += 1;
            }
            None => self.spilled.push(cursor),
        }
    }

    /// Drop the top entry.
    pub(crate) fn pop(&mut self) {
        if self.spilled.pop().is_none() && self.used > 0 {
            self.used -= 1;
            self.inline[self.used] = None;
        }
    }

    pub(crate) fn last_mut(&mut self) -> Option<&mut T> {
        match self.spilled.last_mut() {
            Some(top) => Some(top),
            None => self.inline[..self.used].last_mut()?.as_mut(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returns_entries_last_in_first_out_across_the_spill() {
        let mut stack = CursorStack::of(0);
        for entry in 1..10 {
            stack.push(entry);
        }
        for entry in (0..10).rev() {
            assert_eq!(stack.last_mut(), Some(&mut entry.clone()));
            stack.pop();
            if entry == 5 {
                stack.push(50);
                assert_eq!(stack.last_mut(), Some(&mut 50));
                stack.pop();
            }
        }
        assert_eq!(stack.last_mut(), None);
        stack.pop();
        stack.push(7);
        assert_eq!(stack.last_mut(), Some(&mut 7));
    }
}
