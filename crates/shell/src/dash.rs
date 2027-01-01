//! The dashboard fills a screen with everything that is measured. Unlike the bar it is a window among others: they may cover it.
use crate::app::App;
use crate::overlay::{self, Slot};
use crate::state::*;
use crate::surface::{Cx, Place, Surface};
use crate::ui::{Ctx, Role};
use crate::views::space::{self, Part};
use crate::views::{dash::PARTS, topic};
use crate::win::{self, Button, Ev, Touch};
use crate::{acts::At, layout};
use smooth_compose::parts::Lens;
use smooth_compose::{Bitmap, Gfx, GlassStyle, Layer};
use smooth_core::color::Color;
use smooth_core::config::{Edge, Island};
use smooth_core::{dash, gear, rect, Rect};
use smooth_motion::Motion;
use smooth_platform::util::{self, Monitor};
use std::rc::Rc;
use std::time::Instant;
use windows::core::*;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::UI::Composition::ContainerVisual;
use windows::UI::Composition::Desktop::DesktopWindowTarget;

/// How round the round ones are.
const PILL: f32 = space::ROUND;

/// Which part, and where on it.
type At1 = (usize, Place);

/// The two pages that fill a screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fills {
    Stats,
    Space,
}

pub struct Dash {
    fills: Fills,
    pub m: Monitor,
    pub win: isize,
    pub scale: f32,
    gfx: Rc<Gfx>,
    _target: DesktopWindowTarget,
    root: ContainerVisual,
    ctx: Ctx,
    style: GlassStyle,
    /// The same for the round ones.
    pill: GlassStyle,
    wall: Option<Layer>,
    back: Option<Layer>,
    lens: Lens,
    parts: Vec<Surface>,
    /// On their way out.
    gone: Vec<(Surface, Instant)>,
    /// Where the parts begin beside a bar at the left or the upper edge of the screen.
    from: (f32, f32),
    hover: Option<At1>,
    held: Option<(At1, Button)>,
    /// The window it comes below; in front of all if there is none.
    under: Option<isize>,
}

