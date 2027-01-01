//! The controls. A view is a function that draws itself and says what can be clicked;
//! anything that has to move is declared here and carried out by the compositor.
use crate::state::*;
use smooth_compose::reading::starts_rtl;
use smooth_compose::{Align, Bitmap, Painter, TextStyle};
use smooth_core::color::{Color, Palette};
use smooth_core::config::Edge;
use smooth_core::{rect, Rect};
use std::rc::Rc;

pub mod g {
    //! Glyphs of Segoe Fluent Icons.
    pub const SETTINGS: char = '\u{E713}';
    pub const SEARCH: char = '\u{E721}';
    pub const REFRESH: char = '\u{E72C}';
    pub const WIFI: [char; 5] = ['\u{EB5E}', '\u{E872}', '\u{E873}', '\u{E874}', '\u{E701}'];
    pub const ETHERNET: char = '\u{E839}';
    pub const OFFLINE: char = '\u{F384}';
    pub const BLUETOOTH: char = '\u{E702}';
    pub const VOLUME: [char; 4] = ['\u{E992}', '\u{E993}', '\u{E994}', '\u{E995}'];
    pub const MUTE: char = '\u{E74F}';
    pub const POWER: char = '\u{E7E8}';
    pub const LOCK: char = '\u{E72E}';
    pub const MOON: char = '\u{E708}';
    pub const HIBERNATE: char = '\u{E917}';
    pub const RESTART: char = '\u{E777}';
    pub const SIGN_OUT: char = '\u{F3B1}';
    pub const PLAY: char = '\u{F5B0}';
    pub const PAUSE: char = '\u{F8AE}';
    pub const NEXT: char = '\u{F8AD}';
    pub const PREV: char = '\u{F8AC}';
    pub const BELL: char = '\u{EA8F}';
    pub const CALENDAR: char = '\u{E787}';
    pub const ADD: char = '\u{E710}';
    pub const DOWNLOAD: char = '\u{E896}';
    pub const DELETE: char = '\u{E74D}';
    pub const PIN: char = '\u{E718}';
    pub const UNPIN: char = '\u{E77A}';
    pub const EXPAND: char = '\u{E740}';
    pub const CLOSE: char = '\u{E711}';
    pub const CHECK: char = '\u{E73E}';
    pub const RIGHT: char = '\u{E76C}';
    pub const LEFT: char = '\u{E76B}';
    pub const DOWN: char = '\u{E70D}';
    pub const UP: char = '\u{E70E}';
    pub const SEND: char = '\u{E74A}';
    pub const BACK: char = '\u{E72B}';
    pub const FOLDER: char = '\u{E8B7}';
    pub const FILE: char = '\u{E8A5}';
    pub const GLOBE: char = '\u{E774}';
    pub const CALC: char = '\u{E8EF}';
    pub const COPY: char = '\u{E8C8}';
    pub const PASTE: char = '\u{E77F}';
    pub const CAMERA: char = '\u{E722}';
    pub const MIC: char = '\u{E720}';
    pub const MIC_OFF: char = '\u{EC54}';
    pub const SUN: char = '\u{E706}';
    pub const NIGHT: char = '\u{F08C}';
    pub const TIMER: char = '\u{E916}';
    pub const CLOCK: char = '\u{E823}';
    pub const CPU: char = '\u{E950}';
    pub const MEMORY: char = '\u{EEA0}';
    pub const DISK: char = '\u{EDA2}';
    /// A pie with a piece cut out.
    pub const PIE: char = '\u{EB05}';
    pub const USB: char = '\u{E88E}';
    pub const NETWORK: char = '\u{E968}';
    pub const HOTSPOT: char = '\u{E88A}';
    pub const VPN: char = '\u{E705}';
    pub const AIRPLANE: char = '\u{E709}';
    pub const CONTRAST: char = '\u{E793}';
    pub const SLIDERS: char = '\u{E9E9}';
    pub const EARBUDS: char = '\u{F4C0}';
    pub const HEADPHONES: char = '\u{E7F6}';
    pub const SPEAKER: char = '\u{E7F5}';
    pub const KEYBOARD: char = '\u{E765}';
    pub const MOUSE: char = '\u{E962}';
    pub const GAMEPAD: char = '\u{E7FC}';
    pub const PHONE: char = '\u{E8EA}';
    pub const PERSON: char = '\u{E77B}';
    pub const BRUSH: char = '\u{E771}';
    pub const APPS: char = '\u{E71D}';
    pub const TASK_VIEW: char = '\u{E7C4}';
    pub const BAR: char = '\u{E90E}';
    pub const ISLANDS: char = '\u{F246}';
    pub const INFO: char = '\u{E946}';
    pub const LINK: char = '\u{E71B}';
    pub const SHIELD: char = '\u{EA18}';
    pub const PICTURE: char = '\u{E8B9}';
    pub const TEXT: char = '\u{E8D2}';
    pub const LEAF: char = '\u{EC0A}';
    pub const SPEED: char = '\u{EC4A}';
    pub const CODE: char = '\u{E943}';
    pub const HOME: char = '\u{E80F}';
    pub const SEE: char = '\u{E7B3}';
    pub const HIDE: char = '\u{ED1A}';
    pub const WINDOW: char = '\u{E8A7}';
    pub const FOCUS: char = '\u{F272}';
    pub const TODO: char = '\u{E9D5}';
    pub const STASH: char = '\u{F0E3}';
    pub const BOLT: char = '\u{E945}';
    pub const SCREEN: char = '\u{E7F4}';
    pub const PLACE: char = '\u{E707}';
    pub const CAST: char = '\u{EC15}';
    pub const PICKER: char = '\u{EF3C}';
    pub const ACCESS: char = '\u{E776}';
    pub const EDIT: char = '\u{E70F}';
    pub const QR: char = '\u{ED14}';
    pub const KEY: char = '\u{E8D7}';
    pub const STOP: char = '\u{E71A}';
    pub const BATTERY: [char; 11] = ['\u{E850}', '\u{E851}', '\u{E852}', '\u{E853}', '\u{E854}', '\u{E855}', '\u{E856}', '\u{E857}', '\u{E858}', '\u{E859}', '\u{E83F}'];
    pub const SAVER: [char; 11] = ['\u{E863}', '\u{E864}', '\u{E865}', '\u{E866}', '\u{E867}', '\u{E868}', '\u{E869}', '\u{E86A}', '\u{E86B}', '\u{EA94}', '\u{EA95}'];
    pub const CHARGING: [char; 11] = ['\u{E85A}', '\u{E85B}', '\u{E85C}', '\u{E85D}', '\u{E85E}', '\u{E85F}', '\u{E860}', '\u{E861}', '\u{E862}', '\u{E83E}', '\u{EA93}'];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Button,
    Toggle(bool),
    Radio(bool),
    Slider,
    /// Work that goes on by itself.
    Progress,
    Field,
}

