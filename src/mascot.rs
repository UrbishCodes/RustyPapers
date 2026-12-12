//! Rusty: a procedural crab pet for the PDF viewer.
//! No sprites, textures or assets. Everything is painted per frame with egui.
//!
//! Wiring:
//!     let mut mascot = Mascot::new(session.pets, now);   // launch greeting: Excited 2s
//!     mascot.enabled = settings.show_mascot;
//!     mascot.show(ctx);                                  // once per frame, after main panels
//!     session.pets = mascot.pets;                        // persist on save
//!
//! Hooks (see `integration_notes` at the bottom for call sites):
//!     mascot.notify(Event::Scroll(dy), now);

use egui::{
    pos2, vec2, Align2, Area, Color32, FontId, Order, Painter, Pos2, Rect, Sense, Shape, Stroke,
    Vec2,
};
use std::f32::consts::PI;
use std::time::Duration;

// Palette (identical to the app icon)
const BODY: Color32 = Color32::from_rgb(0xF4, 0x51, 0x1E);
const DARK: Color32 = Color32::from_rgb(0xD8, 0x43, 0x15);
const INK: Color32 = Color32::from_rgb(0x2E, 0x1A, 0x0F);
const RED: Color32 = Color32::from_rgb(0xE5, 0x39, 0x35);
const ORANGE: Color32 = Color32::from_rgb(0xFB, 0x8C, 0x00);

/// Click rect. Only this area is interactive; everything else is untouched.
const SIZE: Vec2 = Vec2::new(92.0, 96.0);
/// Offset from the screen's bottom-right corner to the top-left of the rect.
const AREA_OFFSET: Vec2 = Vec2::new(-104.0, -128.0);
const SLEEP_AFTER: f64 = 45.0;
/// Resting gap of the claw that grips the PDF page.
const REST_GAP: f32 = 0.4;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mood {
    Idle,
    Reading,
    Searching,
    Found,
    NotFound,
    Snip,
    Excited,
    Dizzy,
    Sleepy,
    Asleep,
    Happy,
}

#[derive(Clone, Copy, Debug)]
pub enum Event {
    SearchStart,
    /// `true` when the search returned at least one hit.
    SearchDone(bool),
    /// Signed scroll delta. Sign gives direction.
    Scroll(f32),
    /// Zoom factor. `8.0` means 800%.
    Zoom(f32),
    Highlight,
    TabChange,
    ThemeDark,
    /// Process exit code. `0` triggers Excited.
    OcrDone(i32),
    Error,
    /// Any key or click. Wakes Asleep, resets the idle timer.
    Input,
}

struct Heart {
    pos: Pos2,
    born: f64,
}

pub struct Mascot {
    pub enabled: bool,
    pub pets: u32,
    mood: Mood,
    /// When the current timed mood expires.
    until: f64,
    /// When the current mood started. Drives transitions.
    since: f64,
    last_input: f64,
    last_scroll: f64,
    scroll_dir: f32,
    blink_at: f64,
    blink_next: f64,
    hearts: Vec<Heart>,
}

impl Mascot {
    /// Starts in Excited for 2s (pairs with the "Restored N tabs" toast).
    pub fn new(pets: u32, now: f64) -> Self {
        let mut m = Self {
            enabled: true,
            pets,
            mood: Mood::Idle,
            until: now,
            since: now,
            last_input: now,
            last_scroll: f64::NEG_INFINITY,
            scroll_dir: 0.0,
            blink_at: f64::NEG_INFINITY,
            blink_next: now + 3.0,
            hearts: Vec::new(),
        };
        m.set(Mood::Excited, now, 2.0);
        m
    }

    pub fn mood(&self) -> Mood {
        self.mood
    }

    fn set(&mut self, mood: Mood, t: f64, dur: f64) {
        self.mood = mood;
        self.since = t;
        self.until = t + dur;
    }

