//! Icons drawn with the painter in IDEA's 16px outline style, so no icon font is needed.

use egui::{Color32, Pos2, Rect, Shape, Stroke};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)] // A complete set; a few icons still wait for their place in the UI.
pub enum Icon {
    Commit,
    Log,
    Branch,
    Worktree,
    Console,
    Settings,
    Refresh,
    Push,
    Pull,
    Plus,
    Minus,
    Trash,
    Close,
    Check,
    ChevronDown,
    ChevronRight,
    ChevronUp,
    Search,
    More,
    Stash,
    Tag,
    Remote,
    Merge,
    Rebase,
    CherryPick,
    History,
    Blame,
    Rollback,
    Split,
    Unified,
    File,
    Folder,
    Clone,
    Up,
    Down,
    Warning,
    Error,
    Info,
    Edit,
    Stage,
    Unstage,
    Diff,
    Fetch,
    Copy,
    Repo,
    Star,
    ExternalLink,
    Shelve,
    Patch,
    Submodule,
    Lock,
    Filter,
    ChevronLeft,
    Logo,
}

type P = (f32, f32);

fn quad(p0: P, p1: P, p2: P, n: usize) -> Vec<P> {
    (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let (a, b) = (1.0 - t, t);
            (
                a * a * p0.0 + 2.0 * a * b * p1.0 + b * b * p2.0,
                a * a * p0.1 + 2.0 * a * b * p1.1 + b * b * p2.1,
            )
        })
        .collect()
}