#[derive(Clone)]
pub struct Spot {
    pub r: Rect,
    pub act: Act,
    /// Right click.
    pub alt: Act,
    /// For screen readers.
    pub label: String,
    /// What it shows at the moment, also for them; may change while the button is held.
    pub detail: String,
    pub role: Role,
    /// Corner radius of the hover highlight; `None`: no highlight.
    pub glow: Option<f32>,
    /// A slider's value.
    pub value: f32,
    /// Shown in a bubble while hovering.
    pub tip: Option<String>,
    /// Can be dragged along the bar.
    pub drag: Option<String>,
    /// Something of the stash that can be dragged into other programs.
    pub take: Option<u64>,
    /// The sprite that gives way when this is pressed.
    pub pic: Option<String>,
    /// The program on this line of the dashboard, whose threads are shown while it is pointed at.
    pub about: Option<String>,
}

/// A picture that keeps its identity between redraws, so it can glide to its new place.
#[derive(Clone)]
pub struct Sprite {
    pub key: String,
    pub r: Rect,
    pub draw: Drawn,
    /// On its upper right corner.
    pub badge: Option<Badge>,
    /// Grows when the pointer comes near.
    pub magnify: bool,
}
/// What an app wants to say on its icon.
#[derive(Clone)]
pub enum Badge {
    /// Painted by the program. It may say more than a number, so it is shown as it is, set off by a rim in the colour of the glass.
    Picture(Rc<Bitmap>, Color),
    /// What it counts, or empty if it only wants to be noticed: notches of light around the icon.
    Notches { count: String, light: Color, core: Color, edge: Edge },
}
impl PartialEq for Badge {
    fn eq(&self, o: &Self) -> bool {
        match (self, o) {
            (Badge::Picture(a, x), Badge::Picture(b, y)) => Rc::ptr_eq(a, b) && x == y,
            (Badge::Notches { count: a, light: b, core: c, edge: d }, Badge::Notches { count: w, light: x, core: y, edge: z }) => (a, b, c, d) == (w, x, y, z),
            _ => false,
        }
    }
}
/// The light of the notches reaches this far.
const REACH: f32 = 6.5;
/// The rim around a picture.
const RIM: f32 = 1.6;
impl Badge {
    /// Where it goes on an icon: a picture on the upper right corner, the notches all around.
    pub fn place(&self, icon: Rect) -> Rect {
        match self {
            Badge::Picture(..) => {
                let n = (icon.w * 0.54).round() + 2.0 * RIM;
                rect((icon.right() + icon.w * 0.12 - n).round(), (icon.y - icon.w * 0.12).round(), n, n)
            }
            Badge::Notches { .. } => {
                let n = apart(icon.w) + REACH + 1.0;
                icon.inset(-n, -n)
            }
        }
    }
    /// `r`: what `place` said for the icon.
    pub fn draw(&self, p: &Painter, icon: Rect, r: Rect) {
        match self {
            Badge::Picture(b, rim) => {
                p.fill(r, r.h / 2.0, *rim);
                p.image_fit(b, r.inset(RIM, RIM), 1.0);
            }
            Badge::Notches { count, light, core, edge } => {
                let all = notches(count, icon, *edge);
                // From the outside in, each a little brighter than the one before.
                let (mut had, steps) = (0.0, 13);
                for i in (1..=steps).rev() {
                    let d = REACH * i as f32 / steps as f32;
                    let want = 0.6 * (1.0 - d / REACH).powf(1.7);
                    if want > had {
                        p.lines(&all, 2.0 * (d + 0.9), light.alpha(light.a * (want - had) / (1.0 - had)));
                        had = want;
                    }
                }
                p.lines(&all, 1.9, *core);
            }
        }
    }
}
/// How far from an icon its notches are: in the middle between it and the rim of the bar, but not lost there.
fn apart(icon: f32) -> f32 {
    ((19.0 - icon / 2.0) / 2.0).clamp(2.0, 3.2)
}
/// Up to five can be told apart, more are one line. They lie around the half of the icon that is away from the edge of the
/// screen, for the mark of the app is on the other side.
fn notches(count: &str, icon: Rect, edge: Edge) -> Vec<Vec<(f32, f32)>> {
    let k = icon.w / 26.0;
    let half = icon.w / 2.0 + apart(icon.w);
    let (q, low) = (6.5 * k, 3.0 * k);
    // Along the upper half from the left to the right, with nothing where the icon is.
    let (straight, bend) = (half - q, q * std::f32::consts::FRAC_PI_2);
    let whole = 2.0 * (low + straight + bend + straight);
    let at = |s: f32| {
        let (side, s) = if s < whole / 2.0 { (-1.0, whole / 2.0 - s) } else { (1.0, s - whole / 2.0) };
        let (x, y) = if s < straight {
            (s, -half)
        } else if s < straight + bend {
            let (sin, cos) = ((s - straight) / q).sin_cos();
            (straight + q * sin, -half + q - q * cos)
        } else {
            (half, -half + q + s - straight - bend)
        };
        let (x, y) = match edge {
            Edge::Bottom => (side * x, y),
            Edge::Top => (side * x, -y),
            Edge::Left => (-y, side * x),
            Edge::Right => (y, side * x),
        };
        (icon.cx() + x, icon.cy() + y)
    };
    let n = if count.is_empty() { 1 } else { count.parse().unwrap_or(usize::MAX).max(1) };
    let (n, long, gap) = if n > 5 { (1, whole * 0.86, 0.0) } else { (n, 5.6 * k, 4.2 * k) };
    let from = (whole - n as f32 * long - (n - 1) as f32 * gap) / 2.0;
    (0..n).map(|i| from + i as f32 * (long + gap)).map(|a| (0..=(long * 2.0).ceil() as usize).map(|i| at((a + i as f32 / 2.0).min(a + long))).collect()).collect()
}

