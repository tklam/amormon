# Amormon

**A**musing **M**isuse **O**f **R**eused **Mon**sters.

> This idle toy doth squander thy machine,\
> Yet may it cheer thee through the weary day.\
> If mirth be all the profit to be seen,\
> Is it not useful? Prithee, reader, say.

![Wesnoth characters wander along two windows; one is clicked and speaks, one is thrown across, and a skeleton evolves into a revenant](docs/demo.gif)

Tiny characters that wander around your window borders, in the spirit of KDE's
old AMOR ("Amusing Misuse Of Resources"). Written in Rust.

They walk all the way round a window, upside down included, leap to the window you
are working in, ride along when you move it, fall off when it closes, doze, and
now and then offer advice.

## The cast

**Espers**: Volt, Blink and Gale, academy students with powers over lightning, space
and wind. Original characters in an anime style, drawn for this project.

![Volt, Blink and Gale](docs/cast/espers.png)

**Scuttlers**: Pip, Dot, Crank and Skitter, spider machines with six legs and two hands.
Dot flies, and Skitter evolves into Harrow, on the right. Original characters, also drawn
for this project.

![Pip, Dot, Crank, Skitter and Harrow](docs/cast/scuttlers.png)

**[The Battle for Wesnoth](https://www.wesnoth.org/)**: dwarf, elf, saurian,
skeleton, goblin and horseman, who can all [evolve](#evolution) into mightier forms.

![Dwarf, elf, saurian, skeleton, goblin and horseman](docs/cast/wesnoth.png)

**Animals**: cat, fox and rabbit.

![Cat, fox and rabbit](docs/cast/animals.png)

**Birds**, who fly from window to window: a blue Pacific parrotlet, a bluebird and
a blackbird. The kiwi walks.

![Parrotlet, bluebird, blackbird and kiwi](docs/cast/birds.png)

**[Tuxemon](https://www.tuxemon.org/)**: thirteen monsters, some of which evolve: tweesher,
heronquak, eaglace, elofly, elowind, elostorm, hatchling, birdling, agnite, agnidon, agnigon,
budaye and cochini.

![The thirteen Tuxemon, in the order listed](docs/cast/tuxemon.png)

## Install

Download the archive for your computer from this repository's Releases page, unpack it
and run `./amormon`. The program is a single file that needs nothing else installed.

Or build it yourself, with Rust 1.88 or newer:

```sh
cargo install --path .
amormon                    # the three Espers
amormon -n 5               # the Espers and two random others
amormon -n 2 all           # two random characters
amormon goblin goblin elf  # these ones
amormon birds parrotlet    # one of each bird, and another parrotlet
amormon -n 3 wesnoth       # three random ones from a group
amormon all                # everybody
amormon --evolve           # they gain experience and evolve
amormon --pomodoro         # quiet while you focus, lively in your breaks
amormon --quit             # send them home
```

To start it with your session, copy `assets/amormon.desktop` to
`~/.config/autostart/`. See `amormon --help` for all options.

| Mouse       |                                    |
|-------------|------------------------------------|
| Drag        | pick a character up; let go to throw |
| Click       | get a word of wisdom               |
| Middle click | evolve it on the spot             |
| Right click | dismiss it                         |

## Evolution

Not everyone evolves; `amormon --list` shows who does. With `--evolve`, characters earn experience by walking, leaping, surviving falls
and being clicked. When they have enough, they flash white and turn into their next
form, keeping their colours. The first evolution takes some minutes, the next longer.

```
dwarf    > steelclad > lord
elf      > captain > marshal, or hero > champion
saurian  > ambusher > flanker
skeleton > revenant > draug
goblin   > impaler, or rouser
horseman > knight > paladin, or grand-knight

tweesher > heronquak > eaglace
elofly   > elowind > elostorm
hatchling > birdling
agnite   > agnidon > agnigon

skitter  > harrow
```

The evolved Wesnoth characters: steelclad, lord, captain, marshal, hero, champion, ambusher,
flanker, revenant, draug, impaler, rouser, knight, paladin and grand-knight.

![The fifteen evolved Wesnoth characters, in the order listed](docs/cast/wesnoth-evolved.png)

Without waiting: middle-click a character, or run `amormon --evolve-now` to evolve
everyone in a running amormon (this needs a D-Bus session). Evolved forms can also
be started by name, such as `amormon draug`.

## Pomodoro

```sh
amormon --pomodoro                 # 25 minutes of focus, 5 minutes of break, and again
amormon --focus 50 --break 10      # your own lengths
amormon --pomodoro-now             # start or stop the timer in a running amormon
```

While you focus, the characters come to the window you are working in and settle there to stand,
fidget or nap: no walks, tips or fights, and messages from scripts wait. When you switch windows
they follow, and settle again. In the last tenth of the time they begin to stir and walk about.
When the break comes one of them calls you to stretch, and they grow livelier and livelier,
stretching along with you. The Espers do yoga. Click a character while you focus to hear how
much time is left.

## Fights

When two characters meet on the same ledge, they sometimes (4 times in 10) trade
blows until the loser is knocked off. Nobody is hurt, and more evolved forms have
better odds. With `--evolve`, fights earn experience, most of all for the winner.
Use `--no-fight` to keep the peace.

## Where it works

| Desktop                   | Windows it can climb          |
|---------------------------|-------------------------------|
| KDE Plasma 6, Wayland     | all                           |
| X11, any EWMH window manager | all                        |
| Other Wayland desktops    | XWayland windows only         |

Wayland does not let programs see each other's windows. On Plasma, amormon loads
a small script into KWin (`src/kwin.js`) that reports window positions, never
titles or contents, and unloads it on exit. The characters are drawn through XWayland.
Maximised windows leave no room to stand, so characters keep to the bottom of the
screen there, and they hide behind fullscreen windows.

## Your own words

The characters can say whatever your scripts print, such as news headlines or new mail:

```sh
mkdir -p ~/.config/amormon/scripts
cp examples/scripts/news.30m.py ~/.config/amormon/scripts/
amormon --say "@goblin Dinner is ready"    # or tell a running amormon directly
```

See [docs/SCRIPTS.md](docs/SCRIPTS.md).

## Characters

You can add your own: see [docs/PACKS.md](docs/PACKS.md).

## Making a release

GitHub Actions tests every push (`ci.yml`) and builds releases (`release.yml`). Set the
version in `Cargo.toml`, run `cargo check` to update `Cargo.lock`, commit, then:

```sh
git tag v0.1.0
git push origin v0.1.0
```

A few minutes later the x86_64 and ARM builds appear on the Releases page.

## Licence

The program is licensed under the GNU GPL version 3 or later (`LICENSE`).

The art comes under its own licences. `amormon --credits` prints every source, artist
and licence:

- **Critters** are CC0, except the parrotlet, which is GPL-3.0-or-later like the program.
  See [assets/packs/critters/README.md](assets/packs/critters/README.md).
- **Espers** and **Scuttlers** are GPL-3.0-or-later like the program.
- **Tuxemon** monsters are CC BY-SA 4.0, with credits in
  [assets/packs/tuxemon/CREDITS.csv](assets/packs/tuxemon/CREDITS.csv).

The Wesnoth sprites are under the GNU GPL version 2 or later, © their artists,
who are credited file by file in
[assets/packs/wesnoth/CREDITS.csv](assets/packs/wesnoth/CREDITS.csv).
The pictures in `docs/cast/` are made from these sprites by `tools/draw_cast.py`, and each
keeps the licence of the art it shows.
These works are named only to credit them. This project is not affiliated with or
endorsed by the Battle for Wesnoth, Tuxemon or KDE projects.