    pub fn notify(&mut self, ev: Event, t: f64) {
        self.last_input = t;

        // Wake-on-input: only Input clears Asleep. Other events are ignored while asleep.
        if matches!(ev, Event::Input) {
            if self.mood == Mood::Asleep {
                self.set(Mood::Idle, t, 0.0);
            }
            return;
        }
        if self.mood == Mood::Asleep {
            return;
        }

        match ev {
            Event::SearchStart => self.set(Mood::Searching, t, 3.0),
            Event::SearchDone(found) => {
                if found {
                    self.set(Mood::Found, t, 2.0);
                } else {
                    self.set(Mood::NotFound, t, 2.5);
                }
            }
            Event::Scroll(dy) => {
                if dy != 0.0 && matches!(self.mood, Mood::Idle | Mood::Reading) {
                    self.mood = Mood::Reading;
                    self.scroll_dir = dy.signum();
                    self.last_scroll = t;
                    self.since = t;
                }
            }
            Event::Zoom(z) => {
                if z > 8.0 {
                    self.set(Mood::Dizzy, t, 2.25);
                }
            }
            Event::Highlight => self.set(Mood::Snip, t, 0.7),
            Event::TabChange => self.set(Mood::Excited, t, 1.6),
            Event::ThemeDark => self.set(Mood::Sleepy, t, 2.0),
            Event::OcrDone(code) => {
                if code == 0 {
                    self.set(Mood::Excited, t, 1.6);
                }
            }
            Event::Error => self.set(Mood::Dizzy, t, 2.5),
            Event::Input => {}
        }
    }

    /// Click on Rusty: counts a pet, shows Happy, spawns a heart at the click point.
    pub fn pet(&mut self, t: f64, at: Pos2) {
        self.pets += 1;
        self.set(Mood::Happy, t, 1.5);
        self.hearts.push(Heart { pos: at, born: t });
    }

    fn tick(&mut self, t: f64) {
        if self.mood != Mood::Asleep && t - self.last_input >= SLEEP_AFTER {
            self.mood = Mood::Asleep;
        }
        match self.mood {
            Mood::Asleep => {}
            Mood::Reading => {
                if t - self.last_scroll > 1.2 {
                    self.mood = Mood::Idle;
                }
            }
            _ => {
                if t >= self.until {
                    self.mood = Mood::Idle;
                }
            }
        }
        // Blink scheduler: pseudo-random 3-5s, suppressed while asleep.
        if self.mood != Mood::Asleep && t >= self.blink_next {
            self.blink_at = t;
            self.blink_next = t + 3.0 + (t * 7.0).fract() * 2.0;
        }
    }

