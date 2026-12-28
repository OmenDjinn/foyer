use super::*;

fn menu(n: usize) -> Menu {
    Menu {
        name: "M".into(),
        labels: (0..n).map(|i| format!("e{i}")).collect(),
        center_cancel: true,
        size: 0.4,
        opacity: 0.9,
    }
}

fn open(m: &mut Model, t: Instant, n: usize) -> Effect {
    m.apply(
        Msg::Open {
            menu: menu(n),
            output: Some("DP-1".into()),
        },
        t,
    )
}

fn ms(t: Instant, n: u64) -> Instant {
    t + Duration::from_millis(n)
}

#[test]
fn open_sel_close() {
    let t = Instant::now();
    let mut m = Model::new();
    assert!(!m.is_shown());
    assert_eq!(open(&mut m, t, 4), Effect::Show);
    assert!(m.is_shown() && m.menu().is_some());
    assert_eq!(m.output(), Some("DP-1"));
    assert_eq!(m.apply(Msg::Sel(Some(3)), t), Effect::Redraw);
    assert_eq!(m.selected(), Some(3));
    // the same slice again changes nothing, so nothing is drawn
    assert_eq!(m.apply(Msg::Sel(Some(3)), t), Effect::None);
    assert_eq!(m.apply(Msg::Sel(None), t), Effect::Redraw);
    assert_eq!(m.apply(Msg::Sel(None), t), Effect::None);
    // a slice that does not exist selects nothing
    m.apply(Msg::Sel(Some(2)), t);
    assert_eq!(m.apply(Msg::Sel(Some(9)), t), Effect::Redraw);
    assert_eq!(m.selected(), None);
    assert_eq!(m.apply(Msg::Close, t), Effect::Hide);
    assert!(!m.is_shown() && m.menu().is_none());
    assert_eq!(
        m.apply(Msg::Close, t),
        Effect::None,
        "closing a closed menu"
    );
}

#[test]
fn messages_for_a_menu_that_is_not_shown_do_nothing() {
    let t = Instant::now();
    let mut m = Model::new();
    assert_eq!(m.apply(Msg::Sel(Some(1)), t), Effect::None);
    assert_eq!(m.apply(Msg::Fire(1), t), Effect::None);
    assert_eq!(m.apply(Msg::Close, t), Effect::None);
    assert_eq!(m.eof(), Effect::None);
    assert!(!m.is_shown());
}

#[test]
fn fire_flashes_for_120_ms_then_closes_by_itself() {
    let t = Instant::now();
    let mut m = Model::new();
    open(&mut m, t, 8);
    assert_eq!(m.apply(Msg::Fire(5), ms(t, 300)), Effect::Redraw);
    assert!(m.fired() && m.selected() == Some(5) && m.is_shown());
    assert_eq!(m.appear(ms(t, 301)), 1.0);
    assert_eq!(m.wake_at(ms(t, 310)), Some(ms(t, 420)));
    assert_eq!(m.tick(ms(t, 419)), Effect::None);
    assert!(m.is_shown());
    assert_eq!(m.tick(ms(t, 420)), Effect::Hide);
    assert!(!m.is_shown() && !m.fired());
}

#[test]
fn nothing_changes_the_flash_but_an_end_of_the_connection_or_a_new_menu() {
    let t = Instant::now();
    let mut m = Model::new();
    open(&mut m, t, 4);
    m.apply(Msg::Fire(1), t);
    assert_eq!(m.apply(Msg::Sel(Some(2)), t), Effect::None);
    assert_eq!(m.selected(), Some(1));
    assert_eq!(m.apply(Msg::Fire(3), t), Effect::None);
    // a close that arrives during the flash lets it finish
    assert_eq!(m.apply(Msg::Close, ms(t, 10)), Effect::None);
    assert!(m.fired());
    assert_eq!(m.tick(ms(t, 130)), Effect::Hide);
    // a new menu during a flash replaces it
    open(&mut m, t, 4);
    m.apply(Msg::Fire(1), t);
    assert_eq!(open(&mut m, ms(t, 5), 2), Effect::Show);
    assert!(!m.fired() && m.selected().is_none());
    // the connection ending closes it at once, flash or not
    m.apply(Msg::Fire(1), t);
    assert_eq!(m.eof(), Effect::Hide);
    assert!(!m.is_shown());
}

#[test]
fn fire_of_a_missing_slice_just_closes() {
    let t = Instant::now();
    let mut m = Model::new();
    open(&mut m, t, 3);
    assert_eq!(m.apply(Msg::Fire(3), t), Effect::Hide);
    assert!(!m.is_shown());
}

#[test]
fn the_fade_counts_from_the_first_frame_and_lasts_80_ms() {
    let t = Instant::now();
    let mut m = Model::new();
    open(&mut m, t, 4);
    // before the first frame is drawn the host does not need to wake for the fade
    assert_eq!(m.wake_at(t), None);
    // the map took 50 ms: the fade starts now, not at the open
    let drawn = ms(t, 50);
    m.first_frame(drawn);
    assert_eq!(m.appear(drawn), 0.0);
    assert!((m.appear(ms(drawn, 40)) - 0.5).abs() < 1e-3);
    assert_eq!(m.appear(ms(drawn, 80)), 1.0);
    assert_eq!(m.appear(ms(drawn, 500)), 1.0);
    assert_eq!(m.wake_at(ms(drawn, 10)), Some(ms(drawn, 10) + STEP));
    assert_eq!(m.tick(ms(drawn, 10)), Effect::Redraw);
    // done: no more frames
    assert_eq!(m.tick(ms(drawn, 200)), Effect::None);
    assert_eq!(m.wake_at(ms(drawn, 200)), None);
    // first_frame is once per open
    m.first_frame(ms(drawn, 300));
    assert_eq!(m.appear(ms(drawn, 300)), 1.0);
}

#[test]
fn an_open_while_open_replaces_the_menu_and_keeps_the_fade() {
    let t = Instant::now();
    let mut m = Model::new();
    open(&mut m, t, 4);
    m.first_frame(t);
    m.apply(Msg::Sel(Some(2)), t);
    assert_eq!(open(&mut m, ms(t, 500), 6), Effect::Show);
    assert_eq!(m.menu().map(|x| x.labels.len()), Some(6));
    assert_eq!(m.selected(), None);
    assert_eq!(m.appear(ms(t, 500)), 1.0, "no second fade-in");
}
