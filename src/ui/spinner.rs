//! The braille spinner OpenCode shows in its tab title while it works, reused
//! everywhere Omatunes has to admit that something is taking a moment. One
//! cadence means "working"; a download adds a down arrow so it never reads as
//! the same event as a search or a track being prepared.

use crate::ui::icons;
use crate::ui::theme;
use crate::ui::txt::text;

pub const FRAMES: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

/// Frame for a tick counter. Frames advance on every app-wide spinner tick.
pub fn braille(frame: usize) -> &'static str {
    FRAMES[frame % FRAMES.len()]
}

/// Downloading shares the braille cadence but trails a down arrow, so "busy"
/// and "fetching this file" are different shapes at a glance.
pub fn download_frame(frame: usize) -> String {
    format!("{}↓", braille(frame))
}

/// Generic busy spinner, in the theme accent.
pub fn icon<'a>(frame: usize, size: f32) -> iced::widget::Text<'a> {
    text(braille(frame))
        .size(size)
        .font(icons::UI_FONT_BOLD)
        .color(theme::accent())
}

/// Download spinner: braille plus arrow, in the download colour.
pub fn download_icon<'a>(frame: usize, size: f32) -> iced::widget::Text<'a> {
    text(download_frame(frame))
        .size(size)
        .font(icons::UI_FONT_BOLD)
        .color(theme::green())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_cycle_and_downloads_are_visually_marked() {
        assert_eq!(braille(0), "⠋");
        assert_eq!(braille(3), "⠸");
        // The cadence wraps instead of indexing out of bounds.
        assert_eq!(braille(FRAMES.len()), "⠋");
        assert_eq!(braille(FRAMES.len() * 3 + 2), "⠹");
        // A download must never render as the plain busy spinner.
        assert_eq!(download_frame(0), "⠋↓");
        assert_ne!(download_frame(0), braille(0));
    }
}