    /// Call once per frame. Draws Rusty in a foreground Area and handles clicks.
    pub fn show(&mut self, ctx: &egui::Context) {
        if !self.enabled {
            return;
        }
        let t = ctx.input(|i| i.time);

        // Any click or key counts as activity.
        let active = ctx.input(|i| {
            i.pointer.any_click()
                || i.events
                    .iter()
                    .any(|e| matches!(e, egui::Event::Key { pressed: true, .. }))
        });
        if active {
            self.notify(Event::Input, t);
        }

        self.tick(t);
        self.hearts.retain(|h| t - h.born < 1.2);
        ctx.request_repaint_after(Duration::from_millis(50));

        let pos = ctx.content_rect().right_bottom() + AREA_OFFSET;
        let pointer = ctx.pointer_hover_pos();
        let this: &Mascot = self;

        let resp = Area::new(egui::Id::unique("rusty_mascot"))
            .fixed_pos(pos)
            .order(Order::Foreground)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(SIZE, Sense::click());
                let painter = ui.ctx().layer_painter(ui.layer_id());
                this.draw(&painter, rect, t, pointer);
                resp
            })
            .inner
            .on_hover_text("Rusty — click to pet");

        if resp.clicked() {
            let at = resp.interact_pointer_pos().unwrap_or(resp.rect.center());
            self.pet(t, at);
        }
    }

    fn draw(&self, p: &Painter, rect: Rect, t: f64, pointer: Option<Pos2>) {
        let ts = t as f32;
        let o = rect.min;
        let m = self.mood;
        let asleep = m == Mood::Asleep;
        let bouncy = matches!(m, Mood::Found | Mood::Excited | Mood::Happy);

        // Ground shadow: fixed, never bobs.
        p.add(Shape::ellipse_filled(
            o + vec2(46.0, 90.0),
            vec2(15.0, 2.5),
            Color32::from_black_alpha(40),
        ));

        // Body motion
        let mut dy = if asleep {
            1.5 * (ts * 0.8).sin()
        } else {
            2.5 * (ts * 1.6).sin()
        };
        if bouncy {
            dy -= 7.0 * (ts * 9.0).sin().abs();
        }
        let sway = if m == Mood::Dizzy {
            2.4 * (ts * 11.0).sin()
        } else {
            0.0
        };
        let squash = if asleep {
            1.0
        } else {
            1.0 + 0.02 * (ts * 1.6).sin()
        };
        let c = o + vec2(46.0, 50.0) + vec2(sway, dy);
        let rx = 38.0;
        let ry = 30.0 * squash;

        // Shell: sawtooth crest + cel shade + outline
        let shell = shell_points(c, rx, ry);
        fan(p, c, &shell, DARK);
        p.add(Shape::convex_polygon(
            ellipse_pts(c + vec2(0.0, -3.0), rx * 0.92, ry * 0.78, 28),
            BODY,
            Stroke::NONE,
        ));
        p.add(Shape::closed_line(shell, Stroke::new(3.0, INK)));

        // Sparkle ticks (Found / Excited)
        if matches!(m, Mood::Found | Mood::Excited) {
            let pulse = 1.0 + 0.25 * (ts * 9.0).sin();
            tick(p, c + vec2(-40.0, -40.0), -2.4, 6.0 * pulse);
            tick(p, c + vec2(-28.0, -54.0), -2.0, 5.0 * pulse);
        }

        // Pupils: look toward pointer, plus mood-driven offsets
        let look = pointer
            .map(|pp| {
                let d = pp - c;
                d / d.length().max(1.0) * 2.0
            })
            .unwrap_or(Vec2::ZERO);
        let mut pupil_dx = look.x;
        if m == Mood::Searching {
            pupil_dx += 3.5 * (ts * 6.0).sin();
        }
        if m == Mood::Reading {
            pupil_dx += 3.0 * self.scroll_dir;
        }
        let pupil = vec2(pupil_dx.clamp(-4.0, 4.0), look.y.clamp(-3.0, 3.0));

        // Eyes
        let blinking = !asleep && t - self.blink_at < 0.12;
        for ex in [c.x - 14.0, c.x + 14.0] {
            let e = pos2(ex, c.y - 6.0);
            if asleep || blinking {
                p.add(Shape::line_segment(
                    [e - vec2(5.0, 0.0), e + vec2(5.0, 0.0)],
                    Stroke::new(2.5, INK),
                ));
            } else if m == Mood::Dizzy {
                p.add(Shape::circle_stroke(e, 5.0, Stroke::new(2.0, INK)));
                p.add(Shape::line_segment(
                    [e - vec2(3.5, 3.5), e + vec2(3.5, 3.5)],
                    Stroke::new(2.0, INK),
                ));
            } else {
                let k = ((t - self.since) / 0.4).clamp(0.0, 1.0) as f32;
                let ry_eye = if m == Mood::Sleepy {
                    7.5 - 3.5 * k
                } else {
                    7.5
                };
                let pp = e + pupil;
                p.add(Shape::ellipse_filled(pp, vec2(5.5, ry_eye), INK));
                p.add(Shape::circle_filled(
                    pp + vec2(1.5, -2.5),
                    2.0,
                    Color32::WHITE,
                ));
            }
        }

        // Mouth
        let mc = pos2(c.x, c.y + 9.0);
        match m {
            Mood::NotFound => {
                p.add(Shape::line(
                    quad(
                        pos2(mc.x - 6.0, mc.y + 4.0),
                        pos2(mc.x, mc.y - 2.0),
                        pos2(mc.x + 6.0, mc.y + 4.0),
                        10,
                    ),
                    Stroke::new(2.2, INK),
                ));
            }
            Mood::Found | Mood::Happy | Mood::Excited => {
                let pts = quad(
                    pos2(mc.x - 7.0, mc.y - 2.0),
                    pos2(mc.x, mc.y + 9.0),
                    pos2(mc.x + 7.0, mc.y - 2.0),
                    8,
                );
                p.add(Shape::convex_polygon(pts, INK, Stroke::NONE));
                p.add(Shape::ellipse_filled(
                    pos2(mc.x, mc.y + 3.0),
                    vec2(3.5, 2.0),
                    RED,
                ));
            }
            Mood::Asleep => {
                p.add(Shape::circle_stroke(
                    pos2(mc.x, mc.y + 1.0),
                    3.0,
                    Stroke::new(2.0, INK),
                ));
            }
            _ => {
                p.add(Shape::line(
                    quad(
                        pos2(mc.x - 7.0, mc.y - 2.0),
                        pos2(mc.x, mc.y + 7.0),
                        pos2(mc.x + 7.0, mc.y - 2.0),
                        10,
                    ),
                    Stroke::new(2.2, INK),
                ));
            }
        }

        // Left claw (static)
        claw(p, c + vec2(-34.0, 4.0), vec2(10.0, 7.0), BODY);
        claw(p, c + vec2(-36.0, 14.0), vec2(9.0, 6.0), DARK);

        // Right arm holding the mini PDF. Page parallax: 0.3x body bob.
        let open = if m == Mood::Snip {
            0.5 + 0.5 * (ts * 18.0).sin()
        } else {
            REST_GAP
        };
        let page_dy = 0.3 * dy;
        let page = Rect::from_min_size(c + vec2(22.0, -46.0 + page_dy), vec2(16.0, 20.0));
        claw(p, c + vec2(30.0, -20.0), vec2(6.5, 8.0), BODY);

        p.add(Shape::rect_filled(page, 1.5, Color32::WHITE));
        p.add(Shape::rect_filled(
            Rect::from_min_size(page.min + vec2(2.0, 4.0), vec2(12.0, 6.0)),
            1.0,
            RED,
        ));
        p.add(Shape::closed_line(
            vec![
                page.left_top(),
                page.right_top(),
                page.right_bottom(),
                page.left_bottom(),
            ],
            Stroke::new(2.0, INK),
        ));

        // Two-finger grip; gap = open (0 closed, 1 open)
        let sep = 3.0 + open * 6.0;
        claw(
            p,
            pos2(page.left() - 1.0, page.center().y - sep * 0.5),
            vec2(3.5, 4.0),
            BODY,
        );
        claw(
            p,
            pos2(page.left() - 1.0, page.center().y + sep * 0.5),
            vec2(3.5, 4.0),
            DARK,
        );

        // Hearts (rise, fade, TTL 1.2s)
        for h in &self.hearts {
            let age = (t - h.born) as f32;
            let a = (1.0 - age / 1.2).clamp(0.0, 1.0);
            p.text(
                h.pos + vec2(0.0, -26.0 * age),
                Align2::CENTER_CENTER,
                "♥",
                FontId::proportional(14.0),
                with_alpha(RED, a),
            );
        }

        // Z's while asleep
        if asleep {
            for k in 0..2 {
                let ph = ((ts + k as f32 * 0.8) % 1.6) / 1.6;
                let pos = c + vec2(22.0 + 8.0 * k as f32, -34.0 - 10.0 * ph);
                p.text(
                    pos,
                    Align2::CENTER_CENTER,
                    "z",
                    FontId::proportional(12.0 + 6.0 * ph),
                    with_alpha(INK, 1.0 - ph),
                );
            }
        }
    }
}

