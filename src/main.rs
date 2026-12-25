//! amormon: tiny characters that wander around your window borders,
//! in the spirit of KDE's AMOR ("Amusing Misuse Of Resources").
//
// SPDX-License-Identifier: GPL-3.0-or-later

mod evolve;
mod fight;
mod kwin;
mod pet;
mod pomodoro;
mod script;
mod sprite;
mod world;
mod x11;

use evolve::{Growth, GLOW_STEPS};
use fight::{Beat, Fight};
use pet::{Anim, Mood, Pet, Rng, State};
use pomodoro::Pomodoro;
use sprite::{Character, Image, Pack, TEAM_COLORS};
use std::collections::{HashMap, VecDeque};
use std::error::Error;
use std::io::{IsTerminal, Write};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use world::{Edge, World};
use x11::{Overlay, X};
use x11rb::connection::Connection;
use x11rb::protocol::Event;

const TICK: Duration = Duration::from_millis(33);
const BUBBLE_SECS: f32 = 6.0;
/// How many characters come, and from which group, unless told otherwise.
const COUNT: usize = 3;
const CAST: &str = "espers";
const MAX_NEWS: usize = 20;

pub enum Msg {
    Kwin(kwin::Report),
    X(Event),
    Evolve,
    /// Start the pomodoro timer, or stop it.
    Pomodoro,
    /// Something for a character to say, already cleaned.
    Say(String),
    Quit,
}

/// `println!`, except that it does not mind the reader leaving early, as `head` does.
macro_rules! say {
    ($($arg:tt)*) => {
        let _ = writeln!(std::io::stdout(), $($arg)*);
    };
}

const HELP: &str = "\
amormon - Amusing Misuse Of Reused Monsters
Tiny characters that wander around your window borders.

Usage: amormon [OPTIONS] [CHARACTER...]

With no CHARACTER, the three Espers appear; if --count asks for more, random others
join them. Name characters to choose them; a name can be repeated. A group, such as
'birds' or 'wesnoth', brings one of each family in it, and 'all' brings one of every
family. With --count as well, that many are picked at random from the ones you named.

Options:
  -n, --count N        how many characters (default 3)
  -s, --scale N        magnify the sprites 1-8 times (default: match the display)
  -e, --evolve         characters gain experience and evolve into stronger forms
      --no-fight       keep the peace: characters never fight when they meet
  -p, --pomodoro       characters rest while you focus, and liven up for the break
      --focus N        minutes to focus (default 25); turns on --pomodoro
      --break N        minutes of break (default 5); turns on --pomodoro
  -q, --quiet          no speech bubbles at all
      --no-tips        say only what scripts and --say ask for, and no tips
      --no-scripts     do not run your scripts
      --click-through  let the mouse pass through the characters
      --backend B      where to learn about windows: auto, kwin or x11 (default auto)
  -l, --list           list the available characters
      --credits        where the characters come from, their artists and licences
      --say TEXT       have a running amormon say something ('@goblin Hi!' picks who)
      --evolve-now     make everyone in a running amormon evolve at once
      --pomodoro-now   start the pomodoro timer in a running amormon, or stop it
      --quit           send a running amormon home
  -v, --verbose        log what the characters are up to
  -h, --help           show this help
  -V, --version        show the version

Drag a character to move or throw it, click it for a word, middle-click to
evolve it, right-click to dismiss it.

Characters also say whatever your scripts in ~/.config/amormon/scripts print; see
docs/SCRIPTS.md. Tips of your own, one per line, go in ~/.config/amormon/tips.txt.";

const CREDITS: &str = "\
Amormon is free software under the GNU GPL, version 3 or later.
Its characters come from the works below, which are named only to credit them.
Amormon is not affiliated with or endorsed by any of these projects or artists.";

#[derive(Default)]
struct Opts {
    count: Option<usize>,
    scale: Option<usize>,
    evolve: bool,
    no_fight: bool,
    pomodoro: bool,
    focus: Option<usize>,
    rest: Option<usize>,
    quiet: bool,
    no_tips: bool,
    no_scripts: bool,
    click_through: bool,
    verbose: bool,
    backend: String,
    names: Vec<String>,
}

