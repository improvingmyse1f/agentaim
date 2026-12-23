use agentaim_core::{AimPoint, AimTarget, RoundStats, TargetField, TrainingHistory};
use std::time::Duration;

fn field() -> TargetField {
    let mut field = TargetField::new(800.0, 600.0, 3, Default::default());
    field.place(0, AimTarget::new(AimPoint::new(0.0, 0.0), 20.0));
    field.place(2, AimTarget::new(AimPoint::new(20.0, 0.0), 4.0));
    field
}

#[test]
fn normalizes_hit_and_nearest_miss_offsets() {
    let mut stats = RoundStats::new(false);
    let field = field();
    assert_eq!(
        stats.fire(AimPoint::new(10.0, 0.0), &field, Duration::ZERO, None),
        Some(0)
    );
    assert_eq!(
        stats.fire(AimPoint::new(20.0, -3.0), &field, Duration::ZERO, None),
        None
    );
    let shots = stats.recent_shots();
    assert_eq!(shots.len(), 2);
    assert_eq!((shots[0].x, shots[0].y, shots[0].hit), (1.0, 0.0, true));
    assert_eq!((shots[1].x, shots[1].y, shots[1].hit), (0.0, -1.5, false));
    assert_eq!(stats.board.accuracy(), 0.5);
    assert_eq!(stats.board.streak(), 0);
    assert_eq!(stats.board.best_streak(), 1);
    assert_eq!(stats.mean_time_to_hit(), None);
}

#[test]
fn latest_sixty_four_samples_do_not_limit_totals() {
    let field = field();
    let mut stats = RoundStats::new(false);
    for y in 0..201 {
        stats.fire(AimPoint::new(0.0, y as f64), &field, Duration::ZERO, None);
    }
    assert_eq!(stats.board.shots(), 201);
    assert_eq!(stats.board.hits(), 11);
    let shots = stats.recent_shots();
    assert_eq!(shots.len(), 64);
    assert_eq!(shots.front().unwrap().y, 13.7);
    assert_eq!(shots.back().unwrap().y, 20.0);
}

#[test]
fn history_keeps_newest_twenty_nonempty_rounds() {
    let field = field();
    let mut history = TrainingHistory::<u32>::default();
    history.record(RoundStats::new(false), 0);
    assert!(history.rounds().is_empty());
    for round in 1..=30 {
        let mut stats = RoundStats::new(false);
        stats.fire(AimPoint::new(0.0, 0.0), &field, Duration::ZERO, None);
        history.record(stats, round);
    }
    history.record(RoundStats::new(true), 100);
    let rounds = history.rounds();
    assert_eq!(rounds.len(), 20);
    let details: Vec<_> = rounds.iter().map(|(_, details)| *details).collect();
    assert_eq!(details, (11..=30).rev().collect::<Vec<_>>());
    assert!(rounds.iter().all(|(stats, _)| stats.board.shots() == 1));
}

#[test]
fn micro_flick_counts_corrections_and_excludes_unfinished_time() {
    let field = field();
    let mut stats = RoundStats::new(true);
    let miss = AimPoint::new(0.0, 20.0);
    let hit = AimPoint::new(0.0, 0.0);
    stats.fire(miss, &field, Duration::from_millis(150), None);
    assert_eq!(stats.mean_time_to_hit(), None);
    stats.fire(miss, &field, Duration::from_millis(300), None);
    stats.fire(hit, &field, Duration::from_millis(600), None);
    stats.fire(hit, &field, Duration::from_secs(1), None);
    stats.fire(miss, &field, Duration::from_secs(5), None);
    assert!(stats.micro);
    assert_eq!(stats.attempted_targets, 3);
    assert_eq!(stats.first_shot_hits, 1);
    assert_eq!(stats.board.hits(), 2);
    assert_eq!(stats.board.shots(), 5);
    assert_eq!(stats.mean_time_to_hit(), Some(Duration::from_millis(500)));
}

#[test]
fn custom_mask_accepts_visible_corners_and_rejects_transparent_center() {
    let mut field = TargetField::new(100.0, 100.0, 1, Default::default());
    field.place(0, AimTarget::new(AimPoint::new(0.0, 0.0), 12.0));
    let mask = |point: AimPoint, target: AimTarget| {
        let x = point.x - target.center.x;
        let y = point.y - target.center.y;
        (2.0..=6.0).contains(&x) && (-6.0..=-2.0).contains(&y)
    };
    let mut stats = RoundStats::new(false);
    assert_eq!(
        stats.fire(AimPoint::new(0.0, 0.0), &field, Duration::ZERO, Some(&mask)),
        None
    );
    assert_eq!(
        stats.fire(
            AimPoint::new(5.0, -5.0),
            &field,
            Duration::ZERO,
            Some(&mask)
        ),
        Some(0)
    );
    assert_eq!(stats.board.shots(), 2);
    assert_eq!(stats.board.hits(), 1);
    assert!(!stats.recent_shots()[0].hit);
    let corner = &stats.recent_shots()[1];
    assert!(corner.hit);
    assert_eq!((corner.x, corner.y), (5.0 / 6.0, -5.0 / 6.0));
}

#[test]
fn overlapping_masked_targets_choose_nearest_visible_then_lowest_index() {
    let mut field = TargetField::new(100.0, 100.0, 3, Default::default());
    field.place(0, AimTarget::new(AimPoint::new(-2.0, 0.0), 12.0));
    field.place(1, AimTarget::new(AimPoint::new(-1.0, 0.0), 12.0));
    field.place(2, AimTarget::new(AimPoint::new(-2.0, 0.0), 12.0));
    let mask = |point: AimPoint, target: AimTarget| {
        let x = point.x - target.center.x;
        (2.0..=6.0).contains(&x) && (point.y - target.center.y).abs() <= 6.0
    };
    let mut stats = RoundStats::new(false);
    assert_eq!(
        stats.fire(AimPoint::new(0.0, 0.0), &field, Duration::ZERO, Some(&mask)),
        Some(0)
    );
    assert_eq!(
        stats.fire(AimPoint::new(2.0, 0.0), &field, Duration::ZERO, Some(&mask)),
        Some(1)
    );
    assert_eq!(stats.recent_shots()[0].x, 2.0 / 6.0);
    assert_eq!(stats.recent_shots()[1].x, 3.0 / 6.0);
}

#[test]
fn nearest_miss_tie_uses_lowest_index_even_with_different_radii() {
    let mut field = TargetField::new(100.0, 100.0, 2, Default::default());
    field.place(0, AimTarget::new(AimPoint::new(-2.0, 0.0), 4.0));
    field.place(1, AimTarget::new(AimPoint::new(2.0, 0.0), 2.0));
    let mut stats = RoundStats::new(false);
    assert_eq!(
        stats.fire(AimPoint::new(0.0, 3.0), &field, Duration::ZERO, None),
        None
    );
    let shot = &stats.recent_shots()[0];
    assert_eq!((shot.x, shot.y, shot.hit), (1.0, 1.5, false));
}
