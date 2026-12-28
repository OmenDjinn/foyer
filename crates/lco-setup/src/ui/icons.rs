//! Every icon, drawn with cairo from the mockup's paths: nothing comes from an icon theme. SPDX-License-Identifier: GPL-3.0-only

use gtk4::prelude::*;
use gtk4::{cairo, glib};
use lco_setup::model::State;
use std::f64::consts::{FRAC_PI_2, PI};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Glyph {
    Ready,
    Missing,
    Running,
    Waiting,
    Hand,
    Skipped,
    Optional,
    Unavailable,
    /// The small check of the spine.
    Tick,
    Chevron,
    Minimise,
    Maximise,
    Close,
}

impl Glyph {
    pub fn of(state: State) -> Glyph {
        match state {
            State::Ready => Glyph::Ready,
            State::Missing => Glyph::Missing,
            State::Running => Glyph::Running,
            State::Waiting => Glyph::Waiting,
            State::Hand => Glyph::Hand,
            State::Skipped => Glyph::Skipped,
            State::Optional => Glyph::Optional,
            State::Unavailable => Glyph::Unavailable,
        }
    }

    /// The box the path is drawn in, and the line's width in it.
    fn frame(self) -> (f64, f64) {
        match self {
            Glyph::Tick => (12.0, 2.2),
            Glyph::Chevron => (12.0, 1.75),
            Glyph::Minimise | Glyph::Maximise | Glyph::Close => (14.0, 1.4),
            _ => (18.0, 1.75),
        }
    }
}

/// The word for a state: what a screen reader says for its icon.
pub fn state_name(state: State) -> &'static str {
    match state {
        State::Ready => "Ready",
        State::Missing => "Missing",
        State::Running => "Running now",
        State::Waiting => "Waiting",
        State::Hand => "By hand",
        State::Skipped => "Skipped",
        State::Optional => "Optional",
        State::Unavailable => "Not available",
    }
}

/// An icon in the colour of the text around it. With a `label` it is announced, without one it is only decoration.
pub fn icon(glyph: Glyph, size: i32, label: Option<&str>) -> gtk4::DrawingArea {
    let role = if label.is_some() {
        gtk4::AccessibleRole::Img
    } else {
        gtk4::AccessibleRole::Presentation
    };
    let area = gtk4::DrawingArea::builder()
        .content_width(size)
        .content_height(size)
        .halign(gtk4::Align::Center)
        .valign(gtk4::Align::Center)
        .can_target(false)
        .accessible_role(role)
        .build();
    if let Some(label) = label {
        area.update_property(&[gtk4::accessible::Property::Label(label)]);
    }
    area.set_draw_func(move |area, cr, w, h| {
        let colour = area.color();
        cr.set_source_rgba(
            colour.red().into(),
            colour.green().into(),
            colour.blue().into(),
            colour.alpha().into(),
        );
        let turn = match (glyph, area.frame_clock()) {
            // 1.4 s a turn.
            (Glyph::Running, Some(clock)) => {
                (clock.frame_time() % 1_400_000) as f64 / 1_400_000.0 * 2.0 * PI
            }
            _ => 0.0,
        };
        draw(cr, glyph, f64::from(w.min(h)), turn);
    });
    if glyph == Glyph::Running {
        area.add_tick_callback(|area, _| {
            area.queue_draw();
            glib::ControlFlow::Continue
        });
    }
    area
}

