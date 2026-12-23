//! Hover confirmation has its own clock. An already parked cursor never starts a round.
use std::time::{Duration, Instant};

const TIMEOUT: Duration = Duration::from_secs(10);
const CONFIRM: Duration = Duration::from_secs(2);

#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    Wait,
    Repaint,
    Dismiss,
    Start,
}

pub struct Dwell {
    deadline: Instant,
    requires_exit: bool,
    entered: Option<Instant>,
}

impl Dwell {
    pub fn new(now: Instant, inside: bool) -> Self {
        Self {
            deadline: now + TIMEOUT,
            requires_exit: inside,
            entered: None,
        }
    }

    pub fn progress(&self, now: Instant) -> Option<f64> {
        self.entered
            .map(|start| (now.duration_since(start).as_secs_f64() / CONFIRM.as_secs_f64()).min(1.0))
    }

    pub fn sample(&mut self, now: Instant, inside: bool) -> Action {
        if self.entered.is_none() && now >= self.deadline {
            return Action::Dismiss;
        }
        if !inside {
            self.requires_exit = false;
            return if self.entered.take().is_some() {
                self.deadline = now + TIMEOUT;
                Action::Repaint
            } else {
                Action::Wait
            };
        }
        if self.requires_exit {
            return Action::Wait;
        }
        let entered = *self.entered.get_or_insert(now);
        if now.duration_since(entered) >= CONFIRM {
            Action::Start
        } else {
            Action::Repaint
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parked_cursor_times_out_without_taking_input() {
        let now = Instant::now();
        let mut ring = Dwell::new(now, true);
        assert_eq!(ring.sample(now + CONFIRM, true), Action::Wait);
        assert_eq!(ring.sample(now + TIMEOUT, true), Action::Dismiss);
    }

    #[test]
    fn entry_before_timeout_can_finish_after_timeout() {
        let now = Instant::now();
        let mut ring = Dwell::new(now, false);
        let entered = now + Duration::from_millis(9500);
        assert_eq!(ring.sample(entered, true), Action::Repaint);
        assert_eq!(ring.progress(entered + Duration::from_secs(1)), Some(0.5));
        assert_eq!(ring.sample(entered + CONFIRM, true), Action::Start);
    }

    #[test]
    fn exit_clears_progress_and_renews_deadline() {
        let now = Instant::now();
        let mut ring = Dwell::new(now, true);
        assert_eq!(ring.sample(now, false), Action::Wait);
        assert_eq!(
            ring.sample(now + Duration::from_secs(9), true),
            Action::Repaint
        );
        assert_eq!(ring.sample(now + TIMEOUT, false), Action::Repaint);
        assert_eq!(ring.progress(now + TIMEOUT), None);
        assert_eq!(ring.sample(now + TIMEOUT + CONFIRM, true), Action::Repaint);
    }
}
