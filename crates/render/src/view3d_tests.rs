use super::{Camera, Look, Projection, render, stl};
use crate::Color;
use crate::model3d::{Model, Part, Tri};

/// A square `side` mm across at depth `z`, centred on the origin, in `color`.
fn square(side: f32, z: f32, color: Color, part: Part) -> [Tri; 2] {
    let h = side / 2.0;
    let (a, b, c, d) = ([-h, -h, z], [h, -h, z], [h, h, z], [-h, h, z]);
    [Tri { p: [a, b, c], color, part }, Tri { p: [a, c, d], color, part }]
}

fn scene(tris: Vec<Tri>) -> Model {
    let mut m = Model { tris, ..Model::default() };
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for t in &m.tris {
        for v in &t.p {
            for k in 0..3 {
                lo[k] = lo[k].min(f64::from(v[k]));
                hi[k] = hi[k].max(f64::from(v[k]));
            }
        }
    }
    (m.min, m.max) = (lo, hi);
    m
}

const RED: Color = Color::rgb(220, 30, 30);
const BLUE: Color = Color::rgb(30, 30, 220);

fn pixel(p: &tiny_skia::Pixmap, x: u32, y: u32) -> [u8; 3] {
    let c = p.pixel(x, y).unwrap();
    [c.red(), c.green(), c.blue()]
}

fn plain() -> Look {
    Look { outlines: false, ..Look::default() }
}

#[test]
fn the_nearer_face_hides_the_farther_from_either_side() {
    // A small red square 20 mm inside a large blue one.
    let m = scene([square(400.0, 0.0, BLUE, Part::Profile), square(100.0, 20.0, RED, Part::Profile)].concat());
    let inside = render(&m, Camera::INSIDE, 200, 200, &plain()).unwrap();
    let c = pixel(&inside, 100, 100);
    assert!(c[0] > 100 && c[2] < 60, "{c:?}");
    let outside = render(&m, Camera::OUTSIDE, 200, 200, &plain()).unwrap();
    let c = pixel(&outside, 100, 100);
    assert!(c[2] > 100 && c[0] < 60, "{c:?}");
    // Past the blue square: the sky.
    let sky = pixel(&inside, 2, 2);
    assert!(sky.iter().all(|&v| v > 200), "{sky:?}");
}

#[test]
fn glass_tints_what_is_behind_it_and_can_be_left_out() {
    let glass = Color::rgb(100, 180, 255).with_alpha(128);
    let m = scene([square(400.0, 0.0, RED, Part::Profile), square(300.0, 30.0, glass, Part::Glass)].concat());
    let tinted = pixel(&render(&m, Camera::INSIDE, 100, 100, &plain()).unwrap(), 50, 50);
    let bare = pixel(&render(&m, Camera::INSIDE, 100, 100, &Look { glass: false, ..plain() }).unwrap(), 50, 50);
    assert!(tinted[2] > bare[2] + 40 && tinted[0] < bare[0], "{tinted:?} {bare:?}");
    // Glass behind an opaque face is hidden by it.
    let m = scene([square(300.0, 0.0, glass, Part::Glass), square(400.0, 30.0, RED, Part::Profile)].concat());
    let c = pixel(&render(&m, Camera::INSIDE, 100, 100, &plain()).unwrap(), 50, 50);
    assert_eq!(c, bare);
}

#[test]
fn a_face_is_outlined_against_the_sky_but_not_inside() {
    let m = scene(square(400.0, 0.0, Color::rgb(200, 200, 200), Part::Profile).to_vec());
    let look = Look::default();
    let pic = render(&m, Camera::INSIDE, 200, 200, &look).unwrap();
    let proj = Projection::new(&m, Camera::INSIDE, 200, 200);
    let edge = proj.see([200.0, 0.0, 0.0]).unwrap();
    let (ex, ey) = (edge.x.floor() as u32, edge.y as u32);
    let middle = pixel(&pic, 100, 100);
    // The column at the square's right edge is darker than its middle; next to the middle not.
    let at_edge = (ex.saturating_sub(1)..=ex + 1).map(|x| pixel(&pic, x, ey)[0]).min().unwrap();
    assert!(at_edge < middle[0] - 40, "{at_edge} {middle:?}");
    assert_eq!(pixel(&pic, 101, 100), middle);
    // Slanted, the face is still one shade with no outline across it.
    let slant = render(&m, Camera { yaw: 60.0, pitch: 30.0, ..Camera::INSIDE }, 200, 200, &look).unwrap();
    let row: Vec<u8> = (90..=110).map(|x| pixel(&slant, x, 100)[0]).collect();
    assert!(row.iter().all(|&v| v == row[0]), "{row:?}");
}