/// Draws `icon` into `rect` (the icon fills a 16x16 box scaled to the rect's shorter side).
pub fn draw(p: &egui::Painter, icon: Icon, rect: Rect, color: Color32) {
    let s = Stroke::new(1.4f32, color);
    let k = rect.width().min(rect.height()) / 16.0;
    let o = rect.center() - egui::vec2(8.0 * k, 8.0 * k);
    let pt = |x: f32, y: f32| Pos2 {
        x: o.x + x * k,
        y: o.y + y * k,
    };
    let line = |a: P, b: P| p.line_segment([pt(a.0, a.1), pt(b.0, b.1)], s);
    let path = |pts: &[P]| {
        p.add(Shape::line(pts.iter().map(|&(x, y)| pt(x, y)).collect(), s));
    };
    let ring = |c: P, r: f32| p.circle_stroke(pt(c.0, c.1), r * k, s);
    let dot = |c: P, r: f32| p.circle_filled(pt(c.0, c.1), r * k, color);
    let box_ = |a: P, b: P| path(&[a, (b.0, a.1), b, (a.0, b.1), a]);
    match icon {
        Icon::Commit => {
            line((8.0, 1.0), (8.0, 4.9));
            line((8.0, 11.1), (8.0, 15.0));
            ring((8.0, 8.0), 2.6);
        }
        Icon::Log => {
            line((4.0, 1.0), (4.0, 15.0));
            line((12.0, 1.0), (12.0, 15.0));
            line((4.0, 8.0), (9.0, 8.0));
            line((9.0, 8.0), (12.0, 11.0));
            ring((4.0, 4.0), 2.0);
            ring((12.0, 12.0), 2.0);
        }
        Icon::Branch => {
            line((4.0, 5.2), (4.0, 10.8));
            path(&[(4.0, 7.0), (10.0, 7.0), (12.0, 9.0)]);
            ring((4.0, 3.0), 2.0);
            ring((4.0, 13.0), 2.0);
            ring((12.0, 11.0), 2.0);
        }
        Icon::Worktree => {
            box_((1.5, 2.0), (6.5, 5.0));
            box_((9.5, 7.0), (14.5, 10.0));
            box_((9.5, 12.0), (14.5, 15.0));
            path(&[(4.0, 5.0), (4.0, 8.5), (9.5, 8.5)]);
            path(&[(4.0, 8.5), (4.0, 13.5), (9.5, 13.5)]);
        }
        Icon::Console => {
            path(&[(3.0, 4.0), (7.0, 8.0), (3.0, 12.0)]);
            line((9.0, 12.0), (13.0, 12.0));
        }
        Icon::Settings => {
            ring((8.0, 8.0), 2.2);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_2 / 2.0 + 0.39;
                let (c, s_) = (a.cos(), a.sin());
                line(
                    (8.0 + 4.4 * c, 8.0 + 4.4 * s_),
                    (8.0 + 6.3 * c, 8.0 + 6.3 * s_),
                );
            }
        }
        Icon::Refresh => {
            let pts: Vec<P> = (0..=24)
                .map(|i| {
                    let a = 0.7 + i as f32 / 24.0 * (std::f32::consts::TAU - 1.3);
                    (8.0 + 5.4 * a.cos(), 8.0 + 5.4 * a.sin())
                })
                .collect();
            path(&pts);
            path(&[(3.6, 11.4), (3.2, 14.6), (6.4, 14.2)]);
        }
        Icon::Push => {
            path(&[(3.0, 8.0), (8.0, 3.0), (13.0, 8.0)]);
            line((8.0, 3.0), (8.0, 14.0));
        }
        Icon::Pull => {
            path(&[(3.0, 8.0), (8.0, 13.0), (13.0, 8.0)]);
            line((8.0, 2.0), (8.0, 13.0));
        }
        Icon::Plus => {
            line((3.0, 8.0), (13.0, 8.0));
            line((8.0, 3.0), (8.0, 13.0));
        }
        Icon::Minus => {
            line((3.0, 8.0), (13.0, 8.0));
        }
        Icon::Close => {
            line((4.0, 4.0), (12.0, 12.0));
            line((4.0, 12.0), (12.0, 4.0));
        }
        Icon::Check => path(&[(3.0, 8.5), (6.5, 12.0), (13.0, 4.5)]),
        Icon::ChevronDown => path(&[(4.0, 6.0), (8.0, 10.0), (12.0, 6.0)]),
        Icon::ChevronRight => path(&[(6.0, 4.0), (10.0, 8.0), (6.0, 12.0)]),
        Icon::ChevronUp => path(&[(4.0, 10.0), (8.0, 6.0), (12.0, 10.0)]),
        Icon::Search => {
            ring((7.0, 7.0), 4.2);
            line((10.2, 10.2), (14.0, 14.0));
        }
        Icon::More => {
            dot((3.0, 8.0), 1.3);
            dot((8.0, 8.0), 1.3);
            dot((13.0, 8.0), 1.3);
        }
        Icon::Stash => {
            box_((3.0, 8.0), (13.0, 14.0));
            box_((2.0, 4.0), (14.0, 8.0));
            line((6.0, 6.0), (10.0, 6.0));
        }
        Icon::Tag => {
            path(&[
                (2.0, 2.0),
                (8.0, 2.0),
                (14.0, 8.0),
                (8.0, 14.0),
                (2.0, 8.0),
                (2.0, 2.0),
            ]);
            dot((5.5, 5.5), 1.1);
        }
        Icon::Remote => {
            ring((8.0, 8.0), 6.0);
            line((2.0, 8.0), (14.0, 8.0));
            let pts: Vec<P> = (0..=20)
                .map(|i| {
                    let t = i as f32 / 20.0 * std::f32::consts::TAU;
                    (8.0 + 2.6 * t.cos(), 8.0 + 6.0 * t.sin())
                })
                .collect();
            path(&pts);
        }
        Icon::Merge => {
            path(&[(4.0, 5.2), (4.0, 8.0), (7.6, 11.4)]);
            path(&[(12.0, 5.2), (12.0, 8.0), (8.4, 11.4)]);
            ring((4.0, 3.0), 2.0);
            ring((12.0, 3.0), 2.0);
            ring((8.0, 13.0), 2.0);
        }
        Icon::Rebase => {
            line((4.0, 1.0), (4.0, 15.0));
            ring((4.0, 4.0), 2.0);
            ring((4.0, 12.0), 2.0);
            line((4.0, 8.0), (12.0, 8.0));
            path(&[(10.0, 6.0), (12.5, 8.0), (10.0, 10.0)]);
        }
        Icon::CherryPick => {
            ring((5.0, 11.5), 2.6);
            ring((11.0, 12.0), 2.2);
            path(&[(5.5, 9.0), (9.0, 3.0)]);
            path(&[(11.0, 9.8), (9.0, 3.0)]);
        }
        Icon::History => {
            ring((8.0, 8.0), 6.0);
            path(&[(8.0, 4.8), (8.0, 8.0), (10.8, 9.8)]);
        }
        Icon::Blame => {
            path(&[
                (2.0, 3.0),
                (14.0, 3.0),
                (14.0, 10.0),
                (8.0, 10.0),
                (4.0, 13.5),
                (5.0, 10.0),
                (2.0, 10.0),
                (2.0, 3.0),
            ]);
            line((4.5, 5.8), (11.5, 5.8));
            line((4.5, 7.8), (9.5, 7.8));
        }
        Icon::Rollback => {
            path(&[(3.0, 3.5), (3.0, 8.0), (7.5, 8.0)]);
            path(&[
                (3.0, 8.0),
                (6.5, 5.0),
                (10.0, 5.0),
                (13.0, 8.0),
                (13.0, 12.0),
            ]);
        }
        Icon::Diff | Icon::Split => {
            box_((2.0, 3.0), (7.0, 13.0));
            box_((9.0, 3.0), (14.0, 13.0));
        }
        Icon::Unified => {
            box_((2.5, 3.0), (13.5, 13.0));
            line((5.5, 6.0), (10.5, 6.0));
            line((5.5, 8.5), (10.5, 8.5));
            line((5.5, 11.0), (8.5, 11.0));
        }
        Icon::File => {
            path(&[
                (4.0, 2.0),
                (9.0, 2.0),
                (12.0, 5.0),
                (12.0, 14.0),
                (4.0, 14.0),
                (4.0, 2.0),
            ]);
            path(&[(9.0, 2.0), (9.0, 5.0), (12.0, 5.0)]);
        }
        Icon::Folder => path(&[
            (2.0, 3.5),
            (6.0, 3.5),
            (7.5, 5.5),
            (14.0, 5.5),
            (14.0, 13.0),
            (2.0, 13.0),
            (2.0, 3.5),
        ]),
        Icon::Clone | Icon::Copy => {
            path(&[
                (5.5, 5.5),
                (5.5, 2.5),
                (13.5, 2.5),
                (13.5, 10.5),
                (10.5, 10.5),
            ]);
            path(&[(3.0, 5.5), (3.0, 13.5), (10.5, 13.5), (10.5, 11.0)]);
        }
        Icon::Up => path(&[(3.0, 10.0), (8.0, 5.0), (13.0, 10.0)]),
        Icon::Down => path(&[(3.0, 6.0), (8.0, 11.0), (13.0, 6.0)]),
        Icon::Warning => {
            path(&[(8.0, 2.0), (14.5, 13.5), (1.5, 13.5), (8.0, 2.0)]);
            line((8.0, 6.5), (8.0, 10.0));
            dot((8.0, 11.9), 0.8);
        }
        Icon::Error => {
            ring((8.0, 8.0), 6.0);
            line((5.2, 5.2), (10.8, 10.8));
            line((5.2, 10.8), (10.8, 5.2));
        }
        Icon::Info => {
            ring((8.0, 8.0), 6.0);
            dot((8.0, 5.0), 0.9);
            line((8.0, 7.6), (8.0, 11.4));
        }
        Icon::Edit => {
            path(&[
                (3.2, 12.8),
                (3.8, 10.2),
                (10.8, 3.2),
                (12.8, 5.2),
                (5.8, 12.2),
                (3.2, 12.8),
            ]);
        }
        Icon::Stage => {
            line((2.0, 4.0), (2.0, 12.0));
            line((7.0, 8.0), (13.0, 8.0));
            path(&[(10.0, 5.0), (7.0, 8.0), (10.0, 11.0)]);
        }
        Icon::Unstage => {
            line((14.0, 4.0), (14.0, 12.0));
            line((3.0, 8.0), (9.0, 8.0));
            path(&[(6.0, 5.0), (9.0, 8.0), (6.0, 11.0)]);
        }
        Icon::Fetch => {
            path(&[(3.0, 7.0), (8.0, 12.0), (13.0, 7.0)]);
            line((8.0, 2.0), (8.0, 12.0));
            line((3.0, 14.0), (13.0, 14.0));
        }
        Icon::Trash => {
            line((2.5, 4.5), (13.5, 4.5));
            path(&[(5.0, 4.5), (5.5, 14.0), (10.5, 14.0), (11.0, 4.5)]);
            path(&[(6.5, 2.5), (9.5, 2.5), (9.5, 4.5), (6.5, 4.5), (6.5, 2.5)]);
            line((7.0, 7.0), (7.3, 11.5));
            line((9.0, 7.0), (8.7, 11.5));
        }
        Icon::Repo => {
            box_((2.5, 2.5), (13.5, 13.5));
            ring((5.8, 6.0), 1.5);
            ring((10.4, 10.0), 1.5);
            path(&[(5.8, 7.5), (5.8, 10.0), (8.9, 10.0)]);
        }
        Icon::Star => {
            let mut pts: Vec<P> = Vec::new();
            for i in 0..10 {
                let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
                let r = if i % 2 == 0 { 6.4 } else { 2.8 };
                pts.push((8.0 + r * a.cos(), 8.6 + r * a.sin()));
            }
            pts.push(pts[0]);
            path(&pts);
        }
        Icon::ExternalLink => {
            path(&[(9.0, 2.5), (13.5, 2.5), (13.5, 7.0)]);
            line((13.0, 3.0), (8.0, 8.0));
            path(&[(12.5, 9.5), (12.5, 13.5), (2.5, 13.5), (2.5, 3.5), (6.5, 3.5)]);
        }
        Icon::Shelve => {
            line((2.0, 4.0), (14.0, 4.0));
            box_((3.5, 6.0), (8.0, 13.5));
            path(&[(9.5, 13.5), (12.3, 6.4), (14.0, 7.0), (11.2, 14.0)]);
        }
        Icon::Patch => {
            path(&[
                (3.5, 1.5),
                (9.5, 1.5),
                (12.5, 4.5),
                (12.5, 14.5),
                (3.5, 14.5),
                (3.5, 1.5),
            ]);
            path(&[(9.5, 1.5), (9.5, 4.5), (12.5, 4.5)]);
            line((5.5, 8.0), (10.5, 8.0));
            line((5.5, 11.0), (10.5, 11.0));
        }
        Icon::Submodule => {
            box_((1.5, 1.5), (10.0, 10.0));
            path(&[(6.0, 10.0), (6.0, 14.5), (14.5, 14.5), (14.5, 6.0), (10.0, 6.0)]);
        }
        Icon::Lock => {
            let mut pts = vec![(4.5, 7.5), (4.5, 4.6)];
            pts.extend(quad((4.5, 4.6), (4.5, 1.6), (8.0, 1.6), 8));
            pts.extend(quad((8.0, 1.6), (11.5, 1.6), (11.5, 4.6), 8));
            pts.push((11.5, 7.5));
            path(&pts);
            box_((3.0, 7.5), (13.0, 14.0));
            dot((8.0, 10.7), 1.0);
        }
        Icon::Filter => path(&[
            (2.0, 3.0),
            (14.0, 3.0),
            (9.5, 8.5),
            (9.5, 13.5),
            (6.5, 12.0),
            (6.5, 8.5),
            (2.0, 3.0),
        ]),
        Icon::ChevronLeft => path(&[(10.0, 3.0), (5.0, 8.0), (10.0, 13.0)]),
        Icon::Logo => {
            p.rect_filled(rect, 5.0 * k, Color32::from_rgb(0x35, 0x74, 0xF0));
            let (white, orange) = (Color32::WHITE, Color32::from_rgb(0xFC, 0x80, 0x1D));
            let thick = Stroke::new(1.25 * k, white);
            let mut main = vec![pt(5.0, 2.75), pt(5.0, 7.25)];
            main.extend(
                quad((5.0, 7.25), (5.0, 8.75), (6.5, 8.75), 6)
                    .into_iter()
                    .map(|(x, y)| pt(x, y)),
            );
            main.extend([pt(9.5, 8.75)]);
            main.extend(
                quad((9.5, 8.75), (11.0, 8.75), (11.0, 10.25), 6)
                    .into_iter()
                    .map(|(x, y)| pt(x, y)),
            );
            main.extend([pt(11.0, 13.25)]);
            p.add(Shape::line(main, thick));
            let mut side = vec![pt(5.0, 7.25)];
            side.extend(
                quad((5.0, 7.25), (5.0, 5.75), (6.5, 5.75), 6)
                    .into_iter()
                    .map(|(x, y)| pt(x, y)),
            );
            side.extend([pt(8.0, 5.75)]);
            side.extend(
                quad((8.0, 5.75), (9.5, 5.75), (9.5, 4.25), 6)
                    .into_iter()
                    .map(|(x, y)| pt(x, y)),
            );
            side.extend([pt(9.5, 2.75)]);
            p.add(Shape::line(side, Stroke::new(1.25 * k, orange)));
            p.circle_filled(pt(11.0, 8.75), 1.4 * k, white);
            p.circle_filled(
                pt(11.0, 8.75),
                0.65 * k,
                Color32::from_rgb(0x1E, 0x4F, 0xBF),
            );
            p.circle_filled(pt(5.0, 2.75), 1.0 * k, white);
            p.circle_filled(pt(9.5, 2.75), 1.0 * k, orange);
        }
    }
}