impl Dash {
    /// `bar`: that screen has one, and it keeps its place.
    pub fn new(gfx: &Rc<Gfx>, st: &State, m: &Monitor, bar: bool, fills: Fills) -> Result<Dash> {
        let usual = m.scale * st.cfg.general.size / 100.0;
        let strip = if bar { (layout::strip(st, m.id) * usual).round() } else { 0.0 };
        let edge = st.cfg.bar.edge;
        // The background goes on behind the bar, so there is no edge where the desktop would begin.
        let from = match edge {
            Edge::Top => (0.0, strip),
            Edge::Left => (strip, 0.0),
            _ => (0.0, 0.0),
        };
        let (w, h) = if edge.upright() { (m.w as f32 - strip, m.h as f32) } else { (m.w as f32, m.h as f32 - strip) };
        let scale = dash::zoom(usual, m.scale, w, h);
        let win = win::plain(m.x, m.y, m.w, m.h)?;
        let make = || -> Result<Dash> {
            let c = &gfx.compositor;
            let target = unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(util::hwnd(win), false)? };
            let root = c.CreateContainerVisual()?;
            target.SetRoot(&root)?;
            let style = overlay::glass(gfx, st, (scale, Edge::Bottom), true, None, &mut None)?;
            Ok(Dash {
                fills,
                m: m.clone(),
                win,
                scale,
                gfx: gfx.clone(),
                _target: target,
                root,
                ctx: Ctx { apps: 0, monitor: m.id, w: w / scale, h: h / scale },
                pill: overlay::rounder(gfx, st, &style, PILL)?,
                style,
                wall: None,
                back: None,
                lens: Lens::new(gfx)?,
                parts: vec![],
                gone: vec![],
                from: (from.0 / scale, from.1 / scale),
                hover: None,
                held: None,
                under: None,
            })
        };
        make().inspect_err(|_| win::destroy(win))
    }
    fn cx<'a>(&'a self, st: &'a State, motion: Motion) -> Cx<'a> {
        Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens }
    }
    /// Its glass lies on the desktop picture, blurred, whatever the bar's is made of: windows shining through would make the curves hard to
    /// read, and blurring a video all the time is work for the graphics card that a game needs.
    pub fn restyle(&mut self, st: &State, motion: Motion, solid: bool, wall: Option<&Rc<Bitmap>>) -> Result<()> {
        let wall = wall.filter(|_| !solid);
        self.style = overlay::glass(&self.gfx, st, (self.scale, Edge::Bottom), wall.is_none(), wall, &mut self.wall)?;
        self.pill = overlay::rounder(&self.gfx, st, &self.style, PILL)?;
        let back = self.gfx.layer()?;
        let (w, h) = wall.map_or((1.0, 1.0), |b| (b.w as f32, b.h as f32));
        back.paint(w, h, 1.0, |p| match wall {
            Some(b) => p.image(b, p.area(), 0.0, 1.0),
            None => p.fill(p.area(), 0.0, st.pal.solid.mix(Color { r: 0.0, g: 0.0, b: 0.0, a: 1.0 }, 0.35)),
        })?;
        back.stretch()?;
        back.visual.SetSize(windows_numerics::Vector2 { X: self.m.w as f32, Y: self.m.h as f32 })?;
        self.root.Children()?.InsertAtBottom(&back.visual)?;
        if let Some(old) = self.back.replace(back) {
            self.root.Children()?.Remove(&old.visual)?;
        }
        let mut parts = std::mem::take(&mut self.parts);
        let cx = self.cx(st, motion);
        let done = parts.iter_mut().try_for_each(|s| s.redo(&cx, self.style_of(&s.what)));
        self.parts = parts;
        done
    }
    fn style_of(&self, w: &What) -> &GlassStyle {
        if matches!(w, What::Space(Part::Drive(_) | Part::Head | Part::Does)) {
            &self.pill
        } else {
            &self.style
        }
    }
    /// What is on it, and where.
    fn arrange(&self, st: &State) -> Vec<(What, Rect)> {
        match self.fills {
            Fills::Stats => {
                let gear = gear::shown(&st.gear, &st.cfg.gear.hidden).next().is_some();
                PARTS.map(What::Dash).into_iter().zip(dash::arrange(self.ctx.w, self.ctx.h, gear)).collect()
            }
            Fills::Space => space::arrange(st, &self.gfx.shared, self.ctx),
        }
    }
    pub fn refresh(&mut self, st: &State, motion: Motion, dirty: u32) -> Result<()> {
        let mut old = std::mem::take(&mut self.parts);
        let first = old.is_empty();
        let cx = self.cx(st, motion);
        let mut parts = vec![];
        for (what, r) in self.arrange(st) {
            // Where one reads from the right, the first is there.
            let x = if st.rtl { self.ctx.w - r.right() } else { r.x };
            let r = rect(x, r.y, r.w, r.h).offset(self.from.0, self.from.1);
            if let Some(i) = old.iter().position(|s| s.what == what) {
                let mut s = old.remove(i);
                let on = motion.panel().filter(|_| s.rect != r);
                s.update(&cx, &what, r, dirty, on)?;
                parts.push(s);
            } else {
                let s = Surface::new(&cx, self.style_of(&what), (self.m.w as f32, self.m.h as f32), &what, r, (0.5, 0.5))?;
                self.root.Children()?.InsertAtTop(&s.glass.root)?;
                s.glass.pop_in((r.cx() * self.scale, r.cy() * self.scale), motion.popover(), std::time::Duration::ZERO)?;
                parts.push(s);
            }
        }
        // The last device with a battery may be gone, or another page is on show.
        let out = motion.content_in();
        for s in old {
            s.glass.fade_out(out)?;
            self.gone.push((s, Instant::now() + out));
        }
        self.parts = parts;
        if first {
            win::visible(self.win, true);
            match self.under.take() {
                Some(w) => win::below(self.win, w),
                None => win::to_front(self.win),
            }
        }
        Ok(())
    }
    pub fn tick(&mut self, now: Instant) -> Option<Instant> {
        let root = &self.root;
        self.gone.retain(|(s, t)| {
            if now >= *t {
                let _ = root.Children().and_then(|c| c.Remove(&s.glass.root));
            }
            now < *t
        });
        self.parts.iter_mut().filter_map(|p| p.tick(now)).chain(self.gone.iter().map(|g| g.1)).min()
    }
    fn point(&self, x: i32, y: i32) -> (f32, f32) {
        ((x - self.m.x) as f32 / self.scale, (y - self.m.y) as f32 / self.scale)
    }
    fn hit(&self, x: i32, y: i32) -> Option<At1> {
        let (x, y) = self.point(x, y);
        self.parts.iter().enumerate().find_map(|(i, s)| {
            let (x, y) = s.local(x, y)?;
            Some((i, s.page.hit(x, y)?))
        })
    }
    /// What is there, and where on the desktop.
    fn spot(&self, (i, p): At1) -> Option<(&crate::ui::Spot, Rect)> {
        let s = self.parts.get(i)?;
        Some((s.page.spot(p)?, s.page.place(p)?.offset(s.rect.x, s.rect.y)))
    }
    /// Only a list on one of the parts can scroll. What is under the pointer is another line then.
    fn scroll(&mut self, st: &State, motion: Motion, turn: win::Wheel, (x, y): (i32, i32)) {
        let (px, py) = self.point(x, y);
        let mut parts = std::mem::take(&mut self.parts);
        let cx = self.cx(st, motion);
        for s in &mut parts {
            if let Some(at) = s.local(px, py) {
                let _ = s.page.scroll(&cx, &s.what, Some(at), turn);
            }
        }
        self.parts = parts;
        self.point_at(st, motion, None);
        let at = self.hit(x, y);
        self.point_at(st, motion, at);
    }
    /// The program on the line under the pointer.
    fn pointed(&self) -> Option<String> {
        self.spot(self.hover?)?.0.about.clone()
    }
    /// Paint again what shows the threads of a program.
    fn show_pointed(&mut self, st: &State, motion: Motion) {
        let mut parts = std::mem::take(&mut self.parts);
        let cx = self.cx(st, motion);
        for s in parts.iter_mut().filter(|s| s.what == What::Dash(Island::Cpu)) {
            let (what, r) = (s.what.clone(), s.rect);
            let _ = s.update(&cx, &what, r, topic::CPU, None);
        }
        self.parts = parts;
    }
    fn point_at(&mut self, st: &State, motion: Motion, at: Option<At1>) {
        if at == self.hover {
            return;
        }
        self.hover = at;
        let mut parts = std::mem::take(&mut self.parts);
        let cx = self.cx(st, motion);
        for (i, s) in parts.iter_mut().enumerate() {
            let _ = s.page.hover(&cx, at.filter(|a| a.0 == i).map(|a| a.1));
        }
        self.parts = parts;
    }
}
impl Dash {
    /// Where the text of a field is, on the desktop.
    fn field(&self, f: Field) -> Option<(Rect, f32)> {
        self.parts.iter().find_map(|s| s.page.edit(f).map(|(r, size)| (r.offset(s.rect.x, s.rect.y), size)))
    }
    /// The caret in pixels of the window, for input methods.
    pub fn caret(&self) -> Option<Rect> {
        self.parts.iter().find_map(|s| Some(crate::surface::px(s.page.caret()?.offset(s.rect.x, s.rect.y), self.scale)))
    }
}
impl Drop for Dash {
    fn drop(&mut self) {
        win::destroy(self.win);
    }
}