fn parse_args(mut args: impl Iterator<Item = String>) -> Result<Option<Opts>, Box<dyn Error>> {
    let mut o = Opts { backend: "auto".into(), ..Default::default() };
    while let Some(a) = args.next() {
        let mut number = |max: usize| -> Result<usize, String> {
            let v = args.next().and_then(|v| v.parse().ok()).filter(|v| (1..=max).contains(v));
            v.ok_or(format!("{a} needs a number from 1 to {max}"))
        };
        match a.as_str() {
            "-n" | "--count" => o.count = Some(number(50)?),
            "-s" | "--scale" => o.scale = Some(number(8)?),
            "-e" | "--evolve" => o.evolve = true,
            "--no-fight" => o.no_fight = true,
            "-p" | "--pomodoro" => o.pomodoro = true,
            "--focus" => (o.focus, o.pomodoro) = (Some(number(180)?), true),
            "--break" => (o.rest, o.pomodoro) = (Some(number(60)?), true),
            "--no-tips" => o.no_tips = true,
            "--no-scripts" => o.no_scripts = true,
            "-q" | "--quiet" => o.quiet = true,
            "--click-through" => o.click_through = true,
            "-v" | "--verbose" => o.verbose = true,
            "--backend" => {
                o.backend = args.next().unwrap_or_default();
                if !["auto", "kwin", "x11"].contains(&o.backend.as_str()) {
                    return Err("--backend must be auto, kwin or x11".into());
                }
            }
            "-l" | "--list" => {
                say!("{}", sprite::catalogue(&sprite::load_packs()));
                if let Some(d) = sprite::user_pack_dir() {
                    say!("\nPut packs of your own in {}", d.display());
                }
                return Ok(None);
            }
            "--credits" => {
                say!("{CREDITS}\n");
                let packs = sprite::load_packs();
                for p in &packs {
                    say!("{}\n{}", "-".repeat(72), p.credits());
                }
                say!("{}\n{}", "-".repeat(72), sprite::thanks(&packs));
                return Ok(None);
            }
            "--say" => {
                let text = args.next().filter(|t| !t.trim().is_empty()).ok_or("--say needs some text")?;
                kwin::tell_running("Say", Some(&text)).map_err(|e| format!("could not reach a running amormon: {e}"))?;
                return Ok(None);
            }
            "--quit" | "--evolve-now" | "--pomodoro-now" => {
                let what = match a.as_str() {
                    "--quit" => "Quit",
                    "--evolve-now" => "Evolve",
                    _ => "Pomodoro",
                };
                kwin::tell_running(what, None).map_err(|e| format!("could not reach a running amormon: {e}"))?;
                return Ok(None);
            }
            "-h" | "--help" => {
                say!("{HELP}\n\nCharacters ('>' means evolves into, '|' means either; any name can be used,\nand so can a group: a pack or a category):");
                let packs = sprite::load_packs();
                say!("{}\n\n{}", sprite::catalogue(&packs), sprite::thanks(&packs));
                return Ok(None);
            }
            "-V" | "--version" => {
                say!("amormon {}", env!("CARGO_PKG_VERSION"));
                return Ok(None);
            }
            s if s.starts_with('-') => return Err(format!("unknown option {s} (try --help)").into()),
            _ => o.names.push(a),
        }
    }
    Ok(Some(o))
}

/// Everything that decides what one frame of a pet looks like.
type Look = (Anim, usize, Edge, bool, u8);

struct Actor {
    pet: Pet,
    art: Character,
    /// Which pack it came from, and its team colour: both outlast an evolution.
    pack: usize,
    team: u32,
    growth: Growth,
    /// Seconds until it takes notice of a neighbour again.
    truce: f32,
    /// How far it leans into a blow, along the ledge.
    lunge: f32,
    window: Overlay,
    look: Option<Look>,
    cache: HashMap<Look, Image>,
    bubble: Option<(Overlay, Image, f32)>,
    next_tip: f32,
    asleep: bool,
}

/// A mouse button held on a pet.
struct Drag {
    win: u32,
    grip: (f32, f32),
    start: (i16, i16),
    moved: bool,
    last: Instant,
}

struct App {
    x: X,
    opts: Opts,
    packs: Vec<Pack>,
    scale: usize,
    rng: Rng,
    actors: Vec<Actor>,
    world: World,
    drag: Option<Drag>,
    fights: Vec<Fight>,
    tips: Vec<String>,
    /// Messages from scripts and `--say` waiting for a free character.
    news: VecDeque<String>,
    pomodoro: Option<Pomodoro>,
    /// What the timer has to say; it goes before any news.
    cue: Option<String>,
}