/// Sawtooth crest (8 spikes on top) plus a smooth lower body. Same math as the SVG.
fn shell_points(c: Pos2, rx: f32, ry: f32) -> Vec<Pos2> {
    const SPIKES: usize = 8;
    let mut pts = Vec::with_capacity(SPIKES * 2 + SPIKES);
    for i in 0..=SPIKES * 2 {
        let a = PI + i as f32 * PI / (SPIKES * 2) as f32;
        let k = if i % 2 == 0 { 1.12 } else { 0.94 };
        pts.push(pos2(c.x + rx * k * a.cos(), c.y + ry * k * a.sin()));
    }
    for j in 1..SPIKES {
        let a = j as f32 * PI / SPIKES as f32;
        pts.push(pos2(c.x + rx * a.cos(), c.y + ry * a.sin()));
    }
    pts
}

fn ellipse_pts(c: Pos2, rx: f32, ry: f32, n: usize) -> Vec<Pos2> {
    (0..n)
        .map(|i| {
            let a = i as f32 * 2.0 * PI / n as f32;
            pos2(c.x + rx * a.cos(), c.y + ry * a.sin())
        })
        .collect()
}

/// Fills a star-shaped outline by fanning triangles from its centre.
fn fan(p: &Painter, c: Pos2, outline: &[Pos2], fill: Color32) {
    let n = outline.len();
    for i in 0..n {
        p.add(Shape::convex_polygon(
            vec![c, outline[i], outline[(i + 1) % n]],
            fill,
            Stroke::NONE,
        ));
    }
}

