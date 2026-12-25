//! What a pet does: walking window borders, leaping, falling, napping, being dragged about.

use crate::world::{Edge, World};

/// Small xorshift generator; the pets need whims, not cryptography.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed | 1)
    }
    pub fn unit(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.unit()
    }
    pub fn chance(&mut self, p: f32) -> bool {
        self.unit() < p
    }
    pub fn below(&mut self, n: usize) -> usize {
        ((self.unit() * n as f32) as usize).min(n.saturating_sub(1))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    /// On a window border, `s` pixels clockwise along `edge`.
    Border { win: u64, edge: Edge, s: f32 },
    Ground,
    Fall { vx: f32, vy: f32 },
    /// Jumping to a window's top edge; the target is tracked if the window moves.
    Leap { from: (f32, f32), win: u64, s: f32, t: f32, dur: f32 },
    /// Hanging from the mouse pointer.
    Held { vx: f32, vy: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Anim {
    Walk,
    Stand,
    Idle,
    Sleep,
    Held,
    Attack,
    Fly,
    Blink,
    Stretch,
}

/// What kind of time it is, when the pomodoro timer runs. The number is how lively to be,
/// from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Mood {
    /// No timer: do as you please.
    #[default]
    Free,
    Focus(f32),
    Break(f32),
}

/// How a pet crosses the gap between two windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Travel {
    #[default]
    Leap,
    /// Flies over, and flutters down instead of falling.
    Fly,
    /// Vanishes here and appears there.
    Teleport,
}

/// Seconds for a teleport: half to vanish, half to appear.
pub const TELEPORT: f32 = 0.8;

/// Seconds for a stretch; animations that divide it evenly are never cut short.
pub const STRETCH: f32 = 12.0;

const GRAVITY: f32 = 1500.0;
const MAX_FALL: f32 = 950.0;
/// How fast a bird sinks when it loses its perch.
const FLUTTER: f32 = 110.0;

pub struct Pet {
    /// Where the feet are.
    pub x: f32,
    pub y: f32,
    /// +1 walks clockwise (right, when upright), -1 the other way.
    pub dir: f32,
    pub state: State,
    pub act: Anim,
    act_left: f32,
    pub anim_time: f32,
    speed: f32,
    pub height: f32,
    travel: Travel,
    pub mood: Mood,
    /// Set when the user switches window: go and see.
    curious: bool,
    last_active: Option<u64>,
}

impl Pet {
    pub fn new(x: f32, y: f32, speed: f32, height: f32, travel: Travel) -> Self {
        Pet {
            x,
            y,
            dir: 1.0,
            state: State::Fall { vx: 0.0, vy: 0.0 },
            act: Anim::Walk,
            act_left: 0.0,
            anim_time: 0.0,
            speed,
            height,
            travel,
            mood: Mood::Free,
            curious: true,
            last_active: None,
        }
    }

    pub fn edge(&self) -> Edge {
        match self.state {
            State::Border { edge, .. } => edge,
            _ => Edge::Top,
        }
    }

    pub fn anim(&self) -> Anim {
        match self.state {
            State::Border { .. } | State::Ground => self.act,
            State::Leap { .. } | State::Fall { .. } if self.travel == Travel::Fly => Anim::Fly,
            State::Leap { .. } if self.travel == Travel::Teleport => Anim::Blink,
            State::Leap { .. } => Anim::Walk,
            State::Fall { .. } | State::Held { .. } => Anim::Held,
        }
    }

    fn set_act(&mut self, act: Anim, secs: f32) {
        if self.act != act {
            self.anim_time = 0.0;
        }
        self.act = act;
        self.act_left = secs;
    }

    pub fn grab(&mut self) {
        self.state = State::Held { vx: 0.0, vy: 0.0 };
        self.anim_time = 0.0;
    }

    /// The pointer moved while holding the pet; remember how fast, for throwing.
    pub fn drag(&mut self, x: f32, y: f32, dt: f32) {
        if let State::Held { vx, vy } = &mut self.state {
            let dt = dt.max(0.004);
            *vx = *vx * 0.6 + (x - self.x) / dt * 0.4;
            *vy = *vy * 0.6 + (y - self.y) / dt * 0.4;
        }
        (self.x, self.y) = (x, y);
    }

    pub fn release(&mut self, still_for: f32) {
        if let State::Held { vx, vy } = self.state {
            let k = if still_for > 0.12 { 0.0 } else { 1.0 };
            self.state = State::Fall {
                vx: (vx * k).clamp(-900.0, 900.0),
                vy: (vy * k).clamp(-900.0, 900.0),
            };
        }
    }

