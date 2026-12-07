//! Drawing and input for the settings screen and the popup.

pub mod now_playing;
pub mod settings;

use mod_api::client::widgets::{Button, Outcome, WidgetId, Widgets};
use mod_api::{ClientHost, Corner, Corners, DrawContext, Text};
use now_playing::{HEIGHT, Popup, WIDTH, bar_level, disc_frame};
use settings::{ACCENT, GREY, Layout, UiAction, WHITE, colour};

/// Cuts `text` to `width` GUI pixels, ending in `..` when it was longer.
fn fit(draw: &dyn DrawContext, text: &str, width: f32) -> String {
    if draw.text_width(text) <= width {
        return text.to_owned();
    }
    let mut cut = text.to_owned();
    while cut.pop().is_some() {
        let candidate = format!("{cut}..");
        if draw.text_width(&candidate) <= width {
            return candidate;
        }
    }
    String::new()
}

fn buttons(layout: &Layout) -> (Widgets, Vec<(WidgetId, UiAction)>) {
    let mut widgets = Widgets::new();
    let actions = layout
        .controls
        .iter()
        .map(|control| {
            let mut button = Button::new(control.rect, Text::literal(control.label.clone()));
            button.active = control.active;
            (widgets.add_button(button), control.action.clone())
        })
        .collect();
    (widgets, actions)
}

/// The record, spinning while `spin` is the time and still at `None`.
fn disc(draw: &mut dyn DrawContext, rect: [f32; 4], spin: Option<u64>) {
    let frame = spin.map_or(0, disc_frame) as f32;
    let source = [frame * 32.0, 0.0, 32.0, 32.0];
    // Without the picture, a plain square marks its place.
    if !draw.sprite("horizon_soundtrack:gui/disc", source, rect, None) {
        draw.fill(rect, ACCENT);
    }
}

/// Bars dancing in `rect`.
fn equaliser(draw: &mut dyn DrawContext, rect: [f32; 4], now: u64) {
    let [x, y, width, height] = rect;
    let bars = (width / 3.0) as u32;
    for bar in 0..bars {
        let level = (height * bar_level(bar, now)).round();
        let left = x + 3.0 * bar as f32;
        draw.fill([left, y + height - level, 2.0, level], 0xFF5F_D7C0);
    }
}

pub fn draw(draw: &mut dyn DrawContext, host: &dyn ClientHost, layout: &Layout, mouse: [f32; 2]) {
    let now = host.millis();
    let [x, y, width, _] = layout.panel;
    draw.fill_gradient(layout.panel, 0xEC1E_1236, 0xEC0B_0812);
    draw.fill([x, y, width, 1.0], ACCENT);
    for &(rect, argb) in &layout.fills {
        draw.fill(rect, argb);
    }
    disc(draw, layout.logo, None);
    disc(draw, layout.record, layout.equaliser.map(|_| now));
    if let Some(rect) = layout.equaliser {
        equaliser(draw, rect, now);
    }
    for label in &layout.labels {
        let text = fit(draw, &label.text, label.width);
        draw.text(&text, label.at, label.color, true);
    }
    let (mut widgets, _) = buttons(layout);
    if let Err(error) = widgets.draw(draw, host, mouse) {
        log::warn!("horizon_soundtrack: a button was not drawn: {error:?}");
    }
}

/// The action of the button a left click at `at` pressed.
pub fn click(
    host: &dyn ClientHost,
    layout: &Layout,
    at: [f32; 2],
    button: i32,
    modifiers: u32,
) -> Option<UiAction> {
    let (mut widgets, actions) = buttons(layout);
    let Outcome::Pressed(pressed) = widgets.mouse_pressed(host, at, button, modifiers) else {
        return None;
    };
    actions
        .into_iter()
        .find_map(|(id, action)| (id == pressed).then_some(action))
}

/// Draws the popup in the top left, stacked with other overlays.
pub fn draw_popup(draw: &mut dyn DrawContext, corners: &mut Corners, popup: &Popup, now: u64) {
    let Some(progress) = popup.progress(now) else {
        return;
    };
    let (x, y) = corners.place(Corner::TopLeft, WIDTH, HEIGHT);
    let x = x - (WIDTH + x) * (1.0 - progress);
    let tint = colour(popup.collection);
    draw.fill_gradient([x, y, WIDTH, HEIGHT], 0xF028_1848, 0xF00E_0A18);
    draw.fill([x, y, WIDTH, 1.0], ACCENT);
    draw.fill([x, y + HEIGHT - 1.0, WIDTH, 1.0], tint);
    disc(draw, [x + 5.0, y + 5.0, 30.0, 30.0], Some(now));
    let left = x + 40.0;
    draw.text("NOW PLAYING", [left, y + 5.0], ACCENT, true);
    equaliser(draw, [x + WIDTH - 22.0, y + 4.0, 18.0, 9.0], now);
    let title = fit(draw, &popup.title, WIDTH - 45.0);
    draw.text(&title, [left, y + 16.0], WHITE, true);
    let tag = popup.collection.label();
    let tag_width = draw.text_width(tag);
    let artist = fit(draw, &popup.artist, WIDTH - 52.0 - tag_width);
    draw.text(&artist, [left, y + 27.0], GREY, true);
    draw.text(tag, [x + WIDTH - 5.0 - tag_width, y + 27.0], tint, true);
}
