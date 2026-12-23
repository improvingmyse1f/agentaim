//! The history window is created on demand. A replay starts the selected mode
//! with the current settings, while the plot always uses that round's artwork.
use super::*;

pub(super) const HISTORY_CLASS: &str = "AgentAimHistoryWindow";
const ID_PICKER: i32 = 2001;
const ID_REPLAY: usize = ID_SAVE;
const PLOT_RADIUS: f64 = 80.0;
const PLOT_EXTENT: f64 = 1.4;

pub(super) struct HistoryEntry {
    pub elapsed: Duration,
    pub sensitivity: Sensitivity,
    pub avatar: Option<Avatar>,
}

fn average(stats: &RoundStats) -> String {
    match stats.mean_time_to_hit() {
        Some(t) if t.as_millis() == 0 => "<1 ms".into(),
        Some(t) => format!("{:.0} ms", t.as_secs_f64() * 1000.0),
        None => "—".into(),
    }
}

pub(super) fn summary(stats: &RoundStats) -> String {
    let b = stats.board;
    if stats.micro {
        format!(
            "Micro   {}/{} hits   ·   First shot {}/{}   ·   Avg {}",
            b.hits(),
            b.shots(),
            stats.first_shot_hits,
            stats.attempted_targets,
            average(stats)
        )
    } else {
        format!(
            "Last round   {}/{} hits ({:.1}%)   ·   Best streak {}   ·   {} pts",
            b.hits(),
            b.shots(),
            b.accuracy() * 100.0,
            b.best_streak(),
            b.score()
        )
    }
}

pub(super) unsafe fn show() {
    let Some(app) = APP.as_ref() else { return };
    let mut hwnd = app.history_hwnd;
    if hwnd.is_null() {
        hwnd = create_panel(HISTORY_CLASS, "AgentAim Training history", 584, 390);
        if hwnd.is_null() {
            return;
        }
        if let Some(app) = APP.as_mut() {
            app.history_hwnd = hwnd;
        }
    }
    let Some(app) = APP.as_ref() else { return };
    let rounds = app.history.rounds();
    SendDlgItemMessageW(hwnd, ID_PICKER, CB_RESETCONTENT, 0, 0);
    for (i, (stats, entry)) in rounds.iter().enumerate() {
        let mode = if stats.micro {
            "Micro flicks"
        } else {
            "Three targets"
        };
        let shape = if entry.avatar.is_some() {
            "  ·  Avatar"
        } else {
            ""
        };
        combo_add(
            hwnd,
            ID_PICKER,
            &format!(
                "{}.  {}{}  ·  {}/{} hits",
                i + 1,
                mode,
                shape,
                stats.board.hits(),
                stats.board.shots()
            ),
        );
    }
    if rounds.is_empty() {
        combo_add(hwnd, ID_PICKER, "No rounds yet");
    }
    SendDlgItemMessageW(hwnd, ID_PICKER, CB_SETCURSEL, 0, 0);
    set_control_text(
        hwnd,
        ID_REPLAY as i32,
        if rounds.is_empty() {
            "Start training"
        } else {
            "Replay"
        },
    );
    InvalidateRect(hwnd, null(), 1);
    ShowWindow(hwnd, SW_SHOW);
    SetForegroundWindow(hwnd);
}

unsafe fn selected(hwnd: HWND) -> usize {
    SendDlgItemMessageW(hwnd, ID_PICKER, CB_GETCURSEL, 0, 0) as usize
}

pub(super) unsafe extern "system" fn procedure(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_CREATE => {
            label(hwnd, "Shot placement", 20, 22, 170, 24);
            control(
                hwnd,
                "COMBOBOX",
                "",
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | CBS_DROPDOWNLIST as u32,
                214,
                18,
                350,
                320,
                ID_PICKER,
            );
            label(
                hwnd,
                "Last 20 rounds  ·  Cleared when you quit",
                20,
                347,
                366,
                24,
            );
            control(
                hwnd,
                "BUTTON",
                "Replay",
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_DEFPUSHBUTTON as u32,
                430,
                338,
                134,
                32,
                ID_REPLAY as i32,
            );
            0
        }
        WM_COMMAND => {
            let id = wparam & 0xffff;
            if id == ID_PICKER as usize && (wparam >> 16) as u32 == CBN_SELCHANGE {
                InvalidateRect(hwnd, null(), 1);
            } else if id == ID_CANCEL {
                DestroyWindow(hwnd);
            } else if id == ID_REPLAY {
                let index = selected(hwnd);
                if let Some(app) = APP.as_mut() {
                    let micro = app
                        .history
                        .rounds()
                        .get(index)
                        .is_some_and(|(stats, _)| stats.micro);
                    app.begin_round(micro);
                }
            }
            0
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            if let Some((stats, entry)) = APP
                .as_ref()
                .and_then(|a| a.history.rounds().get(selected(hwnd)))
            {
                paint_round(dc, stats, entry);
            } else {
                row(
                    dc,
                    "Fire a shot and end a round to see your results.",
                    20,
                    164,
                    544,
                );
            }
            EndPaint(hwnd, &ps);
            0
        }
        WM_DESTROY => {
            if let Some(app) = APP.as_mut() {
                app.history_hwnd = null_mut();
            }
            0
        }
        _ => DefWindowProcW(hwnd, message, wparam, lparam),
    }
}