    /// Take on a new body.
    pub fn reshape(&mut self, speed: f32, height: f32, travel: Travel) {
        (self.speed, self.height, self.travel) = (speed, height, travel);
    }

    fn focusing(&self) -> bool {
        matches!(self.mood, Mood::Focus(_))
    }

    pub fn settled(&self) -> bool {
        matches!(self.state, State::Border { .. } | State::Ground)
    }

    /// How far `other` is along the same ledge, clockwise; `None` if it is elsewhere.
    pub fn distance_to(&self, other: &Pet) -> Option<f32> {
        match (self.state, other.state) {
            (State::Border { win: a, edge: e, s }, State::Border { win: b, edge: f, s: t }) => {
                (a == b && e == f).then_some(t - s)
            }
            (State::Ground, State::Ground) => (self.y == other.y).then_some(other.x - self.x),
            _ => None,
        }
    }

    /// Start a fighting move, facing `dir`.
    pub fn strike_pose(&mut self, act: Anim, dir: f32) {
        self.set_act(act, 1.0);
        self.anim_time = 0.0;
        self.dir = dir;
    }

    /// Keep the current pose: no wandering off in the middle of something.
    pub fn hold_pose(&mut self) {
        self.act_left = 1.0;
    }

    /// Sent flying backwards, off whatever it stands on.
    pub fn knock_back(&mut self) {
        let (ox, oy) = self.edge().outward();
        // Clockwise along an edge is its outward direction turned a quarter.
        let (tx, ty) = (-oy, ox);
        let back = -self.dir * 280.0;
        self.state = State::Fall { vx: tx * back + ox * 200.0, vy: ty * back + oy * 420.0 };
        self.anim_time = 0.0;
    }

    /// Poked: wake up and look alert.
    pub fn poke(&mut self) {
        self.set_act(Anim::Stand, 2.5);
    }

    /// Finish what it is doing soon, to do something else.
    pub fn rouse(&mut self, rng: &mut Rng) {
        self.act_left = self.act_left.min(rng.range(0.2, 3.0));
    }

    pub fn update(&mut self, world: &World, dt: f32, rng: &mut Rng) {
        if world.screens.is_empty() {
            return;
        }
        self.anim_time += dt;
        let active = world.active();
        if active != self.last_active {
            self.last_active = active;
            // In focus time even sleepers follow the user, to settle down again over there.
            if active.is_some() && (self.act != Anim::Sleep || self.focusing()) {
                self.curious = true;
                self.act_left = self.act_left.min(rng.range(0.3, 2.5));
            }
        }
        match self.state {
            State::Held { .. } => {}
            State::Fall { vx, vy } => self.fall(world, vx, vy, dt, rng),
            State::Leap { from, win, s, t, dur } => self.leap(world, from, win, s, t + dt, dur, rng),
            State::Border { win, edge, s } => self.border(world, win, edge, s, dt, rng),
            State::Ground => self.ground(world, dt, rng),
        }
    }

    fn land(&mut self, state: State, rng: &mut Rng) {
        self.state = state;
        self.act = Anim::Held; // force the animation to restart
        self.set_act(Anim::Stand, rng.range(0.3, 1.0));
    }

