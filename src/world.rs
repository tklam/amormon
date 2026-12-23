//! Geometry of the desktop: which windows exist, how they stack, and where a pet can stand.

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Rect { x, y, w, h }
    }
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }
    pub fn scaled(&self, k: f32) -> Rect {
        Rect::new(self.x * k, self.y * k, self.w * k, self.h * k)
    }
    /// The overlap of two rectangles, if there is any.
    pub fn intersect(&self, o: &Rect) -> Option<Rect> {
        let (x, y) = (self.x.max(o.x), self.y.max(o.y));
        let (r, b) = (self.right().min(o.right()), self.bottom().min(o.bottom()));
        (r > x && b > y).then(|| Rect::new(x, y, r - x, b - y))
    }
}

/// A side of a window. Pets walk the perimeter; clockwise is Top → Right → Bottom → Left.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Edge {
    Top,
    Right,
    Bottom,
    Left,
}

impl Edge {
    pub fn clockwise(self) -> Edge {
        match self {
            Edge::Top => Edge::Right,
            Edge::Right => Edge::Bottom,
            Edge::Bottom => Edge::Left,
            Edge::Left => Edge::Top,
        }
    }
    pub fn counter(self) -> Edge {
        self.clockwise().clockwise().clockwise()
    }
    pub fn len(self, r: &Rect) -> f32 {
        match self {
            Edge::Top | Edge::Bottom => r.w,
            _ => r.h,
        }
    }
    /// The point `s` pixels clockwise along this edge.
    pub fn point(self, r: &Rect, s: f32) -> (f32, f32) {
        match self {
            Edge::Top => (r.x + s, r.y),
            Edge::Right => (r.right(), r.y + s),
            Edge::Bottom => (r.right() - s, r.bottom()),
            Edge::Left => (r.x, r.bottom() - s),
        }
    }
    /// Unit vector pointing away from the window.
    pub fn outward(self) -> (f32, f32) {
        match self {
            Edge::Top => (0.0, -1.0),
            Edge::Right => (1.0, 0.0),
            Edge::Bottom => (0.0, 1.0),
            Edge::Left => (-1.0, 0.0),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Win {
    pub id: u64,
    pub rect: Rect,
    pub active: bool,
    pub fullscreen: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub full: Rect,
    /// The part not reserved by panels; its bottom is the ground.
    pub work: Rect,
}

/// Visible windows, bottom to top, plus the screens they are on.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct World {
    pub windows: Vec<Win>,
    pub screens: Vec<Screen>,
}

impl World {
    pub fn find(&self, id: u64) -> Option<usize> {
        self.windows.iter().position(|w| w.id == id)
    }

    pub fn active(&self) -> Option<u64> {
        self.windows.iter().find(|w| w.active).map(|w| w.id)
    }

    pub fn on_screen(&self, x: f32, y: f32) -> bool {
        self.screens.iter().any(|s| s.full.contains(x, y))
    }

    /// Can a pet `height` tall stand at `s` along this edge? The border must not be
    /// covered by a higher window and the pet's head must fit on a screen.
    pub fn foothold(&self, idx: usize, edge: Edge, s: f32, height: f32) -> bool {
        let r = &self.windows[idx].rect;
        let (px, py) = edge.point(r, s.clamp(1.0, (edge.len(r) - 1.0).max(1.0)));
        let (ox, oy) = edge.outward();
        let (ix, iy) = (px - ox, py - oy);
        self.on_screen(px + ox * height, py + oy * height)
            && !self.windows[idx + 1..].iter().any(|w| w.rect.contains(ix, iy))
    }

    /// First visible window top crossed when falling at `x` from `y0` down to `y1`.
    pub fn landing(&self, x: f32, y0: f32, y1: f32, height: f32) -> Option<(u64, f32)> {
        (0..self.windows.len())
            .filter(|&i| {
                let r = &self.windows[i].rect;
                x >= r.x && x < r.right() && r.y > y0 && r.y <= y1
            })
            .filter(|&i| self.foothold(i, Edge::Top, x - self.windows[i].rect.x, height))
            .min_by(|&a, &b| self.windows[a].rect.y.total_cmp(&self.windows[b].rect.y))
            .map(|i| (self.windows[i].id, x - self.windows[i].rect.x))
    }

    /// The screen a pet at (x, y) belongs to, or the nearest one.
    pub fn screen_at(&self, x: f32, y: f32) -> Option<&Screen> {
        let dist = |s: &Screen| {
            let r = &s.full;
            let dx = (r.x - x).max(x - (r.right() - 1.0)).max(0.0);
            let dy = (r.y - y).max(y - (r.bottom() - 1.0)).max(0.0);
            dx * dx + dy * dy
        };
        self.screens.iter().min_by(|a, b| dist(a).total_cmp(&dist(b)))
    }

    /// True where a fullscreen window (a film, a game) is showing.
    pub fn is_fullscreen_at(&self, x: f32, y: f32) -> bool {
        self.windows
            .iter()
            .rev()
            .find(|w| w.rect.contains(x, y))
            .is_some_and(|w| w.fullscreen)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn win(id: u64, x: f32, y: f32, w: f32, h: f32) -> Win {
        Win { id, rect: Rect::new(x, y, w, h), active: false, fullscreen: false }
    }
    pub fn world(windows: Vec<Win>) -> World {
        let full = Rect::new(0.0, 0.0, 1000.0, 800.0);
        World { windows, screens: vec![Screen { full, work: Rect { h: 760.0, ..full } }] }
    }

    #[test]
    fn perimeter_is_continuous_clockwise() {
        let r = Rect::new(10.0, 20.0, 300.0, 200.0);
        let mut e = Edge::Top;
        for _ in 0..4 {
            assert_eq!(e.point(&r, e.len(&r)), e.clockwise().point(&r, 0.0));
            assert_eq!(e.clockwise().counter(), e);
            e = e.clockwise();
        }
    }

    #[test]
    fn higher_windows_block_footholds_and_lower_ones_do_not() {
        let w = world(vec![win(1, 100.0, 300.0, 400.0, 200.0), win(2, 300.0, 200.0, 400.0, 300.0)]);
        assert!(w.foothold(0, Edge::Top, 50.0, 40.0));
        assert!(!w.foothold(0, Edge::Top, 250.0, 40.0));
        assert!(w.foothold(1, Edge::Top, 50.0, 40.0));
    }

    #[test]
    fn maximised_window_has_no_headroom() {
        let w = world(vec![win(1, 0.0, 0.0, 1000.0, 760.0)]);
        for e in [Edge::Top, Edge::Right, Edge::Left] {
            assert!(!w.foothold(0, e, 100.0, 40.0));
        }
    }

    #[test]
    fn landing_picks_the_first_visible_top() {
        let w = world(vec![
            win(1, 100.0, 500.0, 400.0, 100.0),
            win(2, 100.0, 300.0, 400.0, 100.0),
            win(3, 100.0, 250.0, 400.0, 100.0), // covers 2's title bar
        ]);
        assert_eq!(w.landing(200.0, 0.0, 700.0, 40.0), Some((3, 100.0)));
        assert_eq!(w.landing(200.0, 250.0, 700.0, 40.0), Some((1, 100.0)));
        assert_eq!(w.landing(900.0, 0.0, 700.0, 40.0), None);
    }

    #[test]
    fn fullscreen_only_counts_when_on_top() {
        let mut w = world(vec![win(1, 0.0, 0.0, 1000.0, 800.0), win(2, 100.0, 100.0, 50.0, 50.0)]);
        w.windows[0].fullscreen = true;
        assert!(w.is_fullscreen_at(500.0, 500.0));
        assert!(!w.is_fullscreen_at(120.0, 120.0));
    }
}