impl App {
    fn spawn(&mut self) -> Result<(), Box<dyn Error>> {
        let packs = &self.packs;
        let mut cast: Vec<(usize, &str)> = Vec::new();
        let everyone: Vec<_> = (0..packs.len()).flat_map(|p| packs[p].first_forms().map(move |c| (p, c))).collect();
        if everyone.is_empty() {
            return Err("no characters found".into());
        }
        for n in &self.opts.names {
            if n == "all" {
                cast.extend(&everyone);
                continue;
            }
            let group = everyone.iter().filter(|(p, c)| packs[*p].in_group(c, n));
            let before = cast.len();
            cast.extend(group);
            if cast.len() == before {
                let mut any = (0..packs.len()).flat_map(|p| packs[p].characters().map(move |c| (p, c)));
                cast.push(any.find(|(_, c)| c == n).ok_or(format!("no character called '{n}' (try --list)"))?);
            }
        }
        if cast.is_empty() || self.opts.count.is_some() {
            // Shuffle, so nobody appears twice until everybody has appeared once.
            let (mut deck, mut pool) = (Vec::new(), std::mem::take(&mut cast));
            if pool.is_empty() {
                (deck, pool) = everyone.into_iter().partition(|(p, c)| packs[*p].in_group(c, CAST));
            }
            for _ in 0..self.opts.count.unwrap_or(COUNT) {
                if deck.is_empty() {
                    deck = pool.clone();
                }
                cast.push(deck.swap_remove(self.rng.below(deck.len())));
            }
        }
        let first_color = self.rng.below(TEAM_COLORS.len());
        for (i, (pack, name)) in cast.into_iter().enumerate() {
            let team = TEAM_COLORS[(first_color + i) % TEAM_COLORS.len()];
            let art = packs[pack].load(name, team)?;
            let k = self.scale as f32;
            let screen = self.world.screens[self.rng.below(self.world.screens.len())].full;
            let x = screen.x + screen.w * self.rng.range(0.1, 0.9);
            let window = self.x.overlay()?;
            if self.opts.verbose {
                eprintln!("{name}: window {:#x}", window.win);
            }
            self.actors.push(Actor {
                pet: Pet::new(x, screen.y, art.speed * k, art.body as f32 * k, art.travel),
                art,
                pack,
                team,
                growth: Growth::default(),
                truce: 3.0,
                lunge: 0.0,
                window,
                look: None,
                cache: HashMap::new(),
                bubble: None,
                next_tip: self.rng.range(5.0, 40.0),
                asleep: false,
            });
        }
        Ok(())
    }

    fn say(&mut self, i: usize, text: &str) -> Result<(), Box<dyn Error>> {
        if self.opts.quiet {
            return Ok(());
        }
        let img = sprite::bubble(text, self.scale.max(1));
        let mut window = match self.actors[i].bubble.take() {
            Some((w, ..)) => w,
            None => self.x.overlay()?,
        };
        self.x.draw(&mut window, &img)?;
        self.actors[i].bubble = Some((window, img, BUBBLE_SECS.max(2.5 + 0.07 * text.len() as f32)));
        Ok(())
    }

    fn say_tip(&mut self, i: usize) -> Result<(), Box<dyn Error>> {
        if self.opts.no_tips {
            return Ok(());
        }
        let a = &self.actors[i];
        let own = self.packs[a.pack].lines(&a.art.name);
        let lines = if !own.is_empty() && (self.tips.is_empty() || self.rng.below(2) == 0) { own } else { &self.tips };
        if lines.is_empty() {
            return Ok(());
        }
        let tip = script::clean(&lines[self.rng.below(lines.len())]);
        self.say(i, &tip)
    }

    fn mood(&self) -> Mood {
        self.pomodoro.as_ref().map_or(Mood::Free, Pomodoro::mood)
    }

    fn focusing(&self) -> bool {
        matches!(self.mood(), Mood::Focus(_))
    }

    /// Start the pomodoro timer, or stop it if it is running.
    fn toggle_pomodoro(&mut self) {
        self.pomodoro = match self.pomodoro {
            Some(_) => None,
            None => Some(Pomodoro::new(self.opts.focus.unwrap_or(25), self.opts.rest.unwrap_or(5))),
        };
        self.change_mood();
    }

    /// The timer has started, stopped or reached its next phase.
    fn change_mood(&mut self) {
        let cue = self.pomodoro.as_ref().map_or("No more timer. As you were!".into(), Pomodoro::cue);
        if self.opts.verbose {
            eprintln!("pomodoro: {cue}");
        }
        self.cue = Some(cue);
        for a in &mut self.actors {
            a.pet.rouse(&mut self.rng);
        }
    }