fn draw(cr: &cairo::Context, glyph: Glyph, size: f64, turn: f64) {
    let (frame, width) = glyph.frame();
    cr.scale(size / frame, size / frame);
    cr.set_line_width(width);
    cr.set_line_cap(cairo::LineCap::Round);
    cr.set_line_join(cairo::LineJoin::Round);
    let line = |points: &[(f64, f64)]| {
        cr.new_sub_path();
        for (i, (x, y)) in points.iter().enumerate() {
            if i == 0 {
                cr.move_to(*x, *y);
            } else {
                cr.line_to(*x, *y);
            }
        }
    };
    let circle = || {
        cr.new_sub_path();
        cr.arc(9.0, 9.0, 7.5, 0.0, 2.0 * PI);
    };
    match glyph {
        Glyph::Ready => {
            circle();
            line(&[(5.5, 9.2), (7.9, 11.6), (12.5, 6.8)]);
        }
        Glyph::Missing => {
            line(&[(9.0, 2.2), (16.6, 15.4), (1.4, 15.4)]);
            cr.close_path();
            line(&[(9.0, 7.0), (9.0, 10.5)]);
            line(&[(9.0, 13.0), (9.01, 13.0)]);
        }
        Glyph::Running => {
            cr.translate(9.0, 9.0);
            cr.rotate(turn);
            cr.translate(-9.0, -9.0);
            cr.new_sub_path();
            cr.arc(9.0, 9.0, 7.5, 0.0, 1.5 * PI);
        }
        Glyph::Waiting => {
            circle();
            line(&[(9.0, 5.0), (9.0, 9.3), (11.8, 11.0)]);
        }
        Glyph::Hand => {
            circle();
            line(&[(5.5, 9.0), (12.5, 9.0)]);
        }
        Glyph::Skipped => {
            cr.set_dash(&[3.0, 3.0], 0.0);
            circle();
            let _ = cr.stroke();
            cr.set_dash(&[], 0.0);
            line(&[(5.5, 9.0), (12.5, 9.0)]);
        }
        Glyph::Optional => {
            circle();
            line(&[(9.0, 5.6), (9.0, 12.4)]);
            line(&[(5.6, 9.0), (12.4, 9.0)]);
        }
        Glyph::Unavailable => {
            circle();
            line(&[(3.8, 14.2), (14.2, 3.8)]);
        }
        Glyph::Tick => line(&[(2.5, 6.3), (4.8, 8.6), (9.5, 3.7)]),
        Glyph::Chevron => line(&[(2.5, 4.5), (6.0, 8.0), (9.5, 4.5)]),
        Glyph::Minimise => line(&[(3.0, 9.0), (11.0, 9.0)]),
        Glyph::Maximise => {
            let corner = |x: f64, y: f64, from: f64| cr.arc(x, y, 1.0, from, from + FRAC_PI_2);
            cr.new_sub_path();
            corner(10.0, 4.0, -FRAC_PI_2);
            corner(10.0, 10.0, 0.0);
            corner(4.0, 10.0, FRAC_PI_2);
            corner(4.0, 4.0, PI);
            cr.close_path();
        }
        Glyph::Close => {
            line(&[(3.5, 3.5), (10.5, 10.5)]);
            line(&[(10.5, 3.5), (3.5, 10.5)]);
        }
    }
    let _ = cr.stroke();
}

/// The pill of a switch: 42 by 22 with its knob.
pub fn pill(on: bool) -> gtk4::DrawingArea {
    let area = gtk4::DrawingArea::builder()
        .content_width(42)
        .content_height(22)
        .valign(gtk4::Align::Center)
        .can_target(false)
        .accessible_role(gtk4::AccessibleRole::Presentation)
        .build();
    area.set_draw_func(move |_, cr, _, _| {
        let rgb = |hex: u32| {
            let part = |shift: u32| f64::from((hex >> shift) & 0xff) / 255.0;
            cr.set_source_rgb(part(16), part(8), part(0));
        };
        cr.new_sub_path();
        cr.arc(31.0, 11.0, 10.25, -FRAC_PI_2, FRAC_PI_2);
        cr.arc(11.0, 11.0, 10.25, FRAC_PI_2, 3.0 * FRAC_PI_2);
        cr.close_path();
        if on {
            rgb(0xa4d636);
            let _ = cr.fill();
            rgb(0x141a05);
            cr.arc(30.0, 11.0, 6.5, 0.0, 2.0 * PI);
        } else {
            rgb(0x969ca3);
            cr.set_line_width(1.5);
            let _ = cr.stroke();
            rgb(0xb9bec4);
            cr.arc(11.0, 11.0, 6.5, 0.0, 2.0 * PI);
        }
        let _ = cr.fill();
    });
    area
}
