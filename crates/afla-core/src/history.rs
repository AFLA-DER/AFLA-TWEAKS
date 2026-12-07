//! Back and forward between pages, like a browser.

/// Pages visited before the current one, and the ones left by going back.
#[derive(Clone, Debug, Default)]
pub struct History<T> {
    back: Vec<T>,
    forward: Vec<T>,
}

/// Most pages remembered for "back".
pub const HISTORY_LIMIT: usize = 50;

impl<T: Copy + PartialEq> History<T> {
    pub fn new() -> Self {
        Self {
            back: Vec::new(),
            forward: Vec::new(),
        }
    }

    /// Going from `from` to `to` by choice: `from` is remembered and the pages
    /// ahead are forgotten.
    pub fn visit(&mut self, from: T, to: T) {
        if from == to {
            return;
        }
        self.back.push(from);
        if self.back.len() > HISTORY_LIMIT {
            self.back.remove(0);
        }
        self.forward.clear();
    }

    /// Whether "back" would go anywhere (for the arrow in the title bar).
    pub fn can_back(&self, current: T, allowed: impl Fn(T) -> bool) -> bool {
        self.back
            .iter()
            .any(|page| *page != current && allowed(*page))
    }

    /// Whether "forward" would go anywhere.
    pub fn can_forward(&self, current: T, allowed: impl Fn(T) -> bool) -> bool {
        self.forward
            .iter()
            .any(|page| *page != current && allowed(*page))
    }

    /// The page to go back to from `current`, skipping pages that `allowed`
    /// refuses (e.g. hidden in this mode).
    pub fn back(&mut self, current: T, allowed: impl Fn(T) -> bool) -> Option<T> {
        while let Some(page) = self.back.pop() {
            if page != current && allowed(page) {
                self.forward.push(current);
                return Some(page);
            }
        }
        None
    }

    /// The page to go forward to after going back.
    pub fn forward(&mut self, current: T, allowed: impl Fn(T) -> bool) -> Option<T> {
        while let Some(page) = self.forward.pop() {
            if page != current && allowed(page) {
                self.back.push(current);
                return Some(page);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn back_and_forward_like_a_browser() {
        let mut history = History::new();
        history.visit(1, 2);
        history.visit(2, 3);
        assert!(history.can_back(3, |_| true));
        assert!(!history.can_forward(3, |_| true));
        assert_eq!(history.back(3, |_| true), Some(2));
        assert_eq!(history.back(2, |_| true), Some(1));
        assert_eq!(history.back(1, |_| true), None);
        assert_eq!(history.forward(1, |_| true), Some(2));
        assert_eq!(history.forward(2, |_| true), Some(3));
        assert_eq!(history.forward(3, |_| true), None);
    }

    #[test]
    fn a_new_visit_forgets_the_pages_ahead() {
        let mut history = History::new();
        history.visit(1, 2);
        history.visit(2, 3);
        assert_eq!(history.back(3, |_| true), Some(2));
        history.visit(2, 4);
        assert_eq!(history.forward(4, |_| true), None);
        assert_eq!(history.back(4, |_| true), Some(2));
    }

    #[test]
    fn staying_on_a_page_is_not_a_visit_and_hidden_pages_are_skipped() {
        let mut history = History::new();
        history.visit(1, 1);
        assert_eq!(history.back(1, |_| true), None);
        history.visit(1, 2);
        history.visit(2, 3);
        // Page 2 is hidden now (e.g. a Pro page in Base mode): back goes to 1.
        assert_eq!(history.back(3, |page| page != 2), Some(1));
    }

    #[test]
    fn only_the_last_pages_are_kept() {
        let mut history = History::new();
        for page in 0..(HISTORY_LIMIT as u32 + 10) {
            history.visit(page, page + 1);
        }
        let mut steps = 0;
        let mut current = HISTORY_LIMIT as u32 + 10;
        while let Some(page) = history.back(current, |_| true) {
            current = page;
            steps += 1;
        }
        assert_eq!(steps, HISTORY_LIMIT);
    }
}