    /// Give the next waiting message to a character who is free to say it.
    fn announce(&mut self) -> Result<(), Box<dyn Error>> {
        // News waits for the break.
        let news = self.news.front().filter(|_| !self.focusing());
        let Some(message) = self.cue.as_ref().or(news) else { return Ok(()) };
        let (who, text) = script::address(message);
        let is_called = |a: &Actor| who.is_none_or(|w| a.art.name.eq_ignore_ascii_case(w) || self.packs[a.pack].in_group(&a.art.name, w));
        // If the one asked for is not here, anybody will do.
        let anybody = !self.actors.iter().any(is_called);
        let free: Vec<usize> = (0..self.actors.len())
            .filter(|&i| {
                let a = &self.actors[i];
                (anybody || is_called(a))
                    && a.bubble.is_none()
                    && a.pet.settled()
                    && !a.growth.busy()
                    && !matches!(a.pet.act, Anim::Attack | Anim::Held)
                    && !self.world.is_fullscreen_at(a.pet.x, a.pet.y - a.pet.height / 2.0)
            })
            .collect();
        if free.is_empty() {
            return Ok(());
        }
        let text = text.to_owned();
        if self.cue.take().is_none() {
            self.news.pop_front();
        }
        let i = free[self.rng.below(free.len())];
        if self.opts.verbose {
            eprintln!("{} says: {text}", self.actors[i].art.name);
        }
        self.actors[i].pet.poke(); // stop and turn to the audience
        self.say(i, &text)
    }

    /// Schedule an evolution for pet `i`, if it has anything left to become.
    fn urge(&mut self, i: usize) {
        let a = &mut self.actors[i];
        if !a.growth.busy() && !self.packs[a.pack].evolutions(&a.art.name).is_empty() {
            a.growth.due = true;
        }
    }

    /// Let pet `i` learn from its last `dt` seconds, and transform it when the time comes.
    fn grow(&mut self, i: usize, before: State, dt: f32) -> Result<(), Box<dyn Error>> {
        let a = &mut self.actors[i];
        let forms = self.packs[a.pack].evolutions(&a.art.name);
        let settled = a.pet.settled();
        if self.opts.evolve && !forms.is_empty() && !a.growth.busy() {
            let deed = match before {
                State::Leap { .. } if settled => 3.0,
                State::Fall { .. } if settled => 2.0,
                _ => 0.0,
            };
            let effort = if settled && a.pet.act == Anim::Walk { 0.15 * dt } else { 0.0 };
            a.growth.gain(deed + effort);
        }
        if a.growth.due && settled && !a.growth.busy() {
            a.growth.begin();
            a.pet.poke(); // stand still for it
        }
        if a.growth.advance(dt) {
            let next = &forms[self.rng.below(forms.len())];
            let art = self.packs[a.pack].load(next, a.team)?;
            if self.opts.verbose {
                eprintln!("{} evolved into {next}", a.art.name);
            }
            let k = self.scale as f32;
            a.pet.reshape(art.speed * k, art.body as f32 * k, art.travel);
            a.art = art;
            a.cache.clear();
            a.look = None;
            let text = format!("Behold! {} (level {})", title(next), a.growth.level + 1);
            self.say(i, &text)?;
        }
        Ok(())
    }

    /// Pets that have just met may start a fight.
    fn meet(&mut self) {
        for i in 0..self.actors.len() {
            for j in i + 1..self.actors.len() {
                let (a, b) = (&self.actors[i], &self.actors[j]);
                let free = |a: &Actor| a.truce <= 0.0 && !a.asleep && !a.growth.busy();
                let Some(d) = a.pet.distance_to(&b.pet).filter(|_| free(a) && free(b)) else { continue };
                // Close enough to hit, but not standing inside each other.
                let reach = d.abs() / (a.pet.height + b.pet.height);
                if !(0.25..0.6).contains(&reach) {
                    continue;
                }
                if self.rng.chance(fight::CHANCE) {
                    if self.opts.verbose {
                        eprintln!("{} fights {}", a.art.name, b.art.name);
                    }
                    let levels = [a, b].map(|a| self.packs[a.pack].level(&a.art.name));
                    let mut f = Fight::new([a.window.win, b.window.win], levels, &mut self.rng);
                    self.blow(&mut f, [i, j]);
                    self.fights.push(f);
                }
                for k in [i, j] {
                    self.actors[k].truce = fight::PASSED;
                }
            }
        }
    }

