//! Session-only history. Store offsets in target radii, never absolute mouse positions.
use crate::{AimPoint, AimTarget, ScoreBoard, TargetField};
use std::collections::VecDeque;
use std::time::Duration;

const SAMPLE_LIMIT: usize = 64;
const ROUND_LIMIT: usize = 20;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShotOffset {
    pub x: f64,
    pub y: f64,
    pub hit: bool,
}

#[derive(Clone, Debug)]
pub struct RoundStats {
    pub board: ScoreBoard,
    pub micro: bool,
    pub attempted_targets: u32,
    pub first_shot_hits: u32,
    first_attempt: bool,
    last_hit: Option<Duration>,
    samples: VecDeque<ShotOffset>,
}

impl RoundStats {
    pub fn new(micro: bool) -> Self {
        Self {
            board: ScoreBoard::new(),
            micro,
            attempted_targets: 0,
            first_shot_hits: 0,
            first_attempt: true,
            last_hit: None,
            samples: VecDeque::with_capacity(SAMPLE_LIMIT),
        }
    }

    pub fn mean_time_to_hit(&self) -> Option<Duration> {
        self.last_hit?.checked_div(self.board.hits())
    }

    pub fn recent_shots(&self) -> &VecDeque<ShotOffset> {
        &self.samples
    }

    /// Resolve the shot before replacing the target. On a miss use the nearest center.
    pub fn fire(
        &mut self,
        point: AimPoint,
        field: &TargetField,
        elapsed: Duration,
        mask: Option<&dyn Fn(AimPoint, AimTarget) -> bool>,
    ) -> Option<usize> {
        let hit = field.hit_test_with(point, mask);
        self.board.register_shot(hit.is_some());
        if self.micro {
            if self.first_attempt {
                self.attempted_targets += 1;
                self.first_shot_hits += u32::from(hit.is_some());
            }
            if hit.is_some() {
                self.last_hit = Some(elapsed);
            }
            self.first_attempt = hit.is_some();
        }
        let target = hit.and_then(|i| field.target(i)).or_else(|| {
            (0..field.capacity())
                .filter_map(|i| field.target(i))
                .min_by(|a, b| {
                    a.center
                        .distance(point)
                        .total_cmp(&b.center.distance(point))
                })
        });
        if let Some(target) = target.filter(|t| t.radius() > 0.0) {
            if self.samples.len() == SAMPLE_LIMIT {
                self.samples.pop_front();
            }
            self.samples.push_back(ShotOffset {
                x: (point.x - target.center.x) / target.radius(),
                y: (point.y - target.center.y) / target.radius(),
                hit: hit.is_some(),
            });
        }
        hit
    }
}

/// Platform-specific round details (including a snapshot of the artwork) stay in the shell.
pub struct TrainingHistory<T> {
    rounds: VecDeque<(RoundStats, T)>,
}

impl<T> Default for TrainingHistory<T> {
    fn default() -> Self {
        Self {
            rounds: VecDeque::new(),
        }
    }
}

impl<T> TrainingHistory<T> {
    pub fn record(&mut self, stats: RoundStats, details: T) {
        if stats.board.shots() == 0 {
            return;
        }
        if self.rounds.len() == ROUND_LIMIT {
            self.rounds.pop_back();
        }
        self.rounds.push_front((stats, details));
    }

    pub fn rounds(&self) -> &VecDeque<(RoundStats, T)> {
        &self.rounds
    }
}