#[derive(Clone)]
pub enum Drawn {
    Icon(Rc<Bitmap>, f32),
    /// Name to take a letter from while there is no icon.
    Letter(String),
    Dot(Color),
    /// Light that comes in from that edge of the picture.
    Shine(Color, Edge),
    /// Text that glides together with its icon.
    Label(String, u16, Color),
    /// The mark of Start.
    Mark,
    /// The same as four plain squares.
    Squares,
}
impl Drawn {
    /// Whether it is the sign of Start, which turns while that is open.
    pub fn turns(&self) -> bool {
        matches!(self, Drawn::Mark | Drawn::Squares)
    }
}
impl PartialEq for Drawn {
    fn eq(&self, o: &Self) -> bool {
        match (self, o) {
            (Drawn::Icon(a, x), Drawn::Icon(b, y)) => Rc::ptr_eq(a, b) && x == y,
            (Drawn::Letter(a), Drawn::Letter(b)) => a == b,
            (Drawn::Dot(a), Drawn::Dot(b)) => a == b,
            (Drawn::Shine(a, x), Drawn::Shine(b, y)) => a == b && x == y,
            (Drawn::Label(a, aw, ac), Drawn::Label(b, bw, bc)) => a == b && aw == bw && ac == bc,
            (Drawn::Mark, Drawn::Mark) | (Drawn::Squares, Drawn::Squares) => true,
            _ => false,
        }
    }
}

/// Cards on top of each other. The front one is painted apart from the rest, so it can come forward.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Deck {
    pub front: Rect,
    /// The whole pile: here the wheel turns it.
    pub all: Rect,
    /// Which card is in front.
    pub key: usize,
}

/// Everything a view declares besides what it paints.
#[derive(Default, Clone)]
pub struct Out {
    pub spots: Vec<Spot>,
    /// Full cells, including the spaces between shortcuts and the end of the last row.
    pub pin_cells: Vec<Rect>,
    /// Where the scrolled part goes and how tall it is.
    pub body: Option<(Rect, f32)>,
    /// The same for the list of the day.
    pub day: Option<(Rect, f32)>,
    /// Where the wheel turns the leaves of the calendar.
    pub leaves: Option<Rect>,
    pub caret: Option<Rect>,
    /// The selection frame; it glides between places.
    pub ring: Option<(Rect, f32)>,
    pub sprites: Vec<Sprite>,
    pub wave: Option<(Rect, Color)>,
    /// Light that runs in rings.
    pub runs: Vec<smooth_compose::charge::Run>,
    /// Light along the edge of the glass.
    pub glow: Option<smooth_compose::Light>,
    pub deck: Option<Deck>,
    pub thumbs: Vec<(isize, Rect)>,
    /// Text too long for its place: it scrolls by.
    pub marquee: Option<(Rect, String, TextStyle)>,
    /// A line that changes now and then, as the words of a song do: each gives way to the next.
    pub verse: Option<(Rect, String, TextStyle)>,
    /// Another list comes out of a place in the one before: which point of the scrolled part stays, and how large it begins.
    pub zoom: Option<(f32, f32, f32)>,
    /// What belongs in the middle of the scrolled part.
    pub centre: Option<Rect>,
    /// Text fields: where the text starts, how wide it is, its size.
    pub edits: Vec<(Field, Rect, f32)>,
}
impl Out {
    /// The same on a page of width `w` that is laid out from right to left.
    fn mirror(&mut self, w: f32) {
        let flip = |r: &mut Rect| *r = r.mirror(w);
        self.spots.iter_mut().for_each(|s| flip(&mut s.r));
        self.sprites.iter_mut().for_each(|s| flip(&mut s.r));
        self.thumbs.iter_mut().for_each(|t| flip(&mut t.1));
        self.edits.iter_mut().for_each(|e| flip(&mut e.1));
        self.pin_cells.iter_mut().chain(&mut self.leaves).chain(&mut self.caret).chain(&mut self.centre).for_each(flip);
        self.body.iter_mut().chain(&mut self.day).chain(&mut self.ring).for_each(|b| flip(&mut b.0));
        self.wave.iter_mut().for_each(|w| flip(&mut w.0));
        self.runs.iter_mut().for_each(|r| r.at.0 = w - r.at.0);
        self.deck.iter_mut().for_each(|d| [&mut d.front, &mut d.all].into_iter().for_each(flip));
        self.marquee.iter_mut().chain(&mut self.verse).for_each(|t| flip(&mut t.0));
        if let (Some(z), Some((r, _))) = (&mut self.zoom, self.body) {
            z.0 = r.w - z.0;
        }
    }
}

