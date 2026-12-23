//! X11 side: overlay windows for the pets, and window tracking on plain X11 desktops.

use crate::sprite::Image;
use crate::world::{Rect, Screen, Win, World};
use std::error::Error;
use x11rb::connection::Connection;
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::shape::{self, ConnectionExt as _};
use x11rb::protocol::xproto::*;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;
use x11rb::COPY_DEPTH_FROM_PARENT;

type Res<T> = Result<T, Box<dyn Error>>;

x11rb::atom_manager! {
    pub Atoms: AtomsCookie {
        _NET_CLIENT_LIST_STACKING,
        _NET_ACTIVE_WINDOW,
        _NET_CURRENT_DESKTOP,
        _NET_WM_DESKTOP,
        _NET_WORKAREA,
        _NET_FRAME_EXTENTS,
        _GTK_FRAME_EXTENTS,
        _NET_WM_STATE,
        _NET_WM_STATE_HIDDEN,
        _NET_WM_STATE_FULLSCREEN,
        _NET_WM_WINDOW_TYPE,
        _NET_WM_WINDOW_TYPE_DESKTOP,
        _NET_WM_WINDOW_TYPE_DOCK,
        _NET_WM_WINDOW_TYPE_NOTIFICATION,
    }
}

pub struct X {
    pub conn: std::sync::Arc<RustConnection>,
    pub root: Window,
    pub atoms: Atoms,
    depth: u8,
    visual: Visualid,
    colormap: Colormap,
    click_through: bool,
}

/// One overlay window: a pet or its speech bubble.
pub struct Overlay {
    pub win: Window,
    gc: Gcontext,
    size: (usize, usize),
    pos: (i32, i32),
    mapped: bool,
}

impl X {
    pub fn connect(click_through: bool) -> Res<X> {
        let (conn, n) = x11rb::connect(None)?;
        let screen = &conn.setup().roots[n];
        let root = screen.root;
        // With a compositor a 32-bit visual gives real transparency; the shape mask set in
        // `draw` cuts out the background without one.
        let argb = screen.allowed_depths.iter().find(|d| d.depth == 32).and_then(|d| {
            d.visuals.iter().find(|v| v.class == VisualClass::TRUE_COLOR && v.red_mask == 0xFF0000)
        });
        let (depth, visual) = argb.map_or((COPY_DEPTH_FROM_PARENT, screen.root_visual), |v| (32, v.visual_id));
        let real_depth = if depth == 0 { screen.root_depth } else { depth };
        let colormap = conn.generate_id()?;
        conn.create_colormap(ColormapAlloc::NONE, colormap, root, visual)?.check()?;
        let atoms = Atoms::new(&conn)?.reply()?;
        conn.shape_query_version()?.reply()?;
        Ok(X { conn: std::sync::Arc::new(conn), root, atoms, depth: real_depth, visual, colormap, click_through })
    }

    pub fn root_size(&self) -> Res<(f32, f32)> {
        let g = self.conn.get_geometry(self.root)?.reply()?;
        Ok((g.width as f32, g.height as f32))
    }

    pub fn overlay(&self) -> Res<Overlay> {
        let win = self.conn.generate_id()?;
        let aux = CreateWindowAux::new()
            .override_redirect(1)
            .background_pixel(0)
            .border_pixel(0)
            .colormap(self.colormap)
            .event_mask(EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE | EventMask::BUTTON_MOTION);
        self.conn
            .create_window(self.depth, win, self.root, -500, -500, 1, 1, 0, WindowClass::INPUT_OUTPUT, self.visual, &aux)?
            .check()?;
        self.conn.change_property8(PropMode::REPLACE, win, AtomEnum::WM_CLASS, AtomEnum::STRING, b"amormon\0amormon\0")?;
        self.conn.change_property32(
            PropMode::REPLACE,
            win,
            self.atoms._NET_WM_WINDOW_TYPE,
            AtomEnum::ATOM,
            &[self.atoms._NET_WM_WINDOW_TYPE_NOTIFICATION],
        )?;
        let gc = self.conn.generate_id()?;
        self.conn.create_gc(gc, win, &CreateGCAux::new())?;
        Ok(Overlay { win, gc, size: (0, 0), pos: (-500, -500), mapped: false })
    }

