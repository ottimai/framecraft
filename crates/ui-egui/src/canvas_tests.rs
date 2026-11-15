use egui::{Rect, pos2, vec2};
use framecraft_engine::Session;
use serde_json::json;

use super::*;
use crate::FrameApp;

fn rect(w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(0.0, 0.0), vec2(w, h))
}

#[test]
fn pixel_size_scales_by_the_pixels_per_point() {
    assert_eq!(pixel_size(rect(400.0, 300.0), 1.0, 8192), Some([400, 300]));
    assert_eq!(pixel_size(rect(400.0, 300.0), 2.0, 8192), Some([800, 600]));
    assert_eq!(pixel_size(rect(100.4, 100.6), 1.0, 8192), Some([100, 101]));
}

#[test]
fn pixel_size_stays_inside_the_texture_limits() {
    assert_eq!(pixel_size(rect(5000.0, 10.0), 1.0, 2048), Some([2048, 10]));
    let huge = pixel_size(rect(1.0e9, 1.0e9), 4.0, usize::MAX).unwrap();
    assert_eq!(huge, [MAX_SIDE as usize, MAX_SIDE as usize]);
    // A zero texture limit still leaves one pixel to draw into.
    assert_eq!(pixel_size(rect(10.0, 10.0), 1.0, 0), Some([1, 1]));
}

#[test]
fn pixel_size_refuses_nothing_to_draw() {
    assert_eq!(pixel_size(rect(0.0, 300.0), 1.0, 8192), None);
    assert_eq!(pixel_size(rect(400.0, 0.2), 1.0, 8192), None);
    assert_eq!(pixel_size(rect(400.0, 300.0), f32::NAN, 8192), None);
    assert_eq!(pixel_size(rect(400.0, 300.0), f32::INFINITY, 8192), None);
    assert_eq!(pixel_size(rect(400.0, 300.0), -1.0, 8192), None);
}

#[test]
fn nothing_selected_means_nothing_drawn() {
    let app = FrameApp::new(Session::new());
    assert!(selected_position(&app).is_none());
    assert_eq!(screen_of(&app, kurbo::Point::new(0.0, 0.0)), None);
}

#[test]
fn the_new_item_is_selected_and_placed_on_screen_once_drawn() {
    let ctx = egui::Context::default();
    let mut app = FrameApp::new(Session::new());
    app.run("position.add", json!({"width": 1200, "height": 1400})).unwrap();
    let p = selected_position(&app).unwrap();
    assert_eq!((p.style.width, p.style.height), (1200.0, 1400.0));
    assert_eq!(screen_of(&app, kurbo::Point::new(0.0, 0.0)), None, "not drawn yet");

    let input = egui::RawInput { screen_rect: Some(rect(1440.0, 900.0)), ..Default::default() };
    crate::frame(&ctx, input, |ui| app.ui(ui));
    let canvas = app.ui.canvas_rect.unwrap();
    let top_left = screen_of(&app, kurbo::Point::new(0.0, 0.0)).unwrap();
    let bottom_right = screen_of(&app, kurbo::Point::new(1200.0, 1400.0)).unwrap();
    assert!(canvas.contains(top_left) && canvas.contains(bottom_right), "{top_left:?} {bottom_right:?} in {canvas:?}");
    // The style keeps its proportions on screen.
    let (w, h) = (bottom_right.x - top_left.x, bottom_right.y - top_left.y);
    assert!((w / h - 1200.0 / 1400.0).abs() < 0.01, "{w} × {h}");
}

#[test]
fn a_click_on_a_light_selects_it() {
    let ctx = egui::Context::default();
    let mut app = FrameApp::new(Session::new());
    app.run("position.add", json!({"width": 1200, "height": 1400})).unwrap();
    app.run("style.addMullion", json!({})).unwrap();
    let screen = Some(rect(1440.0, 900.0));
    crate::frame(&ctx, egui::RawInput { screen_rect: screen, ..Default::default() }, |ui| app.ui(ui));
    // The middle of the right-hand light.
    let at = screen_of(&app, kurbo::Point::new(900.0, 700.0)).unwrap();
    let press = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    for events in [vec![egui::Event::PointerMoved(at), press(true)], vec![press(false)], vec![]] {
        crate::frame(&ctx, egui::RawInput { screen_rect: screen, events, ..Default::default() }, |ui| app.ui(ui));
    }
    let cell = app.session.ds().unwrap().selection.cell.to_string();
    assert_eq!(cell, "1", "the right-hand light, not the whole style");
}