pub struct Ui<'a, 'p> {
    pub p: &'a mut Painter<'p>,
    pub st: &'a State,
    pub c: Palette,
    pub out: Out,
    pub ctx: Ctx,
}

/// What depends on the screen the view is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ctx {
    /// How many app buttons fit in the bar.
    pub apps: usize,
    pub monitor: isize,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Primary,
    Normal,
    Quiet,
}

impl<'a, 'p> Ui<'a, 'p> {
    pub fn new(p: &'a mut Painter<'p>, st: &'a State, ctx: Ctx) -> Self {
        p.mirror(st.rtl);
        Ui { p, st, c: st.pal, out: Out::default(), ctx }
    }
    /// What the view declared, where it really is on the page. Until then all places count from the side where one begins to
    /// read; whoever paints afterwards means the real ones too.
    pub fn done(self) -> Out {
        let mut out = self.out;
        if self.p.mirrored() {
            out.mirror(self.p.size.0);
            self.p.mirror(false);
        }
        out
    }
    /// A place inside of `all` that is the same in every language: the digits of a code, the keys of a player.
    pub fn fixed(&self, r: Rect, all: Rect) -> Rect {
        if self.p.mirrored() {
            rect(all.x + all.right() - r.right(), r.y, r.w, r.h)
        } else {
            r
        }
    }
    pub fn style(size: f32, weight: u16, color: Color, align: Align) -> TextStyle {
        TextStyle { size, weight, align, color, wrap: false }
    }
    pub fn text(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
        self.p.text(s, r, Self::style(size, weight, color, Align::Left));
    }
    pub fn center(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
        self.p.text(s, r, Self::style(size, weight, color, Align::Center));
    }
    pub fn right(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
        self.p.text(s, r, Self::style(size, weight, color, Align::Right));
    }
    /// Wrapped text. Returns its height.
    pub fn para(&self, s: &str, r: Rect, size: f32, color: Color) -> f32 {
        let h = self.p.shared().measure(s, size, 400, Some(r.w)).1;
        self.p.text(s, rect(r.x, r.y, r.w, h.min(r.h) + 1.0), TextStyle { size, weight: 400, align: Align::Left, color, wrap: true });
        h
    }
    pub fn card(&self, r: Rect) {
        self.plate(r, 16.0, self.c.card);
    }
    /// A shape with a faint fill: a card, a field, a key.
    pub fn plate(&self, r: Rect, radius: f32, col: Color) {
        plate(self.p, &self.c, r, radius, col);
    }
    /// The same for the one that is on.
    pub fn chosen(&self, r: Rect, radius: f32, strength: f32) {
        match self.c.edge {
            Some(_) => self.p.stroke(r.inset(1.0, 1.0), radius - 1.0, 2.0, self.c.accent),
            None => self.p.fill(r, radius, self.c.accent.alpha(strength)),
        }
    }
    /// The same in the colour of a song, fading towards the end of the line.
    pub fn wash(&self, r: Rect, radius: f32, tint: Color, to: f32) {
        match self.c.edge {
            Some(_) => self.plate(r, radius, self.c.card),
            None => self.p.fill_gradient(r, radius, &[(0.0, tint.alpha(0.26)), (1.0, tint.alpha(to))], true),
        }
    }
    /// Make an area clickable.
    pub fn spot(&mut self, r: Rect, label: &str, glow: f32, act: Act) -> &mut Spot {
        self.out.spots.push(Spot {
            r,
            act,
            alt: Act::None,
            label: label.into(),
            detail: String::new(),
            role: Role::Button,
            glow: Some(glow),
            value: 0.0,
            tip: None,
            drag: None,
            take: None,
            pic: None,
            about: None,
        });
        self.out.spots.last_mut().unwrap()
    }
    pub fn icon_button(&mut self, r: Rect, glyph: char, label: &str, act: Act) -> &mut Spot {
        self.p.icon(glyph, r, 15.0, self.c.dim);
        let s = self.spot(r, label, r.h / 2.0, act);
        // Without words on it, it says them when pointed at.
        s.tip = Some(label.into());
        s
    }
    pub fn button(&mut self, r: Rect, glyph: Option<char>, label: &str, kind: Kind, act: Act) -> &mut Spot {
        let (bg, fg) = match kind {
            Kind::Primary => (self.c.accent, self.c.on_accent),
            Kind::Normal => (self.c.track, self.c.text),
            Kind::Quiet => (Color::BLACK.alpha(0.0), self.c.dim),
        };
        let q = (r.h / 2.0).min(14.0);
        if kind == Kind::Normal {
            self.plate(r, q, bg);
        } else {
            self.p.fill(r, q, bg);
        }
        match glyph {
            Some(gl) if label.is_empty() => self.p.icon(gl, r, 14.0, fg),
            Some(gl) => {
                let w = self.p.measure(label, 13.0, 600) + 22.0;
                let mut row = r.center(w.min(r.w - 12.0), r.h);
                self.p.icon(gl, row.cut_left(16.0), 14.0, fg);
                row.cut_left(6.0);
                self.text(label, row, 13.0, 600, fg);
            }
            None => self.center(label, r.inset(8.0, 0.0), 13.0, 600, fg),
        }
        self.spot(r, label, q, act)
    }
    /// The whole row is interactive. Padding positions only the switch itself.
    pub fn toggle(&mut self, r: Rect, pad: f32, radius: f32, on: bool, label: &str, act: Act) {
        self.draw_toggle(r, pad, on);
        self.spot(r, label, radius, act).role = Role::Toggle(on);
    }
    fn draw_toggle(&self, r: Rect, pad: f32, on: bool) {
        let t = rect(r.right() - pad - 42.0, r.cy() - 12.0, 42.0, 24.0);
        if on {
            self.p.fill(t, 12.0, self.c.accent);
        } else {
            self.plate(t, 12.0, self.c.track);
        }
        let x = if on { t.right() - 12.0 } else { t.x + 12.0 };
        self.p.circle(x, t.cy(), 8.5, if on { self.c.on_accent } else { self.c.dim });
    }
    /// A thick slider with an icon inside.
    pub fn slider(&mut self, r: Rect, value: f32, glyph: Option<char>, label: &str, slide: Slide) -> &mut Spot {
        let v = value.clamp(0.0, 1.0);
        let q = r.h / 2.0;
        self.plate(r, q, self.c.track);
        let fill = rect(r.x, r.y, (r.h + (r.w - r.h) * v).max(r.h), r.h);
        crate::views::light::slab(self, fill, q);
        if let Some(gl) = glyph {
            self.p.icon(gl, rect(r.x, r.y, r.h, r.h), (r.h * 0.44).min(17.0), self.c.on_accent);
        }
        let s = self.spot(r, label, q, Act::Slide(slide));
        s.role = Role::Slider;
        s.glow = None;
        s.value = v;
        s
    }
    pub fn segments(&mut self, r: Rect, items: &[(String, bool, Act)]) {
        self.plate(r, 12.0, self.c.well);
        let (back, ink) = if self.c.edge.is_some() { (self.c.accent, self.c.on_accent) } else { (self.c.raised, self.c.text) };
        // Equal parts, unless one of the texts needs more. Then the others give of what they have to spare.
        let mut left = r.inset(3.0, 3.0);
        let need: Vec<f32> = items.iter().map(|i| self.p.measure(&i.0, 12.5, 600) + 10.0).collect();
        let n = items.len() as f32;
        let even = (left.w - 3.0 * (n - 1.0)) / n;
        let spare = even - need.iter().sum::<f32>() / n;
        let fair = spare < 0.0 || need.iter().all(|w| *w <= even);
        for ((label, on, act), need) in items.iter().zip(need) {
            let cell = left.cut_left(if fair { even } else { need + spare });
            left.cut_left(3.0);
            if *on {
                self.p.fill(cell, 9.5, back);
            }
            self.center(label, cell.inset(4.0, 0.0), 12.5, if *on { 600 } else { 400 }, if *on { ink } else { self.c.dim });
            let s = self.spot(cell, label, 9.5, act.clone());
            s.role = Role::Radio(*on);
        }
    }
    pub fn field(&mut self, r: Rect, f: Field, placeholder: &str, glyph: Option<char>, size: f32) {
        let on = self.st.field == Some(f);
        let q = (r.h / 2.0).min(14.0);
        self.plate(r, q, if on { self.c.raised } else { self.c.well });
        if on && self.c.edge.is_some() {
            self.chosen(r, q, 0.0);
        }
        let mut a = r.inset(14.0, 0.0);
        if let Some(gl) = glyph {
            self.p.icon(gl, a.cut_left(18.0), 15.0, self.c.dim);
            a.cut_left(8.0);
        }
        let s = self.spot(r, placeholder, 14.0, Act::Field(f));
        s.role = Role::Field;
        s.glow = None;
        // A plus adds what was typed, like Enter. An input method has to finish its word first.
        if glyph == Some(g::ADD) && self.st.drafts.get(&f).is_some_and(|t| !t.text.trim().is_empty() && !t.composing()) {
            let side = r.h - 8.0;
            self.spot(rect(r.x + 23.0, r.cy(), 0.0, 0.0).center(side, side), placeholder, side / 2.0, Act::Submit(f));
        }
        self.edit(a, f, placeholder, size);
    }
    /// The text of a field, its selection, inline IME composition and caret.
    pub fn edit(&mut self, mut a: Rect, f: Field, placeholder: &str, size: f32) {
        let empty = Default::default();
        let t = self.st.drafts.get(&f).unwrap_or(&empty);
        let on = self.st.field == Some(f);
        let secret = self.st.masked(f);
        let mask = |s: String| if secret { "•".repeat(s.chars().count()) } else { s };
        let shown = mask(if on { t.display_text() } else { t.text.clone() });
        // Keep the folder title centred during edits, including selection and IME text.
        let (sh, rtl) = (self.p.shared(), starts_rtl(&shown));
        let wide = sh.typed(&shown, size, 400, rtl);
        if f == Field::FolderName {
            let pad = ((a.w - if shown.is_empty() { self.p.measure(placeholder, size, 400) } else { wide }) / 2.0).max(0.0);
            a.cut_left(pad);
        }
        if shown.is_empty() {
            self.text(placeholder, a, size, 400, self.c.faint);
        }
        // From where the text begins in the field, which is its right edge in a mirrored layout.
        let mirrored = self.p.mirrored();
        let left = sh.caret_at(&shown, size, 400, if on { t.display_caret() } else { t.caret }, rtl);
        let caret = if mirrored { wide - left } else { left };
        let pieces = |range| {
            let all = sh.pieces(&shown, size, 400, range, rtl).into_iter();
            all.map(|(l, r)| if mirrored { (wide - r, wide - l) } else { (l, r) }).collect::<Vec<_>>()
        };
        let preedit = on.then(|| t.preedit_range()).flatten();
        let marked = if on && preedit.is_none() { pieces(t.selection()) } else { vec![] };
        // Keep the caret in view.
        let shift = (caret - a.w + 4.0).max(0.0);
        self.out.edits.push((f, rect(a.x - shift, a.y, a.w + shift, a.h), size));
        self.p.clip(a.inset(-1.0, 0.0));
        for (l, r) in marked {
            self.p.fill(rect(a.x + l - shift, a.cy() - size * 0.75, r - l, size * 1.5), 4.0, self.c.accent.alpha(0.35));
        }
        if !shown.is_empty() {
            self.p.typed(&shown, rect(a.x - shift, a.y, wide, a.h), size, 400, self.c.text, rtl);
        }
        for (l, r) in preedit.map(pieces).unwrap_or_default() {
            let y = a.cy() + size * 0.65;
            self.p.fill(rect(a.x + l - shift, y, (r - l).max(2.0), 1.5), 0.75, self.c.accent.alpha(0.85));
        }
        self.p.unclip();
        if on {
            self.out.caret = Some(rect(a.x + caret - shift, a.cy() - size * 0.7, 1.6, size * 1.4));
        }
    }
    /// Draw an app or file picture, or its first letter until it arrives.
    pub fn picture(&self, i: &IconRef, r: Rect) {
        // Out of sight there is no need to load anything either.
        if !self.p.sees(r) {
            return;
        }
        let (k, b) = match i {
            IconRef::Glyph(gl) => return self.p.icon(*gl, r, r.h * 0.56, self.c.text),
            IconRef::App(k) => (k, self.st.app_icon(k)),
            IconRef::File(k) => (k, self.st.icon(k)),
        };
        match b {
            Some(b) => self.p.image_fit(&b, r, 1.0),
            None => letter(self.p, &self.c, &self.st.app_name(k), r),
        }
    }
    /// The title of a notification, and the website it comes from. A website writes the title itself, but not its address, so
    /// a long title never pushes that out.
    pub fn headline(&self, title: &str, site: Option<&str>, r: Rect, size: f32) {
        let Some(site) = site else { return self.text(title, r, size, 600, self.c.text) };
        let wide = |s: &str| self.p.measure(s, 11.5, 400).ceil() + 2.0;
        let w = wide(site).min(r.w * 0.5);
        let mut site = site.to_string();
        // The end of an address tells whose it is.
        while wide(&site) > w && !site.contains(' ') && site.chars().count() > 2 {
            site = format!("…{}", site.chars().skip(2).collect::<String>());
        }
        let t = (self.p.measure(title, size, 600).ceil() + 2.0).min(r.w - w - 8.0);
        self.text(title, rect(r.x, r.y, t, r.h), size, 600, self.c.text);
        self.text(&site, rect(r.x + t + 8.0, r.y + 1.0, w, r.h), 11.5, 400, self.c.dim);
    }
    /// Who a notification is from: their picture with the app in the corner, or just the app.
    pub fn sender(&self, n: &smooth_platform::notify::Note, r: Rect) {
        let draw = |r: Rect| {
            if !self.p.sees(r) {
                return;
            }
            if n.aumid.is_empty() {
                return self.p.icon(g::BELL, r, r.h * 0.56, self.c.text);
            }
            let k = self.st.sender(n);
            match self.st.app_icon(&k) {
                Some(b) => self.p.image_fit(&b, r, 1.0),
                None => {
                    let name = if n.app.is_empty() { self.st.app_name(&k) } else { n.app.clone() };
                    letter(self.p, &self.c, &name, r)
                }
            }
        };
        match n.face.as_ref().filter(|_| self.p.sees(r)).and_then(|f| Some((self.st.icon(&format!("{}{}", crate::icons::FACE, f.path))?, f.round))) {
            Some((b, round)) => {
                self.p.image(&b, r, if round { r.h / 2.0 } else { r.h * 0.26 }, 1.0);
                if !n.aumid.is_empty() {
                    let s = (r.h * 0.5).round();
                    draw(rect(r.right() - s + 3.0, r.bottom() - s + 3.0, s, s));
                }
            }
            None => draw(r),
        }
    }
    pub fn empty(&self, r: Rect, glyph: char, title: &str, sub: &str) {
        let a = r.center(r.w - 40.0, 78.0);
        self.p.icon(glyph, rect(a.x, a.y, a.w, 26.0), 22.0, self.c.faint);
        self.center(title, rect(a.x, a.y + 32.0, a.w, 20.0), 13.0, 600, self.c.dim);
        self.center(sub, rect(a.x, a.y + 52.0, a.w, 18.0), 12.0, 400, self.c.faint);
    }
}

