//! The connections currently open, and when the helper may quit.
//!
//! Connections are accepted on the listener's queue and each one reports its end on its
//! own, and any program of the Mac can open and close connections to the helper (they are
//! refused only when they send a message). So the count is kept under a lock.
//!
//! The helper quits once it has had no connection for `IDLE`, not as soon as the last one
//! ends: launchd starts a job at most once every 10 seconds by default (ThrottleInterval,
//! launchd.plist(5)), so a helper that quit after each request made the next one wait up
//! to 10 seconds (seen on the Mac: 13 requests of the self-test took 131 s).

use std::sync::Mutex;
use std::time::Duration;

/// How long the helper stays without any connection before it quits.
pub const IDLE: Duration = Duration::from_secs(30);

#[derive(Default)]
pub struct OpenConnections(Mutex<State>);

#[derive(Default)]
struct State {
    open: usize,
    /// Counts the connections ever accepted: an idle period is over as soon as it changes.
    accepted: u64,
}

impl OpenConnections {
    pub const fn new() -> Self {
        OpenConnections(Mutex::new(State { open: 0, accepted: 0 }))
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn add(&self) {
        let mut state = self.state();
        state.open += 1;
        state.accepted += 1;
    }

    /// Forgets a connection that ended. When no connection is left open, returns the mark
    /// of this idle period, for `quit_if_still_idle`.
    pub fn remove(&self) -> Option<u64> {
        let mut state = self.state();
        state.open = state.open.saturating_sub(1);
        (state.open == 0).then_some(state.accepted)
    }

    pub fn count(&self) -> usize {
        self.state().open
    }

    /// Calls `quit` if no connection was accepted since `mark` was given. `quit` runs with
    /// the lock held, so no connection is accepted while the helper quits.
    pub fn quit_if_still_idle(&self, mark: u64, quit: impl FnOnce()) -> bool {
        let state = self.state();
        if state.open == 0 && state.accepted == mark {
            quit();
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::OpenConnections;

    #[test]
    fn counted_from_several_threads() {
        let open = OpenConnections::new();
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| {
                    for _ in 0..20_000 {
                        open.add();
                        open.remove();
                    }
                });
            }
        });
        assert_eq!(open.count(), 0);
        open.add();
        open.add();
        assert_eq!(open.remove(), None, "closing one of two does not report the last one");
        assert!(open.remove().is_some(), "closing the last one reports it");
    }

    #[test]
    fn quits_only_after_an_idle_period_with_no_new_connection() {
        let open = OpenConnections::new();
        open.add();
        let mark = open.remove().unwrap();
        // A new connection came during the wait: the helper stays.
        open.add();
        assert!(!open.quit_if_still_idle(mark, || panic!("must not quit with a connection open")));
        let mark2 = open.remove().unwrap();
        assert!(!open.quit_if_still_idle(mark, || panic!("an older idle period is over")));
        let mut quit = false;
        assert!(open.quit_if_still_idle(mark2, || quit = true));
        assert!(quit);
    }
}
