use std::time::{Duration, Instant};

const DEFAULT_MAX_STEPS: usize = 64;
const COALESCE_WINDOW: Duration = Duration::from_millis(600);

#[derive(Debug, Clone)]
struct HistoryEntry<T> {
    label: String,
    coalesce_key: Option<String>,
    timestamp: Instant,
    state: T,
}

/// Generic, bounded undo/redo history with time-window coalescing for continuous controls.
#[derive(Debug)]
pub struct UndoHistory<T> {
    undo: Vec<HistoryEntry<T>>,
    redo: Vec<HistoryEntry<T>>,
    max_steps: usize,
    coalesce_window: Duration,
}

impl<T: Clone> Default for UndoHistory<T> {
    fn default() -> Self {
        Self::new(DEFAULT_MAX_STEPS)
    }
}

impl<T: Clone> UndoHistory<T> {
    pub fn new(max_steps: usize) -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            max_steps: max_steps.max(1),
            coalesce_window: COALESCE_WINDOW,
        }
    }

    /// Record `previous_state` before a mutation occurs.
    ///
    /// If `coalesce_key` matches the latest undo entry within the coalesce window,
    /// the original pre-drag state is preserved so an entire drag undoes in one step.
    pub fn push(
        &mut self,
        label: impl Into<String>,
        coalesce_key: Option<String>,
        previous_state: T,
    ) {
        let now = Instant::now();
        let label = label.into();

        if let (Some(key), Some(last)) = (coalesce_key.as_deref(), self.undo.last_mut())
            && last.coalesce_key.as_deref() == Some(key)
            && now.duration_since(last.timestamp) <= self.coalesce_window
        {
            last.timestamp = now;
            last.label = label;
            self.redo.clear();
            return;
        }

        if self.undo.len() >= self.max_steps {
            self.undo.remove(0);
        }
        self.undo.push(HistoryEntry {
            label,
            coalesce_key,
            timestamp: now,
            state: previous_state,
        });
        self.redo.clear();
    }

    pub fn undo(&mut self, current_state: T) -> Option<(String, T)> {
        let entry = self.undo.pop()?;
        let label = entry.label.clone();
        self.redo.push(HistoryEntry {
            label: entry.label,
            coalesce_key: None,
            timestamp: Instant::now(),
            state: current_state,
        });
        Some((label, entry.state))
    }

    pub fn redo(&mut self, current_state: T) -> Option<(String, T)> {
        let entry = self.redo.pop()?;
        let label = entry.label.clone();
        self.undo.push(HistoryEntry {
            label: entry.label,
            coalesce_key: None,
            timestamp: Instant::now(),
            state: current_state,
        });
        Some((label, entry.state))
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo_label(&self) -> Option<&str> {
        self.undo.last().map(|e| e.label.as_str())
    }

    pub fn redo_label(&self) -> Option<&str> {
        self.redo.last().map(|e| e.label.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_redo_roundtrip_and_clears_redo_on_new_push() {
        let mut h = UndoHistory::new(10);
        h.push("Set Volume", None, 0);
        h.push("Mute", None, 1);

        assert!(h.can_undo());
        assert_eq!(h.undo_label(), Some("Mute"));

        let (lbl, prev) = h.undo(2).expect("undo 1");
        assert_eq!(lbl, "Mute");
        assert_eq!(prev, 1);
        assert!(h.can_redo());

        let (lbl, next) = h.redo(1).expect("redo 1");
        assert_eq!(lbl, "Mute");
        assert_eq!(next, 2);

        let _ = h.undo(2);
        h.push("Route App", None, 1);
        assert!(!h.can_redo());
    }

    #[test]
    fn coalesces_continuous_drags_into_single_step() {
        let mut h = UndoHistory::new(10);
        h.push("Volume -1 dB", Some("vol:media".into()), 0);
        h.push("Volume -2 dB", Some("vol:media".into()), -1);
        h.push("Volume -6 dB", Some("vol:media".into()), -2);

        let (lbl, prev) = h.undo(-6).expect("single undo");
        assert_eq!(lbl, "Volume -6 dB");
        assert_eq!(prev, 0);
        assert!(!h.can_undo());
    }

    #[test]
    fn respects_max_capacity() {
        let mut h = UndoHistory::new(2);
        h.push("A", None, 1);
        h.push("B", None, 2);
        h.push("C", None, 3);
        assert_eq!(h.undo(4).unwrap().1, 3);
        assert_eq!(h.undo(3).unwrap().1, 2);
        assert!(!h.can_undo());
    }
}