unsafe fn row(dc: HDC, text: &str, x: i32, y: i32, w: i32) {
    let mut rect = RECT {
        left: x,
        top: y,
        right: x + w,
        bottom: y + 24,
    };
    SetBkMode(dc, TRANSPARENT as i32);
    SetTextColor(dc, INK);
    DrawTextW(
        dc,
        wide(text).as_ptr(),
        -1,
        &mut rect,
        DT_SINGLELINE | DT_VCENTER,
    );
}

unsafe fn paint_round(dc: HDC, stats: &RoundStats, entry: &HistoryEntry) {
    let b = stats.board;
    let seconds = entry.elapsed.as_secs();
    let profile = match entry.sensitivity.profile {
        GameProfile::CounterStrike2 => "CS2",
        GameProfile::Valorant => "VALORANT",
    };
    let lines = [
        format!(
            "{:.1}% accuracy   ·   {}/{} hits",
            b.accuracy() * 100.0,
            b.hits(),
            b.shots()
        ),
        if stats.micro {
            format!(
                "First shot   {:.1}%",
                100.0 * stats.first_shot_hits as f64 / stats.attempted_targets as f64
            )
        } else {
            format!("Score   {}", b.score())
        },
        if stats.micro {
            format!("Mean time to hit   {}", average(stats))
        } else {
            format!("Best streak   {}", b.best_streak())
        },
        format!("Duration   {}:{:02}", seconds / 60, seconds % 60),
        format!("{}   ·   {}", profile, entry.sensitivity.value),
        format!(
            "Last {} shots   ·   ● Hit   × Miss",
            stats.recent_shots().len()
        ),
        "Distant shots sit on the outer ring.".into(),
    ];
    for (i, line) in lines.iter().enumerate() {
        row(dc, line, 310, 64 + i as i32 * 36, 264);
    }
    let (cx, cy) = (150, 190);
    let old_brush = SelectObject(dc, GetStockObject(DC_BRUSH));
    let old_pen = SelectObject(dc, GetStockObject(NULL_PEN));
    SetDCBrushColor(dc, INK);
    FillRect(
        dc,
        &area(AimPoint::new(cx as f64, cy as f64), 130),
        GetStockObject(DC_BRUSH),
    );
    let outer = (PLOT_RADIUS * PLOT_EXTENT).round() as i32;
    disk(dc, cx, cy, outer, rgb(78, 94, 111));
    disk(dc, cx, cy, outer - 1, INK);
    if let Some(avatar) = &entry.avatar {
        avatar.draw(dc, cx, cy, PLOT_RADIUS as i32);
    } else {
        disk(dc, cx, cy, PLOT_RADIUS as i32, rgb(55, 159, 141));
        disk(dc, cx, cy, PLOT_RADIUS as i32 - 1, rgb(21, 45, 53));
    }
    for shot in stats.recent_shots() {
        let scale = PLOT_RADIUS * (PLOT_EXTENT / shot.x.hypot(shot.y)).min(1.0);
        let x = cx + (scale * shot.x).round() as i32;
        let y = cy + (scale * shot.y).round() as i32;
        if shot.hit {
            disk(dc, x, y, 5, INK);
            disk(dc, x, y, 4, MINT);
        } else {
            for (width, color) in [(4, INK), (2, rgb(255, 173, 74))] {
                let pen = CreatePen(PS_SOLID, width, color);
                let old = SelectObject(dc, pen);
                for dir in [-1, 1] {
                    MoveToEx(dc, x - 4, y - 4 * dir, null_mut());
                    LineTo(dc, x + 4, y + 4 * dir);
                }
                SelectObject(dc, old);
                DeleteObject(pen);
            }
        }
    }
    SelectObject(dc, old_pen);
    SelectObject(dc, old_brush);
}