/// In a contrast theme the outline shows the shape, and the fill is the background text is meant for.
fn plate(p: &Painter, c: &Palette, r: Rect, radius: f32, col: Color) {
    match c.edge {
        Some(e) => {
            p.fill(r, radius, c.solid);
            p.stroke(r, radius, 1.0, e);
        }
        None => p.fill(r, radius, col),
    }
}

pub fn letter(p: &Painter, c: &Palette, name: &str, r: Rect) {
    plate(p, c, r, r.h * 0.26, c.track);
    let l: String = name.chars().next().unwrap_or('?').to_uppercase().collect();
    p.text(&l, r, Ui::style(r.h * 0.5, 600, c.dim, Align::Center));
}

/// The bars of the music in a colour: in the middle, and at their tips.
pub fn wave_colors(c: &Palette, col: Color) -> (Color, Color) {
    match (&c.edge, c.dark) {
        (Some(_), _) => (col, col),
        (None, true) => (col.mix(Color::WHITE, 0.4), col.alpha(col.a * 0.45)),
        (None, false) => (col, col.alpha(col.a * 0.45)),
    }
}
pub fn draw_sprite(p: &Painter, c: &Palette, d: &Drawn, r: Rect) {
    match d {
        Drawn::Icon(b, o) => p.image_fit(b, r, *o),
        Drawn::Letter(n) => letter(p, c, n, r),
        Drawn::Dot(col) => p.fill(r, r.h / 2.0, *col),
        Drawn::Shine(col, edge) => {
            const STEP: f32 = 0.5;
            let (long, deep) = edge.turn((r.w, r.h));
            // Full in the middle, and gone at both ends.
            let along: Vec<(f32, f32)> = (0..=10).map(|i| i as f32 / 10.0).map(|x| (x, (-(((x - 0.5) / 0.31).powi(4))).exp() * (1.0 - (2.0 * x - 1.0).powi(8)))).collect();
            for i in 0..(deep / STEP) as i32 {
                let d = i as f32 * STEP;
                // A bright line on the edge, and from there a shine that reaches the icon.
                let k = (2.6 - d).clamp(0.0, 1.0).max(0.7 * (-(d / 6.5).powf(1.2)).exp() * (1.0 - d / deep));
                let stops: Vec<_> = along.iter().map(|(x, a)| (*x, col.alpha(col.a * k * a))).collect();
                let s = match edge {
                    Edge::Bottom => rect(r.x, r.bottom() - d - STEP, long, STEP),
                    Edge::Top => rect(r.x, r.y + d, long, STEP),
                    Edge::Left => rect(r.x + d, r.y, STEP, long),
                    Edge::Right => rect(r.right() - d - STEP, r.y, STEP, long),
                };
                p.fill_gradient(s, 0.0, &stops, !edge.upright());
            }
        }
        Drawn::Label(text, weight, color) => p.text(text, r, Ui::style(12.5, *weight, *color, Align::Left)),
        // Four drops around a point, or four squares; the same in every language.
        Drawn::Mark | Drawn::Squares => {
            for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let s = r.h * 0.285;
                let q = rect(r.cx() + if dx < 0.0 { -s - 1.0 } else { 1.0 }, r.cy() + if dy < 0.0 { -s - 1.0 } else { 1.0 }, s, s);
                let (round, colour) = match d {
                    Drawn::Squares => (0.0, c.text),
                    _ => (s * 0.38, if (dx * dy > 0.0) != p.mirrored() { c.accent } else { c.accent.mix(c.text, 0.55) }),
                };
                p.fill(q, round, colour);
            }
        }
    }
}