#[test]
fn the_camera_fits_the_model_and_zooms_and_pans() {
    let m = scene(square(400.0, 0.0, RED, Part::Profile).to_vec());
    let fit = Projection::new(&m, Camera::INSIDE, 200, 200);
    let corner = fit.see([200.0, 200.0, 0.0]).unwrap();
    // The model's sphere fits the view: the square's corner well inside it.
    assert!(corner.x > 150.0 && corner.x < 200.0 && corner.y > 0.0 && corner.y < 50.0, "{corner:?}");
    let near = Projection::new(&m, Camera { zoom: 2.0, ..Camera::INSIDE }, 200, 200).see([200.0, 200.0, 0.0]).unwrap();
    assert!((near.x - 100.0 - 2.0 * (corner.x - 100.0)).abs() < 0.01);
    let moved = Projection::new(&m, Camera { pan: [0.25, -0.1], ..Camera::INSIDE }, 200, 200).see([0.0, 0.0, 0.0]).unwrap();
    assert!((moved.x - 150.0).abs() < 0.01 && (moved.y - 80.0).abs() < 0.01, "{moved:?}");
}

#[test]
fn junk_cameras_and_sizes_never_panic() {
    let m = scene(square(400.0, 0.0, RED, Part::Profile).to_vec());
    for cam in [
        Camera { yaw: f64::NAN, pitch: f64::INFINITY, zoom: f64::NEG_INFINITY, pan: [f64::NAN, 1e300] },
        Camera { yaw: 1e300, pitch: -1e300, zoom: 0.0, pan: [-1e9, 1e9] },
        Camera { yaw: -720.5, pitch: 90.0, zoom: 1e-300, pan: [0.0, 0.0] },
    ] {
        let c = cam.clamped();
        assert!(c.yaw.is_finite() && c.yaw > -180.0 && c.yaw <= 180.0 && c.pitch.abs() <= 89.0 && c.zoom >= 0.2, "{c:?}");
        render(&m, cam, 64, 48, &Look { samples: 9, ..Look::default() }).unwrap();
    }
    assert!(render(&m, Camera::default(), 0, 10, &Look::default()).is_err());
    assert!(render(&m, Camera::default(), 20_000, 10, &Look::default()).is_err());
    // An empty model draws the sky.
    render(&Model::default(), Camera::default(), 10, 10, &Look::default()).unwrap();
}

#[test]
fn supersampling_smooths_an_edge() {
    let m = scene(square(400.0, 0.0, Color::rgb(0, 0, 0), Part::Profile).to_vec());
    let cam = Camera { yaw: 0.0, pitch: 0.0, zoom: 1.0, pan: [0.0013, 0.0] };
    let one = render(&m, cam, 100, 100, &Look { samples: 1, ..plain() }).unwrap();
    let four = render(&m, cam, 100, 100, &Look { samples: 4, ..plain() }).unwrap();
    let shades = |p: &tiny_skia::Pixmap| (0..100).map(|x| pixel(p, x, 50)[0]).collect::<std::collections::BTreeSet<_>>().len();
    assert!(shades(&four) > shades(&one), "{} {}", shades(&four), shades(&one));
}

#[test]
fn an_stl_file_holds_every_triangle_with_the_glass_or_without() {
    let glass = Color::rgb(100, 180, 255).with_alpha(128);
    let m = scene([square(400.0, 0.0, RED, Part::Profile), square(300.0, 30.0, glass, Part::Glass)].concat());
    let all = stl(&m, true);
    assert_eq!(all.len(), 84 + 4 * 50);
    assert_eq!(u32::from_le_bytes(all[80..84].try_into().unwrap()), 4);
    assert!(all.starts_with(b"FrameCraft"));
    let bare = stl(&m, false);
    assert_eq!(u32::from_le_bytes(bare[80..84].try_into().unwrap()), 2);
    // The first triangle: its normal along the wall's depth (STL y), its corners z up.
    let f = |i: usize| f32::from_le_bytes(all[84 + i * 4..88 + i * 4].try_into().unwrap());
    assert_eq!((f(0), f(1).abs(), f(2)), (0.0, 1.0, 0.0));
    assert_eq!((f(3), f(4), f(5)), (-200.0, 0.0, -200.0));
}
