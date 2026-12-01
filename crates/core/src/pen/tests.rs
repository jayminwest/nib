use super::*;

const DISPLAY: Rect = Rect { x: 1512.0, y: 0.0, width: 1920.0, height: 1080.0 };

fn report(x: u16, y: u16) -> PenReport {
    PenReport {
        near: true,
        tip: false,
        lower: false,
        upper: false,
        eraser: false,
        x,
        y,
        pressure: 0,
        tilt_x: 0,
        tilt_y: 0,
    }
}

fn strokes(events: &[Event]) -> Vec<(Phase, Button, u8)> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::Stroke(s) => Some((s.phase, s.button, s.clicks)),
            _ => None,
        })
        .collect()
}

fn only(events: &[Event]) -> Stroke {
    match events {
        [Event::Stroke(s)] => *s,
        other => panic!("not one stroke: {other:?}"),
    }
}

#[test]
fn the_pen_lands_on_the_tablets_display_wherever_it_is() {
    let mut pen = Pen::new();
    let first = pen.step(&report(0, 0), DISPLAY, 0.0);
    assert_eq!(first[0], Event::Near { eraser: false });
    let Event::Stroke(corner) = first[1] else { panic!("{first:?}") };
    assert_eq!((corner.phase, corner.x, corner.y), (Phase::Move, 1512.0, 0.0));

    let far = only(&pen.step(&report(POSITION_MAX, POSITION_MAX), DISPLAY, 0.0));
    assert_eq!((far.x, far.y), (1512.0 + 1919.0, 1079.0));

    // The display moved (another machine, another arrangement): so does the pen.
    let moved = Rect { x: -1920.0, y: 300.0, ..DISPLAY };
    let there = only(&pen.step(&report(0, 0), moved, 0.0));
    assert_eq!((there.x, there.y), (-1920.0, 300.0));
}

#[test]
fn a_touch_is_down_drags_then_up_with_its_pressure() {
    let mut pen = Pen::new();
    pen.step(&report(100, 100), DISPLAY, 0.0);
    let touch = PenReport { tip: true, pressure: PRESSURE_MAX, ..report(100, 100) };
    let down = only(&pen.step(&touch, DISPLAY, 0.1));
    assert_eq!(
        (down.phase, down.button, down.clicks, down.pressure),
        (Phase::Down, Button::Tip, 1, 1.0)
    );
    let half = PenReport { pressure: PRESSURE_MAX / 2, ..touch };
    let drag = only(&pen.step(&half, DISPLAY, 0.2));
    assert_eq!((drag.phase, drag.button), (Phase::Drag, Button::Tip));
    assert!((drag.pressure - 0.5).abs() < 0.001);
    let up = only(&pen.step(&report(100, 100), DISPLAY, 0.3));
    assert_eq!((up.phase, up.button, up.clicks, up.pressure), (Phase::Up, Button::Tip, 1, 0.0));
    assert_eq!(only(&pen.step(&report(100, 100), DISPLAY, 0.4)).phase, Phase::Move);
}

#[test]
fn the_eraser_end_is_told_when_the_pen_arrives() {
    let mut pen = Pen::new();
    let events = pen.step(&PenReport { eraser: true, ..report(0, 0) }, DISPLAY, 0.0);
    assert_eq!(events[0], Event::Near { eraser: true });
}

#[test]
fn barrel_buttons_press_and_release_on_their_own() {
    let mut pen = Pen::new();
    pen.step(&report(0, 0), DISPLAY, 0.0);
    let lower = PenReport { lower: true, ..report(0, 0) };
    assert_eq!(strokes(&pen.step(&lower, DISPLAY, 0.0)), [(Phase::Down, Button::Lower, 1)]);
    assert_eq!(strokes(&pen.step(&lower, DISPLAY, 0.0)), [(Phase::Drag, Button::Lower, 1)]);
    // The upper button goes down as the lower comes up, in one report.
    let upper = PenReport { upper: true, ..report(0, 0) };
    assert_eq!(
        strokes(&pen.step(&upper, DISPLAY, 0.0)),
        [(Phase::Up, Button::Lower, 1), (Phase::Down, Button::Upper, 1)]
    );
    assert_eq!(strokes(&pen.step(&report(0, 0), DISPLAY, 0.0)), [(Phase::Up, Button::Upper, 1)]);
}

#[test]
fn quick_presses_in_one_place_count_up() {
    let mut pen = Pen::new();
    let (touch, hover) = (PenReport { tip: true, ..report(500, 500) }, report(500, 500));
    let press = |pen: &mut Pen, touch: &PenReport, at: f64| {
        let down = strokes(&pen.step(touch, DISPLAY, at));
        let up = strokes(&pen.step(&hover, DISPLAY, at + 0.05));
        assert_eq!(down.last().unwrap().2, up[0].2, "a release carries its press's count");
        up[0].2
    };
    assert_eq!(press(&mut pen, &touch, 0.0), 1);
    assert_eq!(press(&mut pen, &touch, 0.2), 2);
    assert_eq!(press(&mut pen, &touch, 0.4), 3);
    // Too late, then too far away: each starts a new run.
    assert_eq!(press(&mut pen, &touch, 2.0), 1);
    assert_eq!(press(&mut pen, &PenReport { tip: true, ..report(5000, 500) }, 2.1), 1);
}

#[test]
fn leaving_mid_stroke_releases_what_is_held() {
    let mut pen = Pen::new();
    pen.step(&PenReport { tip: true, lower: true, ..report(9, 9) }, DISPLAY, 0.0);
    let gone = pen.step(&PenReport { near: false, ..report(0, 0) }, DISPLAY, 0.1);
    assert_eq!(strokes(&gone), [(Phase::Up, Button::Tip, 1), (Phase::Up, Button::Lower, 1)]);
    assert_eq!(gone.last(), Some(&Event::Far));
    assert!(!pen.near());
    // Nothing is left to end.
    assert_eq!(pen.lift(), []);
    assert_eq!(pen.step(&PenReport { near: false, ..report(0, 0) }, DISPLAY, 0.2), []);
}

#[test]
fn tilt_is_a_share_of_flat_with_away_from_the_user_positive() {
    let mut pen = Pen::new();
    let events = pen.step(&PenReport { tilt_x: 45, tilt_y: -127, ..report(0, 0) }, DISPLAY, 0.0);
    let Event::Stroke(s) = events[1] else { panic!("{events:?}") };
    assert_eq!((s.tilt_x, s.tilt_y), (0.5, 1.0));
}