/// `1,5 GB` style, short.
pub fn bytes(n: u64) -> String {
    let n = n as f64;
    let (v, u) = match n {
        n if n >= 1e12 => (n / 1099511627776.0, "TB"),
        n if n >= 1e9 => (n / 1073741824.0, "GB"),
        n if n >= 1e6 => (n / 1048576.0, "MB"),
        _ => (n / 1024.0, "KB"),
    };
    let s = if v >= 100.0 || u == "KB" { format!("{v:.0}") } else { tenths(v) };
    format!("{s} {}", smooth_core::i18n::tr(u))
}
/// With a digit after the point, unless that is a zero: `1.5`, but `80`.
pub fn tenths(v: f64) -> String {
    let s = format!("{v:.1}");
    match s.strip_suffix(".0") {
        Some(whole) => whole.into(),
        None if smooth_core::i18n::decimal_comma() => s.replace('.', ","),
        None => s,
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use smooth_core::edit::{Preedit, TextBox};
    use windows::System::DispatcherQueueController;
    use windows::Win32::System::WinRT::*;

    /// Draws views out of sight, to see what they record.
    pub struct Easel {
        pub gfx: Rc<smooth_compose::Gfx>,
        _queue: DispatcherQueueController,
    }
    impl Easel {
        pub fn new() -> Self {
            // Every test has a thread of its own. When the last one that draws ends, Windows unloads the compositor, although some of its
            // own threads are still in it, and a test that takes longer dies with them. Somebody using COM all the time keeps it.
            static STAYS: std::sync::Once = std::sync::Once::new();
            STAYS.call_once(|| {
                let _ = unsafe { windows::Win32::System::Com::CoIncrementMTAUsage() };
            });
            // The compositor wants a queue on its thread.
            let queue = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
            let _queue = unsafe { CreateDispatcherQueueController(queue) }.unwrap();
            Self { gfx: smooth_compose::Gfx::new().unwrap(), _queue }
        }
        pub fn draw(&self, st: &State, ctx: Ctx, (w, h): (f32, f32), view: impl FnOnce(&mut Ui)) -> Out {
            let mut out = Out::default();
            let paint = |p: &mut Painter| {
                p.inner(rect(0.0, 0.0, w, h), |p| {
                    let mut ui = Ui::new(p, st, ctx);
                    view(&mut ui);
                    out = ui.done();
                })
            };
            self.gfx.offscreen(w.ceil() as u32, h.ceil() as u32, 1.0, paint).unwrap();
            out
        }
    }
    pub fn state() -> State {
        State::new(Default::default(), smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None })
    }
    pub fn screen(h: f32) -> Ctx {
        Ctx { apps: 0, monitor: 0, w: 1920.0, h }
    }

    #[test]
    fn notches_count_to_five_and_lie_on_the_side_away_from_the_mark() {
        for size in [16.0, 26.0, 32.0] {
            let icon = rect(100.0, 50.0, size, size);
            for edge in Edge::ALL.iter().copied() {
                let of = |count| notches(count, icon, edge);
                assert_eq!(["", "1", "3", "5", "6", "99+"].map(|c| of(c).len()), [1, 1, 3, 5, 1, 1]);
                let all: Vec<_> = of("99+").into_iter().chain(of("5")).flatten().collect();
                let near = icon.inset(0.5, 0.5);
                assert!(all.iter().all(|p| p.0 <= near.x || p.0 >= near.right() || p.1 <= near.y || p.1 >= near.bottom()), "the icon stays free");
                let (x, y) = edge.inward(1.0);
                let far = all.iter().map(|p| (p.0 - icon.cx()) * x + (p.1 - icon.cy()) * y).fold(f32::MAX, f32::min);
                assert!(far > -size / 4.0, "{edge:?}: nothing by the mark");
            }
        }
    }
    #[test]
    fn the_plus_adds_what_was_typed() {
        let easel = Easel::new();
        let mut st = state();
        // Whether a click on the sign adds, and one on the text beside it.
        let adds = |st: &State, glyph| {
            let out = easel.draw(st, screen(1080.0), (300.0, 40.0), |ui| ui.field(rect(0.0, 0.0, 300.0, 40.0), Field::Agenda, "Add", Some(glyph), 13.0));
            [23.0, 60.0].map(|x| out.spots.iter().rfind(|s| s.r.contains(x, 20.0)).is_some_and(|s| matches!(s.act, Act::Submit(Field::Agenda))))
        };
        assert_eq!(adds(&st, g::ADD), [false, false], "nothing to add yet");
        st.drafts.insert(Field::Agenda, TextBox::new("  "));
        assert_eq!(adds(&st, g::ADD), [false, false]);
        st.drafts.insert(Field::Agenda, TextBox::new("lunch 13:00"));
        assert_eq!(adds(&st, g::ADD), [true, false]);
        assert_eq!(adds(&st, g::SEARCH), [false, false], "only a plus adds");
        // An input method is not done with the word.
        st.drafts.get_mut(&Field::Agenda).unwrap().preedit = Some(Preedit { text: "に".into(), cursor: 1 });
        assert_eq!(adds(&st, g::ADD), [false, false]);
    }
    #[test]
    fn from_right_to_left_all_is_where_it_is_seen() {
        let easel = Easel::new();
        let mut st = state();
        let all = rect(0.0, 0.0, 300.0, 40.0);
        let view = |ui: &mut Ui| {
            let mut a = all;
            ui.spot(a.cut_left(50.0), "first", 8.0, Act::Focus);
            let song = a.cut_right(100.0);
            ui.spot(ui.fixed(rect(song.x, 0.0, 10.0, 40.0), song), "begins", 0.0, Act::Focus);
            ui.out.body = Some((a, 80.0));
        };
        let places = |st: &State| {
            let out = easel.draw(st, screen(1080.0), (300.0, 40.0), view);
            (out.spots[0].r.x, out.spots[1].r.x, out.body.unwrap().0.x)
        };
        assert_eq!(places(&st), (0.0, 200.0, 50.0));
        st.rtl = true;
        assert_eq!(places(&st), (250.0, 0.0, 100.0), "a song still begins on the left of its place");
    }
    #[test]
    fn the_caret_goes_the_way_the_text_is_read() {
        let easel = Easel::new();
        let mut st = state();
        st.field = Some(Field::Agenda);
        let mut caret = |rtl: bool, text: &str, at: usize| {
            let mut t = TextBox::new(text);
            t.place(at, false);
            st.rtl = rtl;
            st.drafts.insert(Field::Agenda, t);
            easel.draw(&st, screen(1080.0), (300.0, 40.0), |ui| ui.edit(rect(0.0, 0.0, 300.0, 40.0), Field::Agenda, "", 13.0)).caret.unwrap()
        };
        let sh = smooth_compose::Gfx::fonts().unwrap();
        let near = |a: f32, b: f32| assert!((a - b).abs() < 0.1, "{a} is not {b}");
        for (text, rtl) in [("lunch 13:00", false), ("غداء 13:00", true)] {
            let (n, wide) = (text.chars().count(), sh.typed(text, 13.0, 400, rtl));
            // The first letter is on one side, the end on the other.
            let ends = if rtl { [wide, 0.0] } else { [0.0, wide] };
            near(caret(false, text, 0).x, ends[0]);
            near(caret(false, text, n).x, ends[1]);
            // In a mirrored layout the text stands at the right edge, but is itself what it was.
            near(caret(true, text, 0).right(), 300.0 - wide + ends[0]);
            near(caret(true, text, n).right(), 300.0 - wide + ends[1]);
        }
        // A click puts it back where it stood.
        for (text, rtl) in [("lunch 13:00", false), ("سلام بر همه", true), ("مرحبا", true)] {
            for i in 0..=text.chars().count() {
                assert_eq!(sh.char_at(text, 13.0, 400, sh.caret_at(text, 13.0, 400, i, rtl), rtl), i, "{text}");
            }
            assert_eq!(sh.pieces(text, 13.0, 400, (0, 3), rtl).len(), 1);
        }
        // A name in Latin letters is marked in a piece of its own.
        assert!(sh.pieces("هذا Smooth هنا", 13.0, 400, (2, 6), true).len() > 1);
        assert_eq!(sh.pieces("Smooth", 13.0, 400, (2, 2), false), []);
    }
}
