//! The dock under the 3D view: time of day, day of year and what the sun does. During playback
//! this runs every frame, so elements are only touched when their value changed.

use crate::app::{App, Play};
use crate::{sun, ui};
use std::cell::RefCell;
use std::fmt::Write;
use sunroom_scene::Scene;
use sunroom_solar::{DayKind, day_events, days_in_year, month_day, sun_position};

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
/// Last value of the time slider; the scale is drawn to the slider's range.
const LAST_MINUTE: f64 = 1439.0;
/// Elevation of the sun's centre at sunrise, and at the end of civil twilight.
const HORIZON: f64 = -0.833;
const TWILIGHT: f64 = -6.0;

thread_local! {
    /// What the time scale, the day scale and its months were last drawn for.
    static DRAWN: RefCell<[String; 3]> = RefCell::default();
}

/// Whether `key` differs from what scale `i` was drawn for; it is remembered.
fn outdated(i: usize, key: String) -> bool {
    DRAWN.with_borrow_mut(|drawn| {
        let new = drawn[i] != key;
        drawn[i] = key;
        new
    })
}

fn percent(minutes: f64) -> f64 {
    (minutes / LAST_MINUTE * 100.0).min(100.0)
}

/// Night, twilight and daylight of the day, as a CSS background with hard edges.
fn day_bands(scene: &Scene) -> String {
    let (l, t) = (&scene.location, &scene.time);
    let elevation = |minutes: f64| {
        sun_position(l.lat_deg, l.lon_deg, t.year, t.day_of_year, minutes, l.utc_offset_hours).elevation_deg
    };
    let color = |e: f64| match e {
        e if e > HORIZON => "var(--sun)",
        e if e > TWILIGHT => "var(--dusk)",
        _ => "var(--night)",
    };
    const STEP: f64 = 10.0;
    let mut from = (0.0, elevation(0.0));
    let mut css = format!("linear-gradient(to right, {} 0", color(from.1));
    for i in 1..=(1440.0 / STEP) as u32 {
        let to = (f64::from(i) * STEP, elevation(f64::from(i) * STEP));
        let mut edges: Vec<f64> = [HORIZON, TWILIGHT]
            .into_iter()
            .filter(|&edge| (from.1 > edge) != (to.1 > edge))
            .map(|edge| (edge - from.1) / (to.1 - from.1))
            .collect();
        edges.sort_by(f64::total_cmp);
        for k in edges {
            let at = percent(from.0 + k * STEP);
            let slope = (to.1 - from.1) * 1e-6;
            let level = from.1 + (to.1 - from.1) * k;
            let _ = write!(css, " {at:.2}%, {} {at:.2}%", color(level + slope));
        }
        from = to;
    }
    css + " 100%)"
}

/// Daylight hours of each week as the outline of the filled part of the day scale.
fn year_curve(scene: &Scene) -> String {
    let (l, year) = (&scene.location, scene.time.year);
    let last = days_in_year(year);
    let mut css = String::from("polygon(0 100%");
    for day in (1..=last).step_by(7).chain([last]) {
        let hours = day_events(l.lat_deg, l.lon_deg, year, day, l.utc_offset_hours).day_length_hours;
        let x = f64::from(day - 1) / f64::from(last - 1) * 100.0;
        let _ = write!(css, ", {x:.2}% {:.1}%", 100.0 - hours / 24.0 * 100.0);
    }
    css + ", 100% 100%)"
}

fn hour_ticks() -> String {
    let mut html = String::new();
    for hour in 0..=24 {
        let at = percent(f64::from(hour) * 60.0);
        let class = if hour % 3 == 0 { " class=\"long\"" } else { "" };
        let _ = write!(html, "<i{class} style=\"left:{at:.3}%\"></i>");
        if hour % 3 == 0 {
            let _ = write!(html, "<span style=\"left:{at:.3}%\">{hour:02}</span>");
        }
    }
    html
}

fn month_ticks(year: i32) -> String {
    let last = days_in_year(year);
    let starts = (1..=last).filter(|&day| month_day(year, day).1 == 1).chain([last]).collect::<Vec<_>>();
    let at = |day: u32| f64::from(day - 1) / f64::from(last - 1) * 100.0;
    let mut html = String::new();
    for (pair, name) in starts.windows(2).zip(MONTHS) {
        let (from, to) = (at(pair[0]), at(pair[1]));
        let _ = write!(html, "<i style=\"left:{from:.3}%\"></i><span style=\"left:{:.3}%\">{name}</span>", (from + to) / 2.0);
    }
    html + "<i style=\"left:100%\"></i>"
}