/// Quadratic Bezier sampled into points.
fn quad(a: Pos2, ctrl: Pos2, b: Pos2, n: usize) -> Vec<Pos2> {
    (0..=n)
        .map(|i| {
            let u = i as f32 / n as f32;
            let v = 1.0 - u;
            pos2(
                v * v * a.x + 2.0 * v * u * ctrl.x + u * u * b.x,
                v * v * a.y + 2.0 * v * u * ctrl.y + u * u * b.y,
            )
        })
        .collect()
}

/// Claw segment: INK backing (outline) plus coloured fill.
fn claw(p: &Painter, c: Pos2, r: Vec2, fill: Color32) {
    p.add(Shape::ellipse_filled(c, r + vec2(1.2, 1.2), INK));
    p.add(Shape::ellipse_filled(c, r, fill));
}

/// Four-point sparkle tick pointing along `ang`.
fn tick(p: &Painter, c: Pos2, ang: f32, len: f32) {
    let d = vec2(ang.cos(), ang.sin());
    let n = vec2(-d.y, d.x) * 2.0;
    let tip = c + d * len;
    let base = c - d * len * 0.3;
    p.add(Shape::convex_polygon(
        vec![tip, c + n, base, c - n],
        ORANGE,
        Stroke::NONE,
    ));
}

fn with_alpha(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (255.0 * a) as u8)
}

/*
integration_notes
-----------------
Call sites in the app (t = ctx.input(|i| i.time)):

  find bar opened / query started      mascot.notify(Event::SearchStart, t);
  find settled                         mascot.notify(Event::SearchDone(hits > 0), t);
  scroll delta != 0                    mascot.notify(Event::Scroll(dy), t);
  zoom committed                       mascot.notify(Event::Zoom(zoom_factor), t);
  highlight pushed                     mascot.notify(Event::Highlight, t);
  tab switched                         mascot.notify(Event::TabChange, t);
  theme switched to dark               mascot.notify(Event::ThemeDark, t);
  OCR process exited                   mascot.notify(Event::OcrDone(code), t);
  error toast shown                    mascot.notify(Event::Error, t);
  any key or click                     handled inside show()

Settings: bind `mascot.enabled` to `show_mascot`. When disabled, show() returns
immediately: no draw, no repaint requests.
*/
