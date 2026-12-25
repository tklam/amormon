//! Window tracking on KDE Plasma (Wayland or X11) through a small KWin script, plus the
//! D-Bus service that keeps one instance running and answers `amormon --quit`.

use crate::world::{Rect, Screen, Win, World};
use crate::Msg;
use std::error::Error;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use zbus::blocking::{connection, Connection};

const SERVICE: &str = "org.amormon.Amormon";
const PLUGIN: &str = "amormon";

struct Service {
    tx: Sender<Msg>,
}

#[zbus::interface(name = "org.amormon.Amormon")]
impl Service {
    fn update(&self, data: &str) {
        match parse(data) {
            Some(r) => drop(self.tx.send(Msg::Kwin(r))),
            None => eprintln!("amormon: could not understand KWin's report"),
        }
    }
    fn evolve(&self) {
        let _ = self.tx.send(Msg::Evolve);
    }
    /// Start the pomodoro timer, or stop it.
    fn pomodoro(&self) {
        let _ = self.tx.send(Msg::Pomodoro);
    }
    /// Have a character say something; start with "@name " to choose who.
    fn say(&self, text: &str) {
        let _ = self.tx.send(Msg::Say(crate::script::clean(text)));
    }
    fn quit(&self) {
        let _ = self.tx.send(Msg::Quit);
    }
}

/// KWin's report, in logical pixels.
#[derive(Debug, PartialEq)]
pub struct Report {
    pub desktop: Rect,
    pub world: World,
}

impl Report {
    /// XWayland may use a finer grid than KWin's logical one; convert to its pixels.
    pub fn in_x_pixels(mut self, root_width: f32) -> World {
        let k = if self.desktop.w > 0.0 { root_width / self.desktop.w } else { 1.0 };
        for s in &mut self.world.screens {
            *s = Screen { full: s.full.scaled(k), work: s.work.scaled(k) };
        }
        for w in &mut self.world.windows {
            w.rect = w.rect.scaled(k);
        }
        self.world
    }
}

fn parse(data: &str) -> Option<Report> {
    let mut r = Report { desktop: Rect::default(), world: World::default() };
    let rect = |f: &[&str]| -> Option<Rect> {
        let n: Vec<f32> = f.iter().map(|s| s.parse().ok().filter(|v: &f32| v.is_finite())).collect::<Option<_>>()?;
        Some(Rect::new(*n.first()?, *n.get(1)?, *n.get(2)?, *n.get(3)?))
    };
    for line in data.lines() {
        let f: Vec<&str> = line.split(' ').collect();
        match (f[0], f.len()) {
            ("V", 5) => r.desktop = rect(&f[1..5])?,
            ("S", 9) => r.world.screens.push(Screen { full: rect(&f[1..5])?, work: rect(&f[5..9])? }),
            ("W", 8) => {
                let mut h = std::collections::hash_map::DefaultHasher::new();
                f[1].hash(&mut h);
                r.world.windows.push(Win {
                    id: h.finish(),
                    rect: rect(&f[2..6])?,
                    active: f[6] == "1",
                    fullscreen: f[7] == "1",
                });
            }
            _ => return None,
        }
    }
    Some(r)
}

pub struct Bus {
    conn: Connection,
    script: Option<PathBuf>,
}

pub enum BusError {
    AlreadyRunning,
    Unavailable(String),
}

impl Bus {
    pub fn open(tx: Sender<Msg>) -> Result<Bus, BusError> {
        let build = || -> zbus::Result<Connection> {
            connection::Builder::session()?
                .serve_at("/", Service { tx })?
                // Refuse to start twice, instead of taking over from the first instance.
                .allow_name_replacements(false)
                .replace_existing_names(false)
                .name(SERVICE)?
                .build()
        };
        match build() {
            Ok(conn) => Ok(Bus { conn, script: None }),
            Err(zbus::Error::NameTaken) => Err(BusError::AlreadyRunning),
            Err(e) => Err(BusError::Unavailable(e.to_string())),
        }
    }

    fn scripting<R>(&self, method: &str, args: &(impl serde::Serialize + zbus::zvariant::DynamicType)) -> zbus::Result<R>
    where
        R: for<'d> zbus::zvariant::DynamicDeserialize<'d>,
    {
        let reply = self.conn.call_method(Some("org.kde.KWin"), "/Scripting", Some("org.kde.kwin.Scripting"), method, args)?;
        reply.body().deserialize()
    }

    /// Install the reporting script into the running KWin.
    pub fn start_kwin_script(&mut self) -> Result<(), Box<dyn Error>> {
        // A previous run that was killed may have left its script behind.
        let _: bool = self.scripting("unloadScript", &(PLUGIN,))?;
        let dir = std::env::var_os("XDG_RUNTIME_DIR").ok_or("XDG_RUNTIME_DIR is not set")?;
        let path = PathBuf::from(dir).join("amormon-kwin.js");
        std::fs::write(&path, include_str!("kwin.js"))?;
        self.script = Some(path.clone());
        let id: i32 = self.scripting("loadScript", &(path.to_str().ok_or("odd runtime path")?, PLUGIN))?;
        if id < 0 {
            return Err("KWin refused the script".into());
        }
        let _: () = self.scripting("start", &())?;
        Ok(())
    }
}

impl Drop for Bus {
    fn drop(&mut self) {
        if let Some(path) = &self.script {
            let _: zbus::Result<bool> = self.scripting("unloadScript", &(PLUGIN,));
            let _ = std::fs::remove_file(path);
        }
    }
}

/// Send "Quit", "Evolve", "Pomodoro" or, with its text, "Say" to a running instance.
pub fn tell_running(what: &str, text: Option<&str>) -> Result<(), Box<dyn Error>> {
    let bus = Connection::session()?;
    match text {
        Some(t) => bus.call_method(Some(SERVICE), "/", Some(SERVICE), what, &(t,))?,
        None => bus.call_method(Some(SERVICE), "/", Some(SERVICE), what, &())?,
    };
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_parse_and_scale() {
        let r = parse("V 0 0 1000 500\nS 0 0 1000 500 0 0 1000 460\nW {ab-1} 10.5 20 300 200 1 0").unwrap();
        let w = r.in_x_pixels(2000.0);
        assert_eq!(w.screens[0].work.bottom(), 920.0);
        assert_eq!(w.windows[0].rect, Rect::new(21.0, 40.0, 600.0, 400.0));
        assert!(w.windows[0].active && !w.windows[0].fullscreen);
    }

    #[test]
    fn garbage_is_rejected() {
        for bad in ["W x 1 2 3", "S 1 2 3 4 5 6 7 nan", "hello", "V a b c d"] {
            assert_eq!(parse(bad), None, "{bad}");
        }
    }
}