    /// Put `img` in the window. The picture becomes the window background, so the server
    /// repaints it by itself.
    pub fn draw(&self, o: &mut Overlay, img: &Image) -> Res<()> {
        let c = &*self.conn;
        let (w, h) = (img.w as u16, img.h as u16);
        if o.size != (img.w, img.h) {
            c.configure_window(o.win, &ConfigureWindowAux::new().width(w as u32).height(h as u32))?;
            o.size = (img.w, img.h);
        }
        let bytes: Vec<u8> = if c.setup().image_byte_order == ImageOrder::LSB_FIRST {
            img.px.iter().flat_map(|p| p.to_le_bytes()).collect()
        } else {
            img.px.iter().flat_map(|p| p.to_be_bytes()).collect()
        };
        let pix = c.generate_id()?;
        c.create_pixmap(self.depth, pix, o.win, w, h)?;
        c.put_image(ImageFormat::Z_PIXMAP, pix, o.gc, w, h, 0, 0, 0, self.depth, &bytes)?;
        c.change_window_attributes(o.win, &ChangeWindowAttributesAux::new().background_pixmap(pix))?;
        c.free_pixmap(pix)?;
        let mask = mask(img);
        c.shape_rectangles(shape::SO::SET, shape::SK::BOUNDING, ClipOrdering::YX_BANDED, o.win, 0, 0, &mask)?;
        let input: &[Rectangle] = if self.click_through { &[] } else { &mask };
        c.shape_rectangles(shape::SO::SET, shape::SK::INPUT, ClipOrdering::YX_BANDED, o.win, 0, 0, input)?;
        c.clear_area(false, o.win, 0, 0, 0, 0)?;
        Ok(())
    }

    pub fn place(&self, o: &mut Overlay, x: i32, y: i32) -> Res<()> {
        if o.pos != (x, y) {
            self.conn.configure_window(o.win, &ConfigureWindowAux::new().x(x).y(y))?;
            o.pos = (x, y);
        }
        if !o.mapped {
            self.conn.map_window(o.win)?;
            o.mapped = true;
            self.raise(o)?;
        }
        Ok(())
    }