    /// The striker of `f` attacks and the other one braces, face to face.
    fn blow(&mut self, f: &mut Fight, at: [usize; 2]) {
        let (s, t) = (at[f.striker], at[1 - f.striker]);
        let d = self.actors[s].pet.distance_to(&self.actors[t].pet).unwrap_or(1.0);
        let dir = if d < 0.0 { -1.0 } else { 1.0 };
        self.actors[s].pet.strike_pose(Anim::Attack, dir);
        self.actors[t].pet.strike_pose(Anim::Held, -dir);
        f.strike(self.actors[s].art.blow_length());
    }

    fn fight(&mut self, dt: f32) -> Result<(), Box<dyn Error>> {
        for a in &mut self.actors {
            a.truce -= dt;
            a.lunge = 0.0;
        }
        for mut f in std::mem::take(&mut self.fights) {
            let find = |w: u32| self.actors.iter().position(|a| a.window.win == w);
            let at = [find(f.who[0]), find(f.who[1])];
            // Dragged off, fallen, dismissed or evolving: the fight is called off.
            let able = |i: usize| !self.actors[i].growth.busy();
            let on = match at {
                [Some(i), Some(j)] if able(i) && able(j) => {
                    self.actors[i].pet.distance_to(&self.actors[j].pet).map(|_| [i, j])
                }
                _ => None,
            };
            let Some(at) = on else {
                for i in at.into_iter().flatten() {
                    if matches!(self.actors[i].pet.act, Anim::Attack | Anim::Held) {
                        self.actors[i].pet.poke();
                    }
                }
                continue;
            };
            for i in at {
                self.actors[i].truce = fight::RESTED;
                self.actors[i].pet.hold_pose();
            }
            match f.advance(dt) {
                Beat::Going => {}
                Beat::Swap => self.blow(&mut f, at),
                Beat::Over => {
                    let (w, l) = (at[f.winner], at[1 - f.winner]);
                    if self.opts.verbose {
                        eprintln!("{} beats {}", self.actors[w].art.name, self.actors[l].art.name);
                    }
                    self.actors[l].pet.act = Anim::Stand;
                    self.actors[l].pet.knock_back();
                    self.actors[w].pet.poke();
                    if self.opts.evolve {
                        for (i, xp) in [(w, 8.0), (l, 2.0)] {
                            let a = &mut self.actors[i];
                            if !self.packs[a.pack].evolutions(&a.art.name).is_empty() {
                                a.growth.gain(xp);
                            }
                        }
                    }
                    let cry = ["Victory!", "Ha! My ledge.", "And stay down!", "Who's next?"];
                    let cry = cry[self.rng.below(cry.len())];
                    self.say(w, cry)?;
                    continue;
                }
            }
            let striker = &mut self.actors[at[f.striker]];
            striker.lunge = striker.pet.dir * striker.pet.height * 0.2 * f.lunge();
            self.fights.push(f);
        }
        if !self.opts.no_fight && !self.focusing() {
            self.meet();
        }
        Ok(())
    }

    /// Advance the pets by `dt` seconds and bring their windows up to date.
    fn step(&mut self, dt: f32) -> Result<(), Box<dyn Error>> {
        let (mood, focusing) = (self.mood(), self.focusing());
        for i in 0..self.actors.len() {
            let a = &mut self.actors[i];
            a.pet.mood = mood;
            let before = a.pet.state;
            a.pet.update(&self.world, dt, &mut self.rng);
            if self.opts.verbose && std::mem::discriminant(&before) != std::mem::discriminant(&a.pet.state) {
                eprintln!("{}: {:?} at {:.0},{:.0}", a.art.name, a.pet.state, a.pet.x, a.pet.y);
            }
            self.grow(i, before, dt)?;
            let a = &mut self.actors[i];
            let settled = a.pet.settled();
            let asleep = settled && a.pet.act == Anim::Sleep;
            let dozed_off = asleep && !a.asleep && !a.art.can_sleep();
            a.asleep = asleep;
            if !focusing {
                a.next_tip -= dt;
            }
            let brawling = matches!(a.pet.act, Anim::Attack | Anim::Held);
            let chatty = a.next_tip <= 0.0 && !focusing && !brawling && settled && !asleep && a.pet.edge() == Edge::Top;
            if chatty {
                a.next_tip = self.rng.range(60.0, 240.0);
                self.say_tip(i)?;
            } else if dozed_off && !focusing {
                self.say(i, "Zzz...")?;
            }
        }
        self.fight(dt)?;
        self.announce()?;
        for i in 0..self.actors.len() {
            self.show(i, dt)?;
        }
        self.x.conn.flush()?;
        Ok(())
    }