    fn fall(&mut self, world: &World, vx: f32, vy: f32, dt: f32, rng: &mut Rng) {
        let flies = self.travel == Travel::Fly;
        let vy = if flies {
            // Beat the wings: ease towards a gentle descent, however it was thrown.
            vy + (FLUTTER - vy) * (4.0 * dt).min(1.0)
        } else {
            (vy + GRAVITY * dt).min(MAX_FALL)
        };
        let mut vx = vx * (1.0 - 0.8 * dt).max(0.0);
        let y0 = self.y;
        self.x += vx * dt;
        self.y += vy * dt;
        // Keep to the screens: bounce off the outer walls.
        if let Some(s) = world.screen_at(self.x, self.y) {
            let (lo, hi) = (s.full.x + 1.0, s.full.right() - 1.0);
            if self.x < lo || self.x > hi {
                self.x = self.x.clamp(lo, hi);
                vx = -vx * 0.4;
            }
        }
        self.state = State::Fall { vx, vy };
        if vy > 0.0
            && let Some((win, s)) = world.landing(self.x, y0, self.y, self.height) {
                self.land(State::Border { win, edge: Edge::Top, s }, rng);
                self.y = world.windows[world.find(win).unwrap()].rect.y;
                return;
            }
        if let Some(s) = world.screen_at(self.x, self.y) {
            let floor = s.work.bottom();
            // A screen below this one is open air, not floor.
            let open = world.on_screen(self.x, s.full.bottom() + 1.0) && self.y < s.full.bottom();
            if self.y >= floor && !open {
                self.y = floor;
                self.land(State::Ground, rng);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn leap(&mut self, world: &World, from: (f32, f32), win: u64, s: f32, t: f32, dur: f32, rng: &mut Rng) {
        let old = (self.x, self.y);
        let spot = world.find(win).filter(|&i| {
            s <= world.windows[i].rect.w && world.foothold(i, Edge::Top, s, self.height)
        });
        let Some(i) = spot else {
            self.state = State::Fall { vx: self.dir * 80.0, vy: 0.0 };
            return;
        };
        let to = Edge::Top.point(&world.windows[i].rect, s);
        if t >= dur {
            (self.x, self.y) = to;
            self.land(State::Border { win, edge: Edge::Top, s }, rng);
            return;
        }
        let k = t / dur;
        if self.travel == Travel::Teleport {
            (self.x, self.y) = if k < 0.5 { from } else { to };
            self.state = State::Leap { from, win, s, t, dur };
            return;
        }
        let flies = self.travel == Travel::Fly;
        let arc = 60.0 + 0.15 * ((to.0 - from.0).powi(2) + (to.1 - from.1).powi(2)).sqrt();
        // Birds set off and arrive gently, and bob along on the way.
        let along = if flies { k * k * (3.0 - 2.0 * k) } else { k };
        self.x = from.0 + (to.0 - from.0) * along;
        self.y = from.1 + (to.1 - from.1) * along - 4.0 * arc * k * (1.0 - k);
        if flies {
            self.y += (t * 5.0).sin() * 10.0 * (4.0 * k * (1.0 - k));
        }
        if (self.x - old.0).abs() > 0.5 {
            self.dir = (self.x - old.0).signum();
        }
        self.state = State::Leap { from, win, s, t, dur };
    }

    fn border(&mut self, world: &World, win: u64, mut edge: Edge, mut s: f32, dt: f32, rng: &mut Rng) {
        // The window may have gone, moved, shrunk or been covered since last time.
        let Some(i) = world.find(win) else { return self.drop_off() };
        let r = world.windows[i].rect;
        s = s.min(edge.len(&r));
        if !world.foothold(i, edge, s, self.height) {
            (self.x, self.y) = edge.point(&r, s);
            return self.drop_off();
        }
        if self.act == Anim::Walk {
            let next = s + self.dir * self.speed * dt;
            if next < 0.0 || next > edge.len(&r) {
                let turn = if next < 0.0 { edge.counter() } else { edge.clockwise() };
                let start = if next < 0.0 { turn.len(&r) } else { 0.0 };
                if world.foothold(i, turn, start, self.height) && rng.chance(0.65) {
                    (edge, s) = (turn, start);
                } else {
                    self.turn_back(rng);
                }
            } else if world.foothold(i, edge, next, self.height) {
                s = next;
            } else {
                self.turn_back(rng);
            }
        }
        (self.x, self.y) = edge.point(&r, s);
        self.state = State::Border { win, edge, s };
        self.act_left -= dt;
        if self.act_left <= 0.0 {
            self.decide(world, Some((win, edge)), rng);
        }
    }

    fn ground(&mut self, world: &World, dt: f32, rng: &mut Rng) {
        let Some(scr) = world.screen_at(self.x, self.y - 1.0) else { return };
        let work = scr.work;
        let margin = (self.height / 2.0).min(work.w / 2.0);
        if self.act == Anim::Walk {
            self.x += self.dir * self.speed * dt;
        }
        let (lo, hi) = (work.x + margin, work.right() - margin);
        if self.x < lo || self.x > hi {
            self.dir = if self.x < lo { 1.0 } else { -1.0 };
            self.x = self.x.clamp(lo, hi);
        }
        self.y = work.bottom();
        self.act_left -= dt;
        if self.act_left <= 0.0 {
            self.decide(world, None, rng);
        }
    }

    fn turn_back(&mut self, rng: &mut Rng) {
        self.dir = -self.dir;
        self.set_act(Anim::Stand, rng.range(0.2, 0.8));
    }

    /// Lose or let go of a border.
    fn drop_off(&mut self) {
        self.state = State::Fall { vx: 0.0, vy: 0.0 };
    }

    /// Somewhere to jump to: usually the window the user is working in, and only that one
    /// in focus time.
    fn pick_target(&self, world: &World, here: Option<u64>, rng: &mut Rng) -> Option<(u64, f32)> {
        let active = world.active().and_then(|a| world.find(a));
        for n in 0..12 {
            let i = match active {
                Some(a) if n < 6 => a,
                _ if self.focusing() => return None,
                _ if world.windows.is_empty() => return None,
                _ => rng.below(world.windows.len()),
            };
            let w = &world.windows[i];
            let s = rng.range(0.05, 0.95) * w.rect.w;
            if Some(w.id) != here && world.foothold(i, Edge::Top, s, self.height) {
                return Some((w.id, s));
            }
        }
        None
    }

    fn decide(&mut self, world: &World, at: Option<(u64, Edge)>, rng: &mut Rng) {
        let here = at.map(|a| a.0);
        let upright = at.is_none_or(|a| a.1 == Edge::Top);
        let away = world.active().is_some() && world.active() != here;
        if self.focusing()
            && away
            && let Some(target) = self.pick_target(world, here, rng) {
                return self.set_off(world, target);
            }
        match self.mood {
            Mood::Focus(energy) if !rng.chance(energy) => return self.rest(upright, energy, rng),
            Mood::Break(energy) if upright && self.act != Anim::Stretch && rng.chance(0.2 + 0.4 * energy) => {
                return self.set_act(Anim::Stretch, STRETCH);
            }
            _ => {}
        }
        let leap = match at {
            _ if self.curious && away => 0.7,
            None => 0.35,
            Some((_, Edge::Top)) if away => 0.25,
            Some((_, Edge::Top)) => 0.05,
            _ => 0.0,
        };
        let leap = if self.travel == Travel::Leap { leap } else { leap + 0.2 };
        let leap = if let Mood::Break(energy) = self.mood { leap + 0.3 * energy } else { leap };
        self.curious = false;
        if !self.focusing()
            && rng.chance(leap)
            && let Some(target) = self.pick_target(world, here, rng) {
                return self.set_off(world, target);
            }
        if !upright && !self.focusing() && rng.chance(0.12) {
            return self.drop_off();
        }
        let roll = rng.unit();
        if self.act != Anim::Walk && roll < 0.8 {
            if rng.chance(0.4) {
                self.dir = -self.dir;
            }
            self.set_act(Anim::Walk, rng.range(3.0, 12.0));
        } else if roll < 0.45 {
            self.set_act(Anim::Stand, rng.range(1.5, 5.0));
        } else if upright && roll > 0.9 && !matches!(self.mood, Mood::Break(_)) {
            self.set_act(Anim::Sleep, rng.range(12.0, 40.0));
        } else {
            self.set_act(if upright { Anim::Idle } else { Anim::Walk }, rng.range(2.0, 6.0));
        }
    }

    /// Leave for `s` pixels along the top of window `win`.
    fn set_off(&mut self, world: &World, (win, s): (u64, f32)) {
        let to = Edge::Top.point(&world.windows[world.find(win).unwrap()].rect, s);
        let d = ((to.0 - self.x).powi(2) + (to.1 - self.y).powi(2)).sqrt();
        let from = (self.x, self.y);
        let dur = match self.travel {
            Travel::Fly => (d / 260.0).clamp(1.2, 6.0),
            Travel::Leap => (d / 700.0).clamp(0.55, 1.5),
            Travel::Teleport => TELEPORT,
        };
        self.curious = false;
        self.anim_time = 0.0;
        self.state = State::Leap { from, win, s, t: 0.0, dur };
    }

    /// Stay put, so as not to distract; the livelier, the shorter.
    fn rest(&mut self, upright: bool, energy: f32, rng: &mut Rng) {
        let (act, secs) = match rng.unit() {
            roll if upright && roll < 0.4 => (Anim::Sleep, rng.range(20.0, 60.0)),
            roll if upright && roll < 0.55 => (Anim::Idle, rng.range(2.0, 5.0)),
            _ => (Anim::Stand, rng.range(10.0, 40.0)),
        };
        self.set_act(act, secs * (1.0 - energy));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::tests::{win, world};

    const DT: f32 = 0.033;

    fn standing(win: u64, edge: Edge, s: f32) -> Pet {
        let mut p = Pet::new(0.0, 0.0, 60.0, 40.0, Travel::Leap);
        p.state = State::Border { win, edge, s };
        p.act = Anim::Stand;
        p.act_left = 1e9;
        p.curious = false;
        p
    }

    #[test]
    fn falls_onto_a_window_then_the_ground() {
        let w = world(vec![win(1, 100.0, 300.0, 400.0, 200.0)]);
        let mut rng = Rng::new(7);
        let mut p = Pet::new(200.0, 0.0, 60.0, 40.0, Travel::Leap);
        while matches!(p.state, State::Fall { .. }) {
            p.update(&w, DT, &mut rng);
        }
        assert_eq!((p.y, p.edge()), (300.0, Edge::Top));
        assert!(matches!(p.state, State::Border { win: 1, .. }));
        let empty = world(vec![]);
        for _ in 0..200 {
            p.update(&empty, DT, &mut rng);
        }
        assert_eq!((p.state, p.y), (State::Ground, 760.0));
    }

    #[test]
    fn rides_a_moving_window() {
        let mut rng = Rng::new(7);
        let mut p = standing(1, Edge::Top, 50.0);
        for (x, y) in [(100.0, 300.0), (340.0, 120.0)] {
            p.update(&world(vec![win(1, x, y, 400.0, 200.0)]), DT, &mut rng);
            assert_eq!((p.x, p.y), (x + 50.0, y));
        }
    }

    #[test]
    fn loses_its_footing_when_covered() {
        let mut rng = Rng::new(7);
        let mut p = standing(1, Edge::Top, 50.0);
        p.update(&world(vec![win(1, 100.0, 300.0, 400.0, 200.0), win(2, 100.0, 200.0, 400.0, 400.0)]), DT, &mut rng);
        assert!(matches!(p.state, State::Fall { .. }));
    }

    #[test]
    fn a_leap_follows_its_target_and_survives_losing_it() {
        let mut rng = Rng::new(7);
        let start = State::Leap { from: (50.0, 760.0), win: 1, s: 100.0, t: 0.0, dur: 1.0 };
        let mut p = Pet::new(50.0, 760.0, 60.0, 40.0, Travel::Leap);
        p.state = start;
        for i in 0..40 {
            p.update(&world(vec![win(1, 100.0 + i as f32, 300.0, 400.0, 200.0)]), DT, &mut rng);
        }
        assert!(matches!(p.state, State::Border { win: 1, .. }));
        p.state = start;
        p.update(&world(vec![]), DT, &mut rng);
        assert!(matches!(p.state, State::Fall { .. }));
    }

    #[test]
    fn birds_flutter_down_however_hard_they_are_thrown() {
        let mut rng = Rng::new(7);
        let mut p = Pet::new(500.0, 100.0, 60.0, 40.0, Travel::Fly);
        p.state = State::Fall { vx: 0.0, vy: 900.0 };
        for _ in 0..60 {
            p.update(&world(vec![]), DT, &mut rng);
        }
        assert_eq!(p.anim(), Anim::Fly);
        let State::Fall { vy, .. } = p.state else { panic!("landed too soon") };
        assert!((vy - FLUTTER).abs() < 5.0);
    }

    #[test]
    fn a_teleport_is_never_seen_in_between() {
        let mut rng = Rng::new(7);
        let w = world(vec![win(1, 500.0, 300.0, 400.0, 200.0)]);
        let mut p = Pet::new(50.0, 760.0, 60.0, 40.0, Travel::Teleport);
        p.state = State::Leap { from: (50.0, 760.0), win: 1, s: 100.0, t: 0.0, dur: TELEPORT };
        while matches!(p.state, State::Leap { .. }) {
            p.update(&w, DT, &mut rng);
            assert!([(50.0, 760.0), (600.0, 300.0)].contains(&(p.x, p.y)));
        }
        assert_eq!((p.x, p.y), (600.0, 300.0));
    }

    #[test]
    fn neighbours_are_only_those_on_the_same_ledge() {
        let a = standing(1, Edge::Top, 50.0);
        assert_eq!(a.distance_to(&standing(1, Edge::Top, 80.0)), Some(30.0));
        assert_eq!(a.distance_to(&standing(1, Edge::Left, 80.0)), None);
        assert_eq!(a.distance_to(&standing(2, Edge::Top, 80.0)), None);
    }

    #[test]
    fn knocked_back_away_from_the_opponent_and_the_window() {
        for (edge, want) in [(Edge::Top, (-1, -1)), (Edge::Right, (1, -1)), (Edge::Bottom, (1, 1)), (Edge::Left, (-1, 1))] {
            let mut p = standing(1, edge, 50.0);
            p.strike_pose(Anim::Held, 1.0); // opponent is clockwise
            p.knock_back();
            let State::Fall { vx, vy } = p.state else { panic!() };
            assert_eq!((vx.signum() as i32, vy.signum() as i32), want, "{edge:?}");
        }
    }

    #[test]
    fn settles_on_the_active_window_in_focus_and_stretches_in_the_break() {
        let mut w = world(vec![win(1, 100.0, 300.0, 400.0, 200.0), win(2, 550.0, 200.0, 400.0, 300.0)]);
        for seed in 1..10 {
            let mut rng = Rng::new(seed * 7919);
            let mut p = standing(1, Edge::Top, 50.0);
            p.act_left = 0.0;
            p.travel = [Travel::Leap, Travel::Fly, Travel::Teleport][seed as usize % 3];
            p.mood = Mood::Focus(0.0);
            let mut spot = (0.0, 0.0);
            for step in 0..40_000 {
                if step % 900 == 0 {
                    let i = step / 900 % 2;
                    (w.windows[i].active, w.windows[1 - i].active) = (true, false);
                }
                p.update(&w, DT, &mut rng);
                // Ten seconds are enough to get there; then it keeps still.
                if step % 900 == 300 {
                    spot = (p.x, p.y);
                } else if step % 900 > 300 {
                    assert!(matches!(p.state, State::Border { win, edge: Edge::Top, .. } if Some(win) == w.active()));
                    assert_eq!((p.x, p.y), spot);
                    assert!(matches!(p.act, Anim::Stand | Anim::Idle | Anim::Sleep));
                }
            }
            // Stirring means walking about, but not leaving the window.
            p.mood = Mood::Focus(0.5);
            for _ in 0..20_000 {
                p.update(&w, DT, &mut rng);
                assert!(matches!(p.state, State::Border { win, .. } if Some(win) == w.active()));
            }
            // With no room on the active window, it stays where it is.
            p.mood = Mood::Focus(0.0);
            p.state = State::Ground;
            p.act_left = 0.0;
            let mut full = world(vec![win(1, 0.0, 0.0, 1000.0, 760.0)]);
            full.windows[0].active = true;
            for _ in 0..5_000 {
                p.update(&full, DT, &mut rng);
                assert_eq!(p.state, State::Ground);
            }
            p.mood = Mood::Break(1.0);
            p.rouse(&mut rng);
            let mut seen = std::collections::HashSet::new();
            for step in 0..9_000 {
                p.update(&w, DT, &mut rng);
                assert!(step < 100 || p.anim() != Anim::Sleep);
                seen.insert(p.act);
            }
            assert!(seen.contains(&Anim::Stretch) && seen.contains(&Anim::Walk), "seed {seed}: {seen:?}");
        }
    }

    /// Hours of random life: pets must stay finite, on screen, and see every edge.
    #[test]
    fn long_random_life_is_sane() {
        for seed in 1..20 {
            let mut rng = Rng::new(seed * 7919);
            let mut p = Pet::new(500.0, 0.0, 70.0, 40.0, [Travel::Leap, Travel::Fly, Travel::Teleport][seed as usize % 3]);
            let mut seen = std::collections::HashSet::new();
            let mut w = world(vec![win(1, 100.0, 300.0, 300.0, 200.0), win(2, 350.0, 200.0, 400.0, 300.0)]);
            for step in 0..100_000 {
                if step % 900 == 0 {
                    let i = rng.below(2);
                    w.windows[i].rect.x = rng.range(60.0, 500.0);
                    w.windows[i].rect.y = rng.range(80.0, 400.0);
                    w.windows.swap(0, 1);
                    w.windows[0].active = false;
                    w.windows[1].active = true;
                }
                p.update(&w, DT, &mut rng);
                assert!(p.x >= 0.0 && p.x <= 1000.0 && p.y <= 800.0 && p.y > -300.0, "{:?} {} {}", p.state, p.x, p.y);
                if let State::Border { edge, .. } = p.state {
                    seen.insert(edge);
                }
            }
            assert_eq!(seen.len(), 4, "seed {seed} saw only {seen:?}");
        }
    }
}