fn dist_to_segment(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (abx, aby) = (b.0 - a.0, b.1 - a.1);
    let len2 = abx * abx + aby * aby;
    let t = if len2 == 0.0 {
        0.0
    } else {
        (((p.0 - a.0) * abx + (p.1 - a.1) * aby) / len2).clamp(0.0, 1.0)
    };
    ((p.0 - a.0 - t * abx).powi(2) + (p.1 - a.1 - t * aby).powi(2)).sqrt()
}

/// Rasterizes the logo for the window / task bar icon.
pub fn app_icon(size: u32) -> egui::IconData {
    let s = size as f32;
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    let blue = [0x35u8, 0x74, 0xF0];
    let deep = [0x1Eu8, 0x4F, 0xBF];
    let white = [255u8, 255, 255];
    let orange = [0xFCu8, 0x80, 0x1D];
    // Icon space is 16 units wide whatever the pixel size.
    let radius = 0.22 * 16.0;
    for y in 0..size {
        for x in 0..size {
            // Normalized coordinates with the origin at the center, y down.
            let (px, py) = ((x as f32 + 0.5) / s * 16.0, (y as f32 + 0.5) / s * 16.0);
            let (mut color, mut alpha) = (blue, 0u8);
            // Rounded square background.
            let (cx, cy) = (
                px.clamp(radius, 16.0 - radius),
                py.clamp(radius, 16.0 - radius),
            );
            let d = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt();
            if d <= radius - 0.5 {
                alpha = 255;
            } else if d < radius + 0.5 {
                alpha = (255.0 * (radius + 0.5 - d)) as u8;
            }
            let cov = |poly: &[(f32, f32)], half: f32| -> u8 {
                let mut best = f32::MAX;
                for w in poly.windows(2) {
                    best = best.min(dist_to_segment((px, py), w[0], w[1]));
                }
                if best <= half - 0.5 {
                    255
                } else if best < half + 0.5 {
                    (255.0 * (half + 0.5 - best)) as u8
                } else {
                    0
                }
            };
            let main = [(5.0, 2.75), (5.0, 8.75), (11.0, 8.75), (11.0, 13.25)];
            let side = [(5.0, 7.5), (5.0, 5.75), (9.5, 5.75), (9.5, 2.75)];
            let mut blend = |c: [u8; 3], a: u8| {
                if a == 0 {
                    return;
                }
                let t = a as u32 as f32 / 255.0;
                color =
                    std::array::from_fn(|i| (color[i] as f32 * (1.0 - t) + c[i] as f32 * t) as u8);
                alpha = (alpha as f32 + (255.0 - alpha as f32) * t) as u8;
            };
            blend(white, cov(&side, 0.75));
            blend(orange, cov(&side, 0.625));
            blend(white, cov(&main, 0.625));
            blend(white, cov(&[(5.0, 2.75), (5.0, 2.75)], 1.0));
            blend(orange, cov(&[(9.5, 2.75), (9.5, 2.75)], 1.0));
            blend(white, cov(&[(11.0, 8.75), (11.0, 8.75)], 1.4));
            blend(deep, cov(&[(11.0, 8.75), (11.0, 8.75)], 0.65));
            rgba.extend_from_slice(&[color[0], color[1], color[2], alpha]);
        }
    }
    egui::IconData {
        width: size,
        height: size,
        rgba,
    }
}