impl App {
    /// Whether somebody can see the dashboard. What is full screen lies on top of it.
    pub fn dash_seen(&self) -> bool {
        let covered = |m: isize| self.room.as_ref().is_some_and(|r| r.m.id == m);
        self.awake() && self.dash.as_ref().is_some_and(|d| !covered(d.m.id)) && !self.dash_below
    }
    pub fn open_dash(&mut self, monitor: isize) {
        if let Some(d) = self.dash.as_ref().filter(|d| d.m.id == monitor) {
            return win::to_front(d.win);
        }
        self.dash = None;
        let Some(m) = util::monitors().into_iter().find(|m| m.id == monitor) else { return };
        let key = self.st.displays.iter().find(|d| d.monitor == monitor).map_or(m.name.clone(), |d| d.key.clone());
        if self.st.processor.is_empty() {
            self.st.processor = smooth_platform::clock::name();
        }
        let bar = self.screens.iter().any(|s| s.m.id == monitor);
        // Millions of pixels every second: on the processor that would be most of the work there is.
        let Ok(d) = self.gfx.on_card().and_then(|g| Dash::new(&g, &self.st, &m, bar, Fills::Stats)) else { return };
        self.dash = Some(d);
        self.style_dash();
        self.wallpaper();
        self.dirty |= topic::VIEW | topic::STATS;
        self.later(crate::app::Tick::Stats, 0);
        self.set(|c| (c.dashboard.open, c.dashboard.screen) = (true, key));
    }
    pub fn close_dash(&mut self) {
        (self.dash, self.st.studied) = (None, None);
        self.st.lists.clear();
        self.set(|c| c.dashboard.open = false);
        self.later(crate::app::Tick::Trim, 5000);
        self.dirty |= topic::STATS;
    }
    /// Put it back where it was, after a start or when the screens have changed.
    pub fn restore_dash(&mut self) {
        // What lay on it stays there.
        let under = self.dash.take().and_then(|d| win::above(d.win));
        let c = &self.st.cfg.dashboard;
        if !c.open {
            return;
        }
        // Its screen may only be switched off for the moment, so the choice stays.
        // Older versions wrote down the name Windows has for it.
        let named = || util::monitors().iter().find(|m| m.name == c.screen).map(|m| m.id);
        let Some(id) = self.st.displays.iter().find(|d| d.key == c.screen).map(|d| d.monitor).or_else(named) else { return };
        self.open_dash(id);
        if let Some(d) = &mut self.dash {
            d.under = under;
        }
    }
    /// Fill the screen with what takes up the space on the drives. Whether that worked.
    pub fn show_room(&mut self, monitor: isize) -> bool {
        if let Some(r) = self.room.as_ref().filter(|r| r.m.id == monitor) {
            win::to_front(r.win);
            self.type_into(r.win);
            return true;
        }
        self.room = None;
        let Some(m) = util::monitors().into_iter().find(|m| m.id == monitor) else { return false };
        let bar = self.screens.iter().any(|s| s.m.id == monitor);
        let Ok(d) = self.gfx.on_card().and_then(|g| Dash::new(&g, &self.st, &m, bar, Fills::Space)) else { return false };
        let win = d.win;
        self.room = Some(d);
        self.style_dash();
        self.wallpaper();
        // It cannot get the keyboard before it is there.
        self.refresh_dash(topic::ALL);
        self.type_into(win);
        true
    }
    fn type_into(&self, win: isize) {
        // A copy on trial leaves the keyboard to what somebody works with.
        if !self.run.hands_off {
            win::focus(win);
        }
    }
    pub fn close_room(&mut self) {
        if self.room.take().is_none() {
            return;
        }
        self.set_field(None);
        self.left_space();
        self.later(crate::app::Tick::Trim, 5000);
        // What it lay on goes on.
        self.later(crate::app::Tick::Stats, 0);
        self.dirty |= topic::ALL;
    }
    /// The screens have changed. It stays if its screen is still there.
    pub fn restore_room(&mut self) {
        let Some(m) = self.room.as_ref().map(|r| r.m.id) else { return };
        if util::monitors().iter().any(|x| x.id == m) {
            self.room = None;
            self.show_room(m);
        } else {
            self.close_room();
        }
    }
    /// Something happened on the dashboard, or on the page before it. Everything else gets its event back.
    pub fn on_dash(&mut self, e: Ev) -> Option<Ev> {
        let (Ev::Move(h, ..) | Ev::Leave(h) | Ev::Press(h, ..) | Ev::Release(h, ..) | Ev::Wheel(h, ..) | Ev::Touch(h, ..) | Ev::Active(h, _)) = &e else { return Some(e) };
        let Some(d) = self.dash.iter_mut().chain(&mut self.room).find(|d| d.win == *h) else { return Some(e) };
        // A finger points at nothing, it only presses.
        let e = match e {
            Ev::Touch(h, Touch::Down, x, y) => Ev::Press(h, Button::Left, x, y),
            Ev::Touch(h, Touch::Up, x, y) => Ev::Release(h, Button::Left, x, y),
            Ev::Touch(_, Touch::Lost, ..) => {
                d.held = None;
                return None;
            }
            e => e,
        };
        match e {
            Ev::Move(_, x, y) => {
                let at = d.hit(x, y);
                win::text_cursor(at.and_then(|a| d.spot(a)).is_some_and(|s| s.0.role == Role::Field));
                d.point_at(&self.st, self.motion, at);
            }
            Ev::Leave(_) => d.point_at(&self.st, self.motion, None),
            Ev::Wheel(_, turn, x, y) => d.scroll(&self.st, self.motion, turn, (x, y)),
            Ev::Press(_, b, x, y) => {
                d.held = d.hit(x, y).map(|a| (a, b));
                win::to_front(d.win);
                let (room, scale, left) = ((d.fills == Fills::Space).then_some(d.win), d.scale, d.m.x);
                let field = d.held.and_then(|h| d.spot(h.0)).and_then(|s| if let Act::Field(f) = s.0.act { Some(f) } else { None });
                if let Some(win) = room {
                    // One types here.
                    self.type_into(win);
                }
                // Clicking anywhere else closes what is open.
                self.close(false);
                if let Some(f) = field.filter(|_| b == Button::Left) {
                    self.set_field(Some(f));
                    if let Some(at) = self.room.as_ref().and_then(|r| r.field(f)) {
                        self.caret_at(at, f, (x - left) as f32 / scale, false);
                    }
                }
            }
            Ev::Release(_, b, x, y) => {
                let at = d.hit(x, y);
                let (a, _) = d.held.take().filter(|h| Some(h.0) == at && h.1 == b)?;
                let (act, r) = d.spot(a).map(|(s, r)| (if b == Button::Right { s.alt.clone() } else { s.act.clone() }, r))?;
                let monitor = d.m.id;
                if b != Button::Middle {
                    self.dash_act(monitor, act, r, (x, y));
                }
            }
            // By now the keyboard may be in a field elsewhere, such as the reply to a message.
            Ev::Active(_, false) if self.st.field == Some(Field::Files) => self.set_field(None),
            _ => {}
        }
        self.look_closer();
        None
    }
    /// Show the threads of the program under the pointer.
    fn look_closer(&mut self) {
        let now = self.dash.as_ref().and_then(|d| d.pointed());
        if now != self.st.studied {
            self.st.studied = now;
            if let Some(d) = &mut self.dash {
                d.show_pointed(&self.st, self.motion);
            }
        }
    }
    fn dash_act(&mut self, monitor: isize, act: Act, from: Rect, (x, y): (i32, i32)) {
        // Menus are at home with the bar, which has a scale of its own.
        let (x, y) = self.screen(monitor).map_or((0.0, 0.0), |s| s.desktop_point(x, y));
        if matches!(act, Act::Open(_)) && self.screen(monitor).is_none() {
            return;
        }
        self.act(act, At { monitor, slot: Slot::Pop, from, x, y });
    }
    pub fn style_dash(&mut self) {
        let solid = self.solid();
        let walls = [&self.dash, &self.room].map(|d| d.as_ref().and_then(|d| self.wall_of(d.m.id)));
        for (d, wall) in [&mut self.dash, &mut self.room].into_iter().zip(walls) {
            if let Some(d) = d {
                let _ = d.restyle(&self.st, self.motion, solid, wall.as_ref());
            }
        }
    }
    pub fn refresh_dash(&mut self, dirty: u32) {
        // Nobody would see it, and the bars on other screens go on being measured.
        let seen = if self.dash_seen() { dirty } else { dirty & !topic::STATS };
        let mut failed = false;
        for (d, dirty) in [(&mut self.dash, seen), (&mut self.room, dirty)] {
            if let Some(d) = d {
                failed |= d.refresh(&self.st, self.motion, dirty).is_err() && d.gfx.recover();
            }
        }
        // Its device can be taken away as well.
        if failed {
            self.style_dash();
            for d in self.dash.iter_mut().chain(&mut self.room) {
                let _ = d.refresh(&self.st, self.motion, topic::ALL);
            }
        }
        // Another program may have come to where the pointer is.
        self.look_closer();
    }
    /// How long until the dashboard has something to do.
    pub fn tick_dash(&mut self, now: Instant) -> Option<Instant> {
        self.dash.iter_mut().chain(&mut self.room).filter_map(|d| d.tick(now)).min()
    }
}
