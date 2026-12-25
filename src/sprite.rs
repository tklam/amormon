//! Character packs: loading, recolouring and orienting sprites.

use crate::pet::{Anim, Travel};
use crate::world::Edge;
use include_dir::{include_dir, Dir};
use serde::Deserialize;
use std::collections::HashMap;
use std::error::Error;
use std::path::PathBuf;

static BUILTIN: Dir = include_dir!("$CARGO_MANIFEST_DIR/assets/packs");

/// Premultiplied ARGB pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u32>,
}

impl Image {
    fn map(w: usize, h: usize, f: impl Fn(usize, usize) -> u32) -> Self {
        let px = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| f(x, y)).collect();
        Image { w, h, px }
    }

    pub fn flipped(&self) -> Image {
        Image::map(self.w, self.h, |x, y| self.px[y * self.w + self.w - 1 - x])
    }

    /// Turn the sprite so its feet point at the window it stands on.
    pub fn standing_on(&self, edge: Edge) -> Image {
        let (w, h) = (self.w, self.h);
        match edge {
            Edge::Top => self.clone(),
            Edge::Right => Image::map(h, w, |x, y| self.px[(h - 1 - x) * w + y]),
            Edge::Bottom => Image::map(w, h, |x, y| self.px[(h - 1 - y) * w + w - 1 - x]),
            Edge::Left => Image::map(h, w, |x, y| self.px[x * w + w - 1 - y]),
        }
    }

    /// Blend towards white: `step` of `steps`.
    pub fn whitened(mut self, step: u8, steps: u8) -> Image {
        for p in &mut self.px {
            let a = *p >> 24;
            let mix = |shift: u32| {
                let c = *p >> shift & 255;
                (c + a.saturating_sub(c) * step as u32 / steps as u32) << shift
            };
            *p = a << 24 | mix(16) | mix(8) | mix(0);
        }
        self
    }

    /// The same picture moved up by `n` pixels on a canvas that much taller.
    fn raised(&self, n: usize, room: usize) -> Image {
        Image::map(self.w, self.h + room, |x, y| {
            (y + n).checked_sub(room).filter(|&y| y < self.h).map_or(0, |y| self.px[y * self.w + x])
        })
    }

    /// Drawn out to `percent` of its height, feet in place, with `room` more pixels above.
    fn stretched(&self, percent: usize, room: usize) -> Image {
        let floor = self.px.iter().rposition(|p| *p != 0).map_or(self.h, |i| i / self.w + 1);
        Image::map(self.w, floor + room, |x, y| {
            let up = (floor + room - 1 - y) * 100 / percent;
            if up < floor { self.px[(floor - 1 - up) * self.w + x] } else { 0 }
        })
    }

    pub fn scaled(&self, k: usize) -> Image {
        Image::map(self.w * k, self.h * k, |x, y| self.px[y / k * self.w + x / k])
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    name: String,
    title: String,
    license: String,
    /// A text file in the pack naming the artists.
    credits: Option<String>,
    /// The people to thank for it.
    #[serde(default)]
    thanks: Vec<String>,
    source: Option<String>,
    #[serde(default)]
    strip_translucent: bool,
    #[serde(default)]
    team_color: bool,
    character: Vec<CharacterDef>,
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct CharacterDef {
    name: String,
    speed: f32,
    /// Heading to list it under; evolved forms are listed with their first form.
    category: Option<String>,
    /// Flies between windows and flutters down, instead of leaping and falling.
    #[serde(default)]
    flies: bool,
    /// Vanishes and reappears, instead of leaping.
    #[serde(default)]
    teleports: bool,
    /// Forms this character can turn into; one is picked at random.
    #[serde(default)]
    evolves: Vec<String>,
    /// Lines of its own, said now and then instead of a tip.
    #[serde(default)]
    says: Vec<String>,
    /// Opaque colours to remove, as "RRGGBB".
    #[serde(default)]
    strip_colors: Vec<String>,
    anims: HashMap<String, AnimDef>,
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct AnimDef {
    frames: String,
    ms: u32,
    /// Bounce this many pixels high, to give a still picture some life.
    #[serde(default)]
    hop: usize,
}

enum Source {
    Builtin(&'static str),
    Disk(PathBuf),
}

impl Source {
    fn read(&self, path: &str) -> Result<Vec<u8>, Box<dyn Error>> {
        match self {
            Source::Builtin(pack) => BUILTIN
                .get_file(format!("{pack}/{path}"))
                .map(|f| f.contents().to_vec())
                .ok_or_else(|| format!("missing built-in file {pack}/{path}").into()),
            Source::Disk(dir) => {
                let p = dir.join(path);
                std::fs::read(&p).map_err(|e| format!("{}: {e}", p.display()).into())
            }
        }
    }
}

pub struct Pack {
    manifest: Manifest,
    source: Source,
}

/// Where users can drop packs of their own.
pub fn user_pack_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/share")))
        .map(|d| d.join("amormon/packs"))
}

/// Built-in packs, then the user's. A broken user pack is reported and skipped.
pub fn load_packs() -> Vec<Pack> {
    let mut sources: Vec<Source> = BUILTIN
        .dirs()
        .filter_map(|d| d.path().to_str().map(Source::Builtin))
        .collect();
    if let Some(entries) = user_pack_dir().and_then(|d| std::fs::read_dir(d).ok()) {
        sources.extend(entries.flatten().map(|e| e.path()).filter(|p| p.is_dir()).map(Source::Disk));
    }
    let load = |source: Source| -> Result<Pack, Box<dyn Error>> {
        let manifest: Manifest = toml::from_str(&String::from_utf8(source.read("pack.toml")?)?)?;
        for c in &manifest.character {
            if let Some(e) = c.evolves.iter().find(|e| !manifest.character.iter().any(|o| o.name == **e)) {
                return Err(format!("{}: {} evolves into unknown '{e}'", manifest.name, c.name).into());
            }
        }
        Ok(Pack { manifest, source })
    };
    sources
        .into_iter()
        .filter_map(|s| load(s).map_err(|e| eprintln!("amormon: skipping pack: {e}")).ok())
        .collect()
}

/// Every character by the work it comes from and by category, evolved forms beside the
/// one they grow from.
pub fn catalogue(packs: &[Pack]) -> String {
    let categories = packs.iter().flat_map(|p| p.first_forms().map(|n| p.category(n)));
    let width = categories.map(|c| c.chars().count()).max().unwrap_or(0);
    let mut out = Vec::new();
    for p in packs {
        out.push(format!("  {} - from {}:", p.manifest.name, p.manifest.title));
        let mut groups: Vec<(&str, Vec<String>)> = Vec::new();
        for name in p.first_forms() {
            let category = p.category(name);
            let family = p.family(name);
            let i = groups.iter().position(|g| g.0 == category).unwrap_or_else(|| {
                groups.push((category, Vec::new()));
                groups.len() - 1
            });
            let lines = &mut groups[i].1;
            // Characters that never evolve share a line.
            let single = |f: &str| !f.contains('>');
            match lines.iter_mut().find(|l| single(l) && single(&family)) {
                Some(line) => *line = format!("{line}, {family}"),
                None => lines.push(family),
            }
        }
        for (category, families) in groups {
            for (i, family) in families.iter().enumerate() {
                let heading = if i == 0 { category } else { "" };
                out.push(format!("    {heading:width$}  {family}"));
            }
        }
    }
    out.join("\n")
}

/// A thank-you to everybody whose art is in the packs.
pub fn thanks(packs: &[Pack]) -> String {
    let mut out = String::from("With heartfelt thanks to everyone who drew these characters and shared them freely:");
    for m in packs.iter().map(|p| &p.manifest).filter(|m| !m.thanks.is_empty()) {
        out += &format!("\n\n  {}", m.title);
        let mut line = String::new();
        for (i, name) in m.thanks.iter().enumerate() {
            let item = if i + 1 < m.thanks.len() { format!("{name}, ") } else { name.clone() };
            if line.is_empty() || line.chars().count() + item.trim_end().chars().count() > 74 {
                out += line.trim_end();
                out += "\n    ";
                line.clear();
            }
            line += &item;
        }
        out += &line;
    }
    out + "\n\nAnd to the authors of KDE's AMOR, who had the idea first. Thank you!"
}

impl Pack {
    /// Where the art comes from, its licence and its artists.
    pub fn credits(&self) -> String {
        let m = &self.manifest;
        let mut text = format!("{}
Licence: {}
", m.title, m.license);
        if let Some(source) = &m.source {
            text += &format!("Source: {source}
");
        }
        if let Some(file) = &m.credits {
            match self.source.read(file) {
                Ok(bytes) => text += &format!("
{}", String::from_utf8_lossy(&bytes)),
                Err(e) => text += &format!("(credits unavailable: {e})
"),
            }
        }
        text
    }
    pub fn characters(&self) -> impl Iterator<Item = &str> {
        self.manifest.character.iter().map(|c| c.name.as_str())
    }

    /// Characters that are nobody's evolved form: the ones to start with.
    pub fn first_forms(&self) -> impl Iterator<Item = &str> {
        let all = &self.manifest.character;
        self.characters().filter(|n| !all.iter().any(|c| c.evolves.iter().any(|e| e == n)))
    }

    /// Whether `group` means this pack or the category `name` is in.
    pub fn in_group(&self, name: &str, group: &str) -> bool {
        self.manifest.name.eq_ignore_ascii_case(group) || self.category(name).eq_ignore_ascii_case(group)
    }

    pub fn category(&self, name: &str) -> &str {
        let def = self.manifest.character.iter().find(|c| c.name == name);
        def.and_then(|c| c.category.as_deref()).unwrap_or("Other")
    }

    /// What `name` can turn into.
    pub fn evolutions(&self, name: &str) -> &[String] {
        self.manifest.character.iter().find(|c| c.name == name).map_or(&[], |c| &c.evolves)
    }

    /// What only `name` says.
    pub fn lines(&self, name: &str) -> &[String] {
        self.manifest.character.iter().find(|c| c.name == name).map_or(&[], |c| &c.says)
    }

    /// How many evolutions `name` is away from its first form.
    pub fn level(&self, name: &str) -> u32 {
        let mut name = name;
        // Bounded, in case a pack evolves in circles.
        for level in 0..8 {
            match self.manifest.character.iter().find(|c| c.evolves.iter().any(|e| e == name)) {
                Some(parent) => name = &parent.name,
                None => return level,
            }
        }
        8
    }

    /// The whole family tree from `name` on, for `--list`.
    pub fn family(&self, name: &str) -> String {
        fn grow(p: &Pack, name: &str, depth: usize) -> String {
            let next: Vec<String> = p.evolutions(name).iter().map(|e| grow(p, e, depth + 1)).collect();
            match next.len() {
                _ if depth > 8 => name.into(), // a loop: somebody's idea of immortality
                0 => name.into(),
                1 => format!("{name} > {}", next[0]),
                _ => format!("{name} > ({})", next.join(" | ")),
            }
        }
        grow(self, name, 0)
    }

    /// Load a character with its team-coloured parts painted in `team`.
    pub fn load(&self, name: &str, team: u32) -> Result<Character, Box<dyn Error>> {
        let def = self.manifest.character.iter().find(|c| c.name == name).ok_or("no such character")?;
        let strip: Vec<u32> = def
            .strip_colors
            .iter()
            .map(|c| u32::from_str_radix(c, 16).map_err(|_| format!("{name}: bad colour '{c}'")))
            .collect::<Result<_, _>>()?;
        let mut raw = HashMap::new();
        for (key, a) in &def.anims {
            let anim = match key.as_str() {
                "walk" => Anim::Walk,
                "stand" => Anim::Stand,
                "idle" => Anim::Idle,
                "sleep" => Anim::Sleep,
                "held" => Anim::Held,
                "attack" => Anim::Attack,
                "fly" => Anim::Fly,
                "blink" => Anim::Blink,
                "stretch" => Anim::Stretch,
                other => return Err(format!("{name}: unknown animation '{other}'").into()),
            };
            let mut frames = Vec::new();
            for path in expand(&a.frames)? {
                let mut img = decode(&self.source.read(&path)?).map_err(|e| format!("{path}: {e}"))?;
                for p in &mut img.px {
                    let shadow = self.manifest.strip_translucent && *p >> 24 != 255;
                    if shadow || strip.contains(&(*p & 0xFFFFFF)) {
                        *p = 0;
                    } else if self.manifest.team_color {
                        *p = recolor(*p, team);
                    }
                }
                frames.push(img);
            }
            if a.hop > 0 {
                let h = a.hop.min(32);
                let arc = [0, h * 3 / 4, h, h * 3 / 4];
                let n = frames.len().next_multiple_of(arc.len());
                frames = (0..n).map(|i| frames[i % frames.len()].raised(arc[i % arc.len()], h)).collect();
            }
            raw.insert(anim, (frames, a.ms.max(10)));
        }
        if !raw.contains_key(&Anim::Walk) || !raw.contains_key(&Anim::Stand) {
            return Err(format!("{name}: needs at least 'walk' and 'stand' animations").into());
        }
        if !raw.contains_key(&Anim::Stretch) {
            // No yoga lessons? Reach up high and sink down low.
            let still = &raw[&Anim::Stand].0[0];
            let room = still.h / 5;
            let frames = [100, 106, 112, 116, 112, 100, 90, 90].map(|p| still.stretched(p, room));
            raw.insert(Anim::Stretch, (frames.into(), 250));
        }
        let travel = match (def.flies, def.teleports) {
            (true, true) => return Err(format!("{name}: cannot both fly and teleport").into()),
            (true, false) => Travel::Fly,
            (false, true) => Travel::Teleport,
            (false, false) => Travel::Leap,
        };
        Ok(Character::new(name, def.speed, travel, raw))
    }
}

/// Expand one `{a..b}` range: `run{1..3}.png` → `run1.png`, `run2.png`, `run3.png`.
fn expand(pattern: &str) -> Result<Vec<String>, String> {
    let Some((head, rest)) = pattern.split_once('{') else { return Ok(vec![pattern.into()]) };
    let bad = || format!("bad frame range in '{pattern}'");
    let (range, tail) = rest.split_once('}').ok_or_else(bad)?;
    let (a, b) = range.split_once("..").ok_or_else(bad)?;
    let (a, b): (u32, u32) = (a.parse().map_err(|_| bad())?, b.parse().map_err(|_| bad())?);
    if a > b || b - a > 200 {
        return Err(bad());
    }
    Ok((a..=b).map(|i| format!("{head}{i}{tail}")).collect())
}

fn decode(bytes: &[u8]) -> Result<Image, Box<dyn Error>> {
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut reader = dec.read_info()?;
    let mut buf = vec![0; reader.output_buffer_size().ok_or("image too large")?];
    let info = reader.next_frame(&mut buf)?;
    let (w, h) = (info.width as usize, info.height as usize);
    if w > 512 || h > 512 {
        return Err("sprites may be at most 512×512".into());
    }
    let n = info.color_type.samples();
    let px = buf[..info.buffer_size()]
        .chunks_exact(n)
        .map(|c| {
            let (r, g, b, a) = if n == 2 { (c[0], c[0], c[0], c[1]) } else { (c[0], c[1], c[2], c[3]) };
            let m = |v: u8| v as u32 * a as u32 / 255;
            (a as u32) << 24 | m(r) << 16 | m(g) << 8 | m(b)
        })
        .collect();
    Ok(Image { w, h, px })
}

/// The magentas Wesnoth artists use to mark team-coloured areas.
const TEAM_MAGENTA: [u32; 19] = [
    0xF49AC1, 0x3F0016, 0x55002A, 0x690039, 0x7B0045, 0x8C0051, 0x9E005D, 0xB10069, 0xC30074, 0xD6007F,
    0xEC008C, 0xEE3D96, 0xEF5BA1, 0xF172A9, 0xF287B0, 0xF6ADCD, 0xF8C1D9, 0xFAD5E5, 0xFDE9F1,
];

pub const TEAM_COLORS: [u32; 6] = [0xE02020, 0x3A5FD0, 0x3FA64A, 0x9A35B0, 0xF08010, 0x25B0A8];

/// Swap a marker magenta for the same brightness of `team`; leave other pixels alone.
fn recolor(p: u32, team: u32) -> u32 {
    let rgb = p & 0xFFFFFF;
    if p >> 24 != 255 || !TEAM_MAGENTA.contains(&rgb) {
        return p;
    }
    let avg = |c: u32| ((c >> 16 & 255) + (c >> 8 & 255) + (c & 255)) as f32 / 3.0;
    let (v, reference) = (avg(rgb), avg(TEAM_MAGENTA[0]));
    let mix = |shift: u32| {
        let t = (team >> shift & 255) as f32;
        let c = if v <= reference {
            t * v / reference
        } else {
            let k = (255.0 - v) / (255.0 - reference);
            t * k + 255.0 * (1.0 - k)
        };
        (c.round() as u32).min(255) << shift
    };
    0xFF00_0000 | mix(16) | mix(8) | mix(0)
}

pub struct Character {
    pub name: String,
    pub speed: f32,
    pub travel: Travel,
    /// How tall it stands, not counting raised axes.
    pub body: usize,
    anims: HashMap<Anim, (Vec<Image>, u32)>,
}

impl Character {
    /// Crop every frame to one box with the feet centred on its bottom edge.
    fn new(name: &str, speed: f32, travel: Travel, raw: HashMap<Anim, (Vec<Image>, u32)>) -> Self {
        let solid = |img: &Image, x: usize, y: usize| img.px[y * img.w + x] >> 24 > 127;
        // The ground line is shared by an animation, so a run cycle keeps its bounce.
        let mut floors = HashMap::new();
        let (mut half, mut tall, mut body) = (1, 1, 1);
        for (anim, (frames, _)) in &raw {
            let rows = |img: &Image| (0..img.h).filter(|&y| (0..img.w).any(|x| solid(img, x, y))).collect::<Vec<_>>();
            let floor = frames.iter().filter_map(|f| rows(f).last().map(|y| y + 1)).max().unwrap_or(1);
            let top = frames.iter().filter_map(|f| rows(f).first().copied()).min().unwrap_or(0);
            tall = tall.max(floor.saturating_sub(top));
            if *anim == Anim::Stand {
                body = floor.saturating_sub(top).max(1);
            }
            floors.insert(*anim, floor);
            for f in frames {
                for x in (0..f.w).filter(|&x| (0..f.h).any(|y| solid(f, x, y))) {
                    half = half.max((f.w / 2).abs_diff(x) + 1);
                }
            }
        }
        let (w, h) = (half * 2, tall);
        let crop = |img: &Image, floor: usize| {
            Image::map(w, h, |x, y| {
                let sx = (x + img.w / 2).checked_sub(half);
                let sy = (y + floor).checked_sub(h);
                match (sx, sy) {
                    (Some(sx), Some(sy)) if sx < img.w && sy < floor.min(img.h) => img.px[sy * img.w + sx],
                    _ => 0,
                }
            })
        };
        let anims = raw
            .iter()
            .map(|(a, (frames, ms))| (*a, (frames.iter().map(|f| crop(f, floors[a])).collect(), *ms)))
            .collect();
        Character { name: name.into(), speed, travel, body, anims }
    }

    /// Which picture to show: the animation that will really play, and the frame in it.
    pub fn frame(&self, anim: Anim, time: f32) -> (Anim, usize) {
        let anim = if self.anims.contains_key(&anim) { anim } else { Anim::Stand };
        let (frames, ms) = &self.anims[&anim];
        (anim, (time * 1000.0) as usize / *ms as usize % frames.len())
    }

    /// How long one blow takes: whole swings, at least half a second.
    pub fn blow_length(&self) -> f32 {
        let swing = self.anims.get(&Anim::Attack).map_or(0.6, |(f, ms)| f.len() as f32 * *ms as f32 / 1000.0);
        swing * (0.5 / swing).ceil().max(1.0)
    }

    pub fn image(&self, key: (Anim, usize)) -> &Image {
        &self.anims[&key.0].0[key.1]
    }

    /// Whether the art itself shows sleep, or a speech bubble must.
    pub fn can_sleep(&self) -> bool {
        self.anims.contains_key(&Anim::Sleep)
    }
}

const BUBBLE_COLS: usize = 26;
/// An empty box, for letters the font does not have.
const UNKNOWN: [u8; 8] = [0x7E, 0x42, 0x42, 0x42, 0x42, 0x42, 0x7E, 0];

/// A speech bubble with word-wrapped text.
pub fn bubble(text: &str, k: usize) -> Image {
    use font8x8::UnicodeFonts;
    let mut lines = vec![String::new()];
    // Web addresses and the like may be longer than a line: break them.
    let words = text.split_whitespace().flat_map(|w| {
        let chars: Vec<char> = w.chars().collect();
        chars.chunks(BUBBLE_COLS).map(|c| c.iter().collect::<String>()).collect::<Vec<_>>()
    });
    for word in words {
        let last = lines.last_mut().unwrap();
        if last.is_empty() {
            *last = word;
        } else if last.chars().count() + 1 + word.chars().count() <= BUBBLE_COLS {
            last.push(' ');
            last.push_str(&word);
        } else {
            lines.push(word);
        }
    }
    let cols = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0);
    let (w, h) = (cols * 8 + 12, lines.len() * 10 + 10);
    let mut img = Image::map(w, h, |x, y| {
        let (dx, dy) = (x.min(w - 1 - x), y.min(h - 1 - y));
        match dx + dy {
            0..=2 => 0,
            3 => 0xFF20_2020,
            _ if dx == 0 || dy == 0 => 0xFF20_2020,
            _ => 0xFFFF_FBE0,
        }
    });
    for (row, line) in lines.iter().enumerate() {
        for (col, ch) in line.chars().enumerate() {
            let glyph = font8x8::BASIC_FONTS.get(ch).or_else(|| font8x8::LATIN_FONTS.get(ch)).unwrap_or(UNKNOWN);
            for (gy, bits) in glyph.iter().enumerate() {
                for gx in (0..8).filter(|gx| bits >> gx & 1 == 1) {
                    img.px[(6 + row * 10 + gy) * w + 6 + col * 8 + gx] = 0xFF20_2020;
                }
            }
        }
    }
    img.scaled(k)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pet::STRETCH;

    #[test]
    fn every_builtin_character_loads_and_stands_on_its_feet() {
        let packs: Vec<Pack> = load_packs().into_iter().filter(|p| matches!(p.source, Source::Builtin(_))).collect();
        assert_eq!(packs.len(), 5);
        for (pack, name) in packs.iter().flat_map(|p| p.characters().map(move |c| (p, c))) {
            let c = pack.load(name, TEAM_COLORS[0]).unwrap();
            assert!(c.travel != Travel::Fly || c.anims.contains_key(&Anim::Fly), "{name} has no wings");
            assert!(c.travel != Travel::Teleport || c.anims.contains_key(&Anim::Blink), "{name} cannot vanish");
            assert!((16..=90).contains(&c.body), "{name} is {} tall", c.body);
            for (anim, (frames, ms)) in &c.anims {
                let loops = STRETCH * 1000.0 / (frames.len() as u32 * ms) as f32;
                assert!(*anim != Anim::Stretch || loops.fract() == 0.0, "{name} is cut short");
                let foot = |f: &Image| f.px[(f.h - 1) * f.w..].iter().any(|p| p >> 24 == 255);
                assert!(frames.iter().any(foot), "{name} {anim:?} floats");
                for p in frames.iter().flat_map(|f| &f.px) {
                    assert!(*p == 0 || p >> 24 == 255, "translucent pixel left in {name}");
                    if !pack.manifest.team_color {
                        continue;
                    }
                    assert!(!TEAM_MAGENTA[8..11].contains(&(p & 0xFFFFFF)), "magenta left in {name}");
                    assert!(name != "skeleton" || p & 0xFFFFFF != 0x283028, "solid shadow left");
                }
            }
        }
    }

    #[test]
    fn rotation_puts_feet_against_the_window() {
        // 2×3 sprite: head row 1 1, body 2 3, feet 4 5
        let img = Image { w: 2, h: 3, px: vec![1, 1, 2, 3, 4, 5] };
        let r = img.standing_on(Edge::Right); // window is to the left
        assert_eq!((r.w, r.h, r.px), (3, 2, vec![4, 2, 1, 5, 3, 1]));
        let l = img.standing_on(Edge::Left); // window is to the right
        assert_eq!((l.w, l.h, l.px), (3, 2, vec![1, 3, 5, 1, 2, 4]));
        assert_eq!(img.standing_on(Edge::Bottom).px, vec![5, 4, 3, 2, 1, 1]);
    }

    #[test]
    fn everyone_can_evolve_and_every_form_is_reachable() {
        let packs = load_packs();
        let p = packs.iter().find(|p| p.manifest.name == "wesnoth").unwrap();
        let mut reached: Vec<&str> = p.first_forms().collect();
        assert_eq!(reached, ["dwarf", "elf", "saurian", "skeleton", "goblin", "horseman"]);
        assert!(reached.iter().all(|n| !p.evolutions(n).is_empty()));
        let mut i = 0;
        while i < reached.len() {
            reached.extend(p.evolutions(reached[i]).iter().map(String::as_str));
            i += 1;
        }
        assert_eq!(reached.len(), p.characters().count());
        assert_eq!(["elf", "hero", "marshal"].map(|n| p.level(n)), [0, 1, 2]);
        assert_eq!(p.family("elf"), "elf > (captain > marshal | hero > champion)");
    }

    #[test]
    fn catalogue_groups_by_category() {
        let make = |text: &str| Pack { manifest: toml::from_str(text).unwrap(), source: Source::Builtin("") };
        let head = "name='p'\ntitle='P'\nlicense='X'\n";
        let ch = |name: &str, more: &str| format!("[[character]]\nname='{name}'\nspeed=1\nanims={{}}\n{more}\n");
        let a = ch("cat", "category='Pets'\nevolves=['lion']") + &ch("lion", "") + &ch("blob", "");
        let b = ch("dog", "category='Pets'") + &ch("eel", "category='Pets'");
        let packs = [make(&format!("{head}{a}")), make(&format!("{head}{b}"))];
        let want = "  p - from P:\n    Pets   cat > lion\n    Other  blob\n  p - from P:\n    Pets   dog, eel";
        assert_eq!(catalogue(&packs), want);
    }

    #[test]
    fn every_builtin_pack_names_its_source_and_artists() {
        let all: Vec<String> = load_packs()
            .iter()
            .filter(|p| matches!(p.source, Source::Builtin(_)))
            .map(Pack::credits)
            .collect();
        assert!(all.iter().all(|c| c.contains("Source: https://") && !c.contains("unavailable")));
        for artist in ["Shepardskin", "Levaine", "sleepwalker"] {
            assert!(all.iter().any(|c| c.contains(artist)), "{artist} is not credited");
        }
        for m in load_packs().iter().map(|p| &p.manifest).filter(|m| m.name != "critters") {
            for name in m.thanks.iter().filter(|n| !n.starts_with("the ")) {
                let nick = name.split_once(" (").map_or(name.as_str(), |n| n.1.trim_end_matches(')'));
                assert!(all.iter().any(|c| c.contains(nick)), "{name} is thanked but not credited");
            }
        }
    }

    #[test]
    fn whitening_keeps_the_background_clear() {
        let img = Image { w: 2, h: 1, px: vec![0, 0xFF00_80FF] };
        assert_eq!(img.clone().whitened(0, 6), img);
        assert_eq!(img.whitened(6, 6).px, [0, 0xFFFF_FFFF]);
    }

    #[test]
    fn hopping_lifts_the_picture() {
        let img = Image { w: 1, h: 2, px: vec![1, 2] };
        assert_eq!(img.raised(0, 2).px, [0, 0, 1, 2]);
        assert_eq!(img.raised(2, 2).px, [1, 2, 0, 0]);
    }

    #[test]
    fn stretching_keeps_the_feet_down() {
        let img = Image { w: 1, h: 4, px: vec![0, 1, 2, 0] };
        assert_eq!(img.stretched(100, 1).px, [0, 0, 1, 2]);
        assert_eq!(img.stretched(200, 1).px, [1, 1, 2, 2]);
    }

    #[test]
    fn bubbles_wrap_even_unbroken_text() {
        let line = bubble("hi", 1).h;
        let b = bubble(&"x".repeat(BUBBLE_COLS * 3), 1);
        assert_eq!((b.w, b.h), (BUBBLE_COLS * 8 + 12, line + 20));
        assert_ne!(bubble("\u{e9}", 1), bubble("\u{4e00}", 1));
    }

    #[test]
    fn frame_ranges() {
        assert_eq!(expand("a{2..4}.png").unwrap(), ["a2.png", "a3.png", "a4.png"]);
        assert_eq!(expand("a.png").unwrap(), ["a.png"]);
        assert!(expand("a{4..2}.png").is_err());
        assert!(expand("a{1..").is_err());
    }
}