    pub fn raise(&self, o: &Overlay) -> Res<()> {
        self.conn.configure_window(o.win, &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE))?;
        Ok(())
    }

    pub fn hide(&self, o: &mut Overlay) -> Res<()> {
        if o.mapped {
            self.conn.unmap_window(o.win)?;
            o.mapped = false;
        }
        Ok(())
    }

    pub fn destroy(&self, o: Overlay) -> Res<()> {
        self.conn.free_gc(o.gc)?;
        self.conn.destroy_window(o.win)?;
        Ok(())
    }

    /// Ask to hear about window changes, for `scan`.
    pub fn watch_root(&self) -> Res<()> {
        let mask = EventMask::PROPERTY_CHANGE | EventMask::STRUCTURE_NOTIFY;
        self.conn.change_window_attributes(self.root, &ChangeWindowAttributesAux::new().event_mask(mask))?.check()?;
        Ok(())
    }

    fn cardinals(&self, win: Window, prop: Atom, max: u32) -> Vec<u32> {
        self.conn
            .get_property(false, win, prop, AtomEnum::ANY, 0, max)
            .ok()
            .and_then(|c| c.reply().ok())
            .and_then(|r| r.value32().map(|v| v.collect()))
            .unwrap_or_default()
    }

    /// Read the window list a standard (EWMH) window manager publishes.
    pub fn scan(&self) -> Res<World> {
        let a = &self.atoms;
        let desktop = self.cardinals(self.root, a._NET_CURRENT_DESKTOP, 1).first().copied().unwrap_or(0);
        let active = self.cardinals(self.root, a._NET_ACTIVE_WINDOW, 1).first().copied();
        let mut world = World { windows: Vec::new(), screens: self.screens(desktop)? };
        for win in self.cardinals(self.root, a._NET_CLIENT_LIST_STACKING, 4096) {
            if let Some(w) = self.client(win, desktop, active) {
                world.windows.push(w);
            }
        }
        Ok(world)
    }

    /// `None` if the window is hidden, elsewhere, not a normal window, or already gone.
    fn client(&self, win: Window, desktop: u32, active: Option<u32>) -> Option<Win> {
        let a = &self.atoms;
        let mask = EventMask::PROPERTY_CHANGE | EventMask::STRUCTURE_NOTIFY;
        self.conn.change_window_attributes(win, &ChangeWindowAttributesAux::new().event_mask(mask)).ok()?;
        let on = self.cardinals(win, a._NET_WM_DESKTOP, 1).first().copied().unwrap_or(desktop);
        let state = self.cardinals(win, a._NET_WM_STATE, 32);
        let kind = self.cardinals(win, a._NET_WM_WINDOW_TYPE, 8);
        if (on != desktop && on != u32::MAX)
            || state.contains(&a._NET_WM_STATE_HIDDEN)
            || kind.contains(&a._NET_WM_WINDOW_TYPE_DESKTOP)
            || kind.contains(&a._NET_WM_WINDOW_TYPE_DOCK)
        {
            return None;
        }
        let g = self.conn.get_geometry(win).ok()?.reply().ok()?;
        let p = self.conn.translate_coordinates(win, self.root, 0, 0).ok()?.reply().ok()?;
        let mut r = Rect::new(p.dst_x as f32, p.dst_y as f32, g.width as f32, g.height as f32);
        // left, right, top, bottom: decorations grow the window, client-side shadows shrink it
        let mut grow = |e: Vec<u32>, k: f32| {
            if let [l, rt, t, b] = e[..] {
                let (l, rt, t, b) = (l as f32 * k, rt as f32 * k, t as f32 * k, b as f32 * k);
                r = Rect::new(r.x - l, r.y - t, r.w + l + rt, r.h + t + b);
            }
        };
        grow(self.cardinals(win, a._NET_FRAME_EXTENTS, 4), 1.0);
        grow(self.cardinals(win, a._GTK_FRAME_EXTENTS, 4), -1.0);
        Some(Win {
            id: win as u64,
            rect: r,
            active: active == Some(win),
            fullscreen: state.contains(&a._NET_WM_STATE_FULLSCREEN),
        })
    }

    pub fn screens(&self, desktop: u32) -> Res<Vec<Screen>> {
        let (w, h) = self.root_size()?;
        let areas = self.cardinals(self.root, self.atoms._NET_WORKAREA, 256);
        let work = match areas.get(desktop as usize * 4..desktop as usize * 4 + 4) {
            Some(&[x, y, w, h]) => Rect::new(x as f32, y as f32, w as f32, h as f32),
            _ => Rect::new(0.0, 0.0, w, h),
        };
        let monitors = self.conn.randr_get_monitors(self.root, true).ok().and_then(|c| c.reply().ok());
        let mut full: Vec<Rect> = monitors
            .iter()
            .flat_map(|m| &m.monitors)
            .map(|m| Rect::new(m.x as f32, m.y as f32, m.width as f32, m.height as f32))
            .collect();
        if full.is_empty() {
            full.push(Rect::new(0.0, 0.0, w, h));
        }
        Ok(full.into_iter().map(|f| Screen { full: f, work: f.intersect(&work).unwrap_or(f) }).collect())
    }
}

/// The solid parts of an image as rectangles, one per horizontal run.
fn mask(img: &Image) -> Vec<Rectangle> {
    let mut out = Vec::new();
    for (y, row) in img.px.chunks(img.w).enumerate() {
        let mut x = 0;
        while x < row.len() {
            let len = row[x..].iter().take_while(|p| *p >> 24 > 0).count();
            if len > 0 {
                out.push(Rectangle { x: x as i16, y: y as i16, width: len as u16, height: 1 });
            }
            x += len.max(1);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mask_covers_exactly_the_solid_pixels() {
        let s = 0xFF00_0000;
        let img = Image { w: 4, h: 2, px: vec![s, s, 0, s, 0, 0, 0, 0] };
        let m: Vec<_> = mask(&img).iter().map(|r| (r.x, r.y, r.width)).collect();
        assert_eq!(m, [(0, 0, 2), (3, 0, 1)]);
    }
}
