//! Short messages over the 3D view. Errors stay until dismissed, the rest fade out.

use crate::{ui, window};
use wasm_bindgen::prelude::*;
use web_sys::{Element, Event};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    Info,
    /// Stays until the next message of any kind replaces it.
    Progress,
    Error,
}

const MOST: u32 = 4;
const FADE_MS: i32 = 200;

fn later(ms: i32, run: impl FnOnce() + 'static) {
    let run = Closure::once_into_js(run);
    let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(run.unchecked_ref(), ms);
}

fn fade(toast: Element) {
    let _ = toast.class_list().add_1("gone");
    later(FADE_MS, move || toast.remove());
}

/// Shows a message; an empty one only ends the progress message.
pub fn show(text: &str, tone: Tone) {
    let Some(stack) = ui::element("toasts") else { return };
    for old in ui::all("#toasts .toast") {
        let same = old.first_element_child().and_then(|e| e.text_content()).as_deref() == Some(text);
        if same || old.class_list().contains("progress") {
            old.remove();
        }
    }
    if text.is_empty() {
        return;
    }
    let Ok(toast) = ui::document().create_element("div") else { return };
    toast.set_class_name(match tone {
        Tone::Info => "toast",
        Tone::Progress => "toast progress",
        Tone::Error => "toast error",
    });
    toast.set_inner_html("<span></span>");
    if let Some(line) = toast.first_element_child() {
        line.set_text_content(Some(text));
    }
    if tone == Tone::Error {
        let _ = toast.set_attribute("role", "alert");
        let close = "<button type=\"button\" aria-label=\"Dismiss\" title=\"Dismiss\">&times;</button>";
        let _ = toast.insert_adjacent_html("beforeend", close);
    }
    let _ = stack.append_child(&toast);
    while stack.child_element_count() > MOST
        && let Some(oldest) = stack.first_element_child()
    {
        oldest.remove();
    }
    if tone == Tone::Info {
        let reading = 3500 + 45 * text.chars().count() as i32;
        later(reading, move || fade(toast));
    }
}

pub fn init() {
    let Some(stack) = ui::element("toasts") else { return };
    ui::listen(&stack, "click", |e: Event| {
        let button = ui::target(&e).and_then(|t| t.closest("button").ok().flatten());
        if let Some(toast) = button.and_then(|b| b.closest(".toast").ok().flatten()) {
            fade(toast);
        }
    });
}
