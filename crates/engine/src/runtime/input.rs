//! Input: the mouse and typed characters, with optional injected ones (used for automated play-throughs),
//! beside the keyboard: its keys, actions ([`Act`]) and bindings are [`crate::keys`], which the runtime
//! asks for here too (`input::act_pressed(Act::Confirm)`). Gameplay and menus ask for named actions, which the
//! player's keys drive; text fields read raw keys and typed characters. The game is played with mouse
//! and keyboard only.

use std::cell::RefCell;

use gfx::prelude::{is_mouse_button_down, is_mouse_button_pressed, is_mouse_button_released, mouse_position, MouseButton, Vec2};

use crate::keys;
pub use crate::keys::*;

/// Injected mouse state for one frame.
#[derive(Clone, Debug, Default)]
pub struct MouseInject {
    pub pos: Vec2,
    pub pressed: Vec<MouseButton>,
    pub down: Vec<MouseButton>,
    pub released: Vec<MouseButton>,
    /// Mouse wheel (vertical) this frame.
    pub wheel: f32,
}

#[derive(Default)]
struct Injected {
    mouse: Option<MouseInject>,
    /// Typed characters waiting to be read.
    chars: std::collections::VecDeque<char>,
}

thread_local! {
    static INJECTED: RefCell<Injected> = RefCell::new(Injected::default());
}

/// Injects the mouse state for this frame; `None` returns to the real mouse.
pub fn inject_mouse(m: Option<MouseInject>) {
    INJECTED.with(|i| i.borrow_mut().mouse = m);
}

/// Mouse position in screen pixels.
pub fn mouse_pos() -> Vec2 {
    INJECTED.with(|i| i.borrow().mouse.as_ref().map(|m| m.pos)).unwrap_or_else(|| Vec2::from(mouse_position()))
}

fn injected(b: MouseButton, f: fn(&MouseInject) -> &Vec<MouseButton>) -> Option<bool> {
    INJECTED.with(|i| i.borrow().mouse.as_ref().map(|m| f(m).contains(&b)))
}

pub fn mouse_pressed(b: MouseButton) -> bool {
    !keys::hushed() && injected(b, |m| &m.pressed).unwrap_or_else(|| is_mouse_button_pressed(b))
}

pub fn mouse_down(b: MouseButton) -> bool {
    injected(b, |m| &m.down).unwrap_or_else(|| is_mouse_button_down(b))
}

pub fn mouse_released(b: MouseButton) -> bool {
    !keys::hushed() && injected(b, |m| &m.released).unwrap_or_else(|| is_mouse_button_released(b))
}

/// Vertical mouse wheel movement this frame (positive = up).
pub fn wheel() -> f32 {
    if keys::hushed() {
        return 0.0;
    }
    INJECTED.with(|i| i.borrow().mouse.as_ref().map(|m| m.wheel)).unwrap_or_else(|| gfx::input::mouse_wheel().1)
}

/// Queues typed text (for automated play-throughs).
pub fn inject_text(text: &str) {
    INJECTED.with(|i| i.borrow_mut().chars.extend(text.chars()));
}

/// Next typed character (injected text first, then the keyboard).
pub fn next_char() -> Option<char> {
    INJECTED.with(|i| i.borrow_mut().chars.pop_front()).or_else(gfx::input::get_char_pressed)
}