    fn show(&mut self, i: usize, dt: f32) -> Result<(), Box<dyn Error>> {
        let a = &mut self.actors[i];
        let (p, k) = (&a.pet, self.scale);
        let (ox, oy) = p.edge().outward();
        let middle = (p.x + ox * p.height / 2.0, p.y + oy * p.height / 2.0);
        if self.world.is_fullscreen_at(middle.0, middle.1) {
            self.x.hide(&mut a.window)?;
            if let Some((w, ..)) = &mut a.bubble {
                self.x.hide(w)?;
            }
            return Ok(());
        }
        let (anim, frame) = a.art.frame(p.anim(), p.anim_time);
        let look: Look = (anim, frame, p.edge(), p.dir < 0.0, a.growth.glow());
        let art = &a.art;
        let img = a.cache.entry(look).or_insert_with(|| {
            let img = art.image((anim, frame));
            let img = if look.3 { img.flipped() } else { img.clone() };
            img.standing_on(look.2).whitened(look.4, GLOW_STEPS).scaled(k)
        });
        let (w, h) = (img.w as f32, img.h as f32);
        let (left, top) = match p.edge() {
            Edge::Top => (p.x - w / 2.0, p.y - h),
            Edge::Right => (p.x, p.y - h / 2.0),
            Edge::Bottom => (p.x - w / 2.0, p.y),
            Edge::Left => (p.x - w, p.y - h / 2.0),
        };
        // Lean along the ledge: clockwise is the outward direction turned a quarter.
        let (left, top) = (left - oy * a.lunge, top + ox * a.lunge);
        let head = if p.edge() == Edge::Top { p.y - p.height } else { top };
        if a.look != Some(look) {
            self.x.draw(&mut a.window, img)?;
            a.look = Some(look);
        }
        self.x.place(&mut a.window, left.round() as i32, top.round() as i32)?;

        if let Some((window, img, left_secs)) = &mut a.bubble {
            *left_secs -= dt;
            if *left_secs <= 0.0 {
                let (window, ..) = a.bubble.take().unwrap();
                return self.x.destroy(window);
            }
            let (bw, bh) = (img.w as f32, img.h as f32);
            let mut bx = middle.0 - bw / 2.0;
            let mut by = head - bh - 4.0;
            if let Some(s) = self.world.screen_at(middle.0, middle.1) {
                bx = bx.min(s.full.right() - bw).max(s.full.x);
                if by < s.full.y {
                    by = top + h + 4.0;
                }
            }
            self.x.place(window, bx.round() as i32, by.round() as i32)?;
        }
        Ok(())
    }

    fn set_world(&mut self, world: World) -> Result<(), Box<dyn Error>> {
        if world == self.world || world.screens.is_empty() {
            return Ok(());
        }
        self.world = world;
        for a in &self.actors {
            self.x.raise(&a.window)?;
            if let Some((w, ..)) = &a.bubble {
                self.x.raise(w)?;
            }
        }
        Ok(())
    }

