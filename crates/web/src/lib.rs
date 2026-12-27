//! Sunlight room planner: browser front end. See `app` for the state and how changes flow.

mod app;
mod catalogue;
mod demo;
mod editor;
mod file;
mod gesture;
mod gfx;
mod handles;
mod heat;
mod history;
mod input;
mod labels;
mod models;
mod overlay;
mod packs;
mod storage;
mod store;
mod sun;
mod ui;

use app::App;
use std::cell::{Cell, RefCell};
use wasm_bindgen::prelude::*;

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

/// Runs `f` on the app. Never call anything inside `f` that dispatches DOM events (`focus`,
/// `click`, `confirm`, removing a focused element): their handlers would find the app in use.
pub fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|cell| match cell.try_borrow_mut() {
        Ok(mut app) => app.as_mut().map(f),
        Err(_) => {
            web_sys::console::warn_1(&"sunroom: event ignored, the app was busy".into());
            None
        }
    })
}

pub fn window() -> web_sys::Window {
    web_sys::window().expect("runs in a page")
}

/// Milliseconds, the clock `requestAnimationFrame` uses.
pub fn now() -> f64 {
    window().performance().map_or(0.0, |p| p.now())
}

#[wasm_bindgen(start)]
fn start() -> Result<(), JsValue> {
    console_error_panic_hook::set_once();
    let app = App::new().map_err(|e| JsValue::from(js_sys::Error::new(&e)))?;
    APP.with(|cell| *cell.borrow_mut() = Some(app));
    ui::init();
    input::init();
    store::watch();
    schedule_frames();
    Ok(())
}

fn schedule_frames() {
    thread_local! {
        static TICK: RefCell<Option<Closure<dyn FnMut(f64)>>> = const { RefCell::new(None) };
        static STARTED: Cell<bool> = const { Cell::new(false) };
    }
    fn request() {
        TICK.with(|tick| {
            if let Some(f) = tick.borrow().as_ref() {
                let _ = window().request_animation_frame(f.as_ref().unchecked_ref());
            }
        });
    }
    if STARTED.replace(true) {
        return;
    }
    let tick = Closure::new(|time: f64| {
        let reveal = with_app(|app| {
            app.frame(time);
            app.reveal.take()
        });
        // Outside the borrow: scrolling and opening dispatch events.
        if let Some(Some(what)) = reveal {
            ui::reveal(what);
        }
        request();
    });
    TICK.with(|cell| *cell.borrow_mut() = Some(tick));
    request();
}