/// Puts the name of an event at its time; near an end of the scale it hangs to the other side.
fn mark(id: &str, minutes: Option<f64>, before: bool) {
    ui::show(id, minutes.is_some());
    let (Some(minutes), Some(e)) = (minutes, ui::element(id)) else { return };
    let at = percent(minutes.rem_euclid(1440.0));
    let before = if before { at > 12.0 } else { at > 88.0 };
    let _ = e.class_list().toggle_with_force("before", before);
    ui::set_style(id, "left", &format!("{at:.2}%"));
}

fn draw_scales(scene: &Scene) {
    let (l, t) = (&scene.location, &scene.time);
    let place = format!("{} {} {} {}", l.lat_deg, l.lon_deg, l.utc_offset_hours, t.year);
    if outdated(0, format!("{place} {}", t.day_of_year)) {
        ui::set_style("time-track", "background", &day_bands(scene));
        let events = day_events(l.lat_deg, l.lon_deg, t.year, t.day_of_year, l.utc_offset_hours);
        mark("mark-rise", events.sunrise_min, true);
        mark("mark-set", events.sunset_min, false);
        // On a very short day there is no room for its name.
        let noon = Some(events.solar_noon_min).filter(|_| events.kind != DayKind::PolarNight);
        mark("mark-noon", noon.filter(|_| events.kind == DayKind::PolarDay || events.day_length_hours > 4.0), false);
        let event = |minutes: Option<f64>| match (events.kind, minutes) {
            (DayKind::PolarDay, _) => "up all day".to_string(),
            (DayKind::PolarNight, _) => "down all day".to_string(),
            (_, minutes) => minutes.map_or(String::new(), sun::clock),
        };
        ui::set_text("sunrise", &event(events.sunrise_min));
        ui::set_text("sunset", &event(events.sunset_min));
        ui::set_text("noon", &sun::clock(events.solar_noon_min));
    }
    if outdated(1, place) {
        ui::set_style("day-curve", "clip-path", &year_curve(scene));
    }
    if outdated(2, t.year.to_string()) {
        if let Some(e) = ui::element("month-ticks") {
            e.set_inner_html(&month_ticks(t.year));
        }
        if let Some(day) = ui::element("day") {
            let _ = day.set_attribute("max", &days_in_year(t.year).to_string());
        }
    }
}

pub fn refresh(app: &App) {
    let time = &app.scene.time;
    // First: the length of the year limits the day slider.
    draw_scales(&app.scene);
    for (id, value) in [("time", time.minutes.floor()), ("day", time.day_of_year.into())] {
        if let Some(e) = ui::element(id) {
            ui::write(&e, &value.to_string());
        }
    }
    let clock = sun::clock(time.minutes);
    let (month, day) = month_day(time.year, time.day_of_year);
    let date = format!("{day} {}", MONTHS[month as usize - 1]);
    for (id, slider, text) in [("time-label", "time", &clock), ("day-label", "day", &date)] {
        ui::set_text(id, text);
        if let Some(e) = ui::element(slider) {
            ui::set_attr(&e, "aria-valuetext", text);
        }
    }
    ui::set_text("sun-elevation", &format!("{:.1}\u{b0}", app.sun.elevation_deg));
    ui::set_text("sun-direction", &app.sun.direction());
    for (id, play, idle) in [("play-day", Play::Day, "Play day"), ("play-year", Play::Year, "Play year")] {
        let on = app.play == Some(play);
        if let Some(e) = ui::element(id) {
            ui::set_attr(&e, "aria-pressed", if on { "true" } else { "false" });
        }
        ui::set_text(id, if on { "Stop" } else { idle });
    }
    let manual = app.scene.settings.manual_sun.is_some();
    ui::show("sun-reset", manual);
    if let Some(dock) = ui::element("dock") {
        ui::set_class(&dock, "manual", manual);
    }
}

pub fn init() {
    if let Some(e) = ui::element("hour-ticks") {
        e.set_inner_html(&hour_ticks());
    }
}