    fn mouse(&mut self, ev: Event) -> Result<(), Box<dyn Error>> {
        match ev {
            Event::ButtonPress(e) => {
                let Some(i) = self.actors.iter().position(|a| a.window.win == e.event) else {
                    // Clicking a bubble closes it.
                    for a in &mut self.actors {
                        if let Some((_, _, left)) = a.bubble.as_mut().filter(|b| b.0.win == e.event) {
                            *left = 0.0;
                        }
                    }
                    return Ok(());
                };
                match e.detail {
                    1 => {
                        let p = &self.actors[i].pet;
                        self.drag = Some(Drag {
                            win: e.event,
                            grip: (p.x - e.root_x as f32, p.y - e.root_y as f32),
                            start: (e.root_x, e.root_y),
                            moved: false,
                            last: Instant::now(),
                        });
                    }
                    2 => self.urge(i),
                    3 => {
                        let a = self.actors.remove(i);
                        self.drag = None;
                        self.x.destroy(a.window)?;
                        if let Some((w, ..)) = a.bubble {
                            self.x.destroy(w)?;
                        }
                    }
                    _ => {}
                }
            }
            Event::MotionNotify(e) => {
                let Some(d) = &mut self.drag else { return Ok(()) };
                let Some(a) = self.actors.iter_mut().find(|a| a.window.win == d.win) else { return Ok(()) };
                let far = (e.root_x - d.start.0).abs().max((e.root_y - d.start.1).abs()) > 4;
                if !d.moved && far {
                    d.moved = true;
                    // Hold it by the scruff, whichever way up it was standing.
                    if a.pet.edge() != Edge::Top {
                        d.grip = (0.0, a.pet.height / 2.0);
                    }
                    a.pet.grab();
                }
                if d.moved {
                    let dt = d.last.elapsed().as_secs_f32();
                    a.pet.drag(e.root_x as f32 + d.grip.0, e.root_y as f32 + d.grip.1, dt);
                    d.last = Instant::now();
                }
            }
            Event::ButtonRelease(e) if e.detail == 1 => {
                let Some(d) = self.drag.take() else { return Ok(()) };
                let Some(i) = self.actors.iter().position(|a| a.window.win == d.win) else { return Ok(()) };
                if d.moved {
                    self.actors[i].pet.release(d.last.elapsed().as_secs_f32());
                } else {
                    let a = &mut self.actors[i];
                    a.pet.poke();
                    if self.opts.evolve && !self.packs[a.pack].evolutions(&a.art.name).is_empty() {
                        a.growth.gain(2.0); // attention is good for them
                    }
                    match self.pomodoro.as_ref().filter(|_| self.focusing()) {
                        Some(p) => self.say(i, &p.status())?,
                        None => self.say_tip(i)?,
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn run(&mut self, rx: Receiver<Msg>, track_x11: bool) -> Result<(), Box<dyn Error>> {
        let mut last = Instant::now();
        let mut stale = track_x11;
        while !self.actors.is_empty() {
            let mut next = match rx.recv_timeout(TICK.saturating_sub(last.elapsed())) {
                Ok(m) => Some(m),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return Ok(()),
            };
            // Handle everything waiting, keeping only the newest window report.
            let mut report = None;
            while let Some(msg) = next {
                match msg {
                    Msg::Quit => return Ok(()),
                    Msg::Say(text) if !self.opts.quiet => {
                        // A chatterbox must not bury everything else: old news goes first.
                        if self.news.len() >= MAX_NEWS {
                            self.news.pop_front();
                        }
                        self.news.push_back(text);
                    }
                    Msg::Say(_) => {}
                    Msg::Evolve => (0..self.actors.len()).for_each(|i| self.urge(i)),
                    Msg::Pomodoro => self.toggle_pomodoro(),
                    Msg::Kwin(r) => report = Some(r),
                    Msg::X(Event::PropertyNotify(_) | Event::ConfigureNotify(_)) => stale = track_x11,
                    Msg::X(Event::DestroyNotify(_) | Event::UnmapNotify(_) | Event::MapNotify(_)) => stale = track_x11,
                    Msg::X(e) => self.mouse(e)?,
                }
                next = rx.try_recv().ok();
            }
            let moved = report.is_some();
            if let Some(r) = report {
                let width = self.x.root_size()?.0;
                self.set_world(r.in_x_pixels(width))?;
            }
            let dt = last.elapsed();
            if stale && dt >= TICK {
                stale = false;
                let world = self.x.scan()?;
                self.set_world(world)?;
            }
            // Follow a moving window at once rather than on the next tick.
            if moved || dt >= TICK {
                last = Instant::now();
                if self.pomodoro.as_mut().is_some_and(|p| p.advance(dt)) {
                    self.change_mood();
                }
                self.step(dt.as_secs_f32().min(0.1))?;
            }
        }
        Ok(())
    }
}

/// "grand-knight" → "Grand Knight"
fn title(name: &str) -> String {
    let cap = |w: &str| w.chars().take(1).flat_map(char::to_uppercase).chain(w.chars().skip(1)).collect::<String>();
    name.split('-').map(cap).collect::<Vec<_>>().join(" ")
}

/// Connect to D-Bus and, where it applies, hook into KWin. Returns whether KWin is in use.
fn start_bus(opts: &Opts, tx: Sender<Msg>) -> Result<(Option<kwin::Bus>, bool), Box<dyn Error>> {
    let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
    let failed = |why: String| -> Result<bool, Box<dyn Error>> {
        if opts.backend == "kwin" {
            return Err(format!("cannot use KWin: {why}").into());
        }
        if wayland && opts.backend == "auto" {
            eprintln!("amormon: cannot reach KWin ({why}).");
            eprintln!("amormon: on Wayland that leaves only X11 (XWayland) windows to climb.");
        }
        Ok(false)
    };
    let mut bus = match kwin::Bus::open(tx) {
        Ok(b) => b,
        Err(kwin::BusError::AlreadyRunning) => {
            return Err("already running (use --quit to send it home)".into());
        }
        Err(kwin::BusError::Unavailable(e)) => return Ok((None, failed(e)?)),
    };
    let want = opts.backend == "kwin" || (opts.backend == "auto" && wayland);
    let using = want
        && match bus.start_kwin_script() {
            Ok(()) => true,
            Err(e) => failed(e.to_string())?,
        };
    Ok((Some(bus), using))
}

fn real_main() -> Result<(), Box<dyn Error>> {
    let Some(opts) = parse_args(std::env::args().skip(1))? else { return Ok(()) };
    let x = X::connect(opts.click_through)
        .map_err(|e| format!("cannot open an X11 display (on Wayland, XWayland is needed): {e}"))?;
    let (tx, rx) = channel();
    let quit = tx.clone();
    ctrlc::set_handler(move || drop(quit.send(Msg::Quit)))?;
    let (_bus, using_kwin) = start_bus(&opts, tx.clone())?;

    let mut world = World { windows: Vec::new(), screens: x.screens(0)? };
    let mut scale = 1;
    if using_kwin {
        // The script reports as soon as it starts.
        match rx.recv_timeout(Duration::from_secs(3)) {
            Ok(Msg::Kwin(r)) => {
                let width = x.root_size()?.0;
                scale = (width / r.desktop.w.max(1.0)).round().clamp(1.0, 8.0) as usize;
                let w = r.in_x_pixels(width);
                if !w.screens.is_empty() {
                    world = w;
                }
            }
            Ok(_) => return Ok(()),
            Err(_) => eprintln!("amormon: KWin has not reported any windows yet"),
        }
    } else {
        x.watch_root()?;
        world = x.scan()?;
    }
    if opts.verbose {
        eprintln!("backend: {}, {world:#?}", if using_kwin { "kwin" } else { "x11" });
    }

    let script_tx = tx.clone();
    let conn = x.conn.clone();
    std::thread::spawn(move || {
        while let Ok(ev) = conn.wait_for_event() {
            if tx.send(Msg::X(ev)).is_err() {
                return;
            }
        }
        let _ = tx.send(Msg::Quit); // the display went away
    });

    let config = script::config_dir();
    let own_tips = config.as_ref().and_then(|d| std::fs::read_to_string(d.join("tips.txt")).ok());
    let tips = own_tips.as_deref().unwrap_or(include_str!("../assets/tips.txt"));
    let tips = tips.lines().map(script::clean).filter(|l| !l.is_empty()).collect();
    let _scripts = config
        .filter(|_| !opts.no_scripts && !opts.quiet)
        .map(|d| script::Scripts::start(&d.join("scripts"), &script_tx, opts.verbose));

    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos() as u64;
    let mut app = App {
        x,
        scale: opts.scale.unwrap_or(scale),
        opts,
        packs: sprite::load_packs(),
        rng: Rng::new(seed),
        actors: Vec::new(),
        world,
        drag: None,
        fights: Vec::new(),
        tips,
        news: VecDeque::new(),
        pomodoro: None,
        cue: None,
    };
    app.spawn()?;
    if app.opts.pomodoro {
        app.toggle_pomodoro();
    } else {
        if std::io::stdout().is_terminal() {
            say!("Need to concentrate? 'amormon --pomodoro-now' starts a pomodoro timer: calm while you\nfocus, lively in your breaks. To start with it, use 'amormon --pomodoro'.");
        }
        if !app.opts.no_tips {
            app.cue = Some("Need to focus? Try my pomodoro timer: amormon --pomodoro-now".into());
        }
    }
    app.run(rx, !using_kwin)?;
    if std::io::stdout().is_terminal() {
        say!("\nGoodbye! Thank you to all the artists behind these characters (see --credits).");
    }
    Ok(())
}

fn main() {
    if let Err(e) = real_main() {
        eprintln!("amormon: {e}");
        std::process::exit(1);
    }
}
