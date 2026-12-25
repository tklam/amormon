# Making a character pack

A pack is a directory with a `pack.toml` and some PNG files. Put it in
`~/.local/share/amormon/packs/<name>/`, then check it with `amormon --list`.
To ship one with amormon, add it under `assets/packs/`.

```toml
name = "mypack"
title = "My characters"
license = "CC-BY-SA-4.0"      # required: say how the art may be used
credits = "CREDITS.csv"       # optional: text file shown by --credits
thanks = ["Ada", "Grace"]     # optional: artists to thank by name
source = "https://..."        # optional
strip_translucent = false     # drop every pixel that is not fully opaque (baked-in shadows)
team_color = false            # repaint Wesnoth's marker magentas in a random team colour

[[character]]
name = "cat"
speed = 50                    # pixels per second at scale 1
category = "Animals"          # optional: heading in --help and --list (default "Other")
flies = false                 # optional: true for birds, who fly instead of leaping and falling
teleports = false             # optional: true to vanish and reappear instead of leaping
evolves = ["lion"]            # optional: what it can turn into; one is picked at random
says = ["Meow."]              # optional: its own lines, said about half the time instead of a tip
strip_colors = ["283028"]     # optional: solid colours to remove, e.g. a painted shadow
[character.anims]
walk  = { frames = "cat-walk{1..8}.png", ms = 80 }
stand = { frames = "cat.png", ms = 1000 }

[[character]]
name = "lion"                 # an evolved form is a character like any other
speed = 60
[character.anims]
walk  = { frames = "lion.png", ms = 80, hop = 4 }  # no walk cycle? bounce 4 pixels high
stand = { frames = "lion.png", ms = 1000 }
```

| Animation | Needed | Used when                                   |
|-----------|--------|---------------------------------------------|
| `walk`    | yes    | walking and leaping                         |
| `stand`   | yes    | pausing, and in place of any missing one    |
| `idle`    | no     | fidgeting                                   |
| `sleep`   | no     | napping (without it, a "Zzz..." bubble)     |
| `held`    | no     | dragged by the mouse, falling, or parrying  |
| `fly`     | birds  | flying to another window, or fluttering down |
| `blink`   | teleporters | vanishing, then appearing: 0.8 seconds in all |
| `stretch` | no     | pomodoro breaks (without it, `stand` is drawn taller and shorter) |
| `attack`  | no     | striking in a fight (all lunge forward too) |

- A stretch lasts 12 seconds. Make `stretch` 6 or 12 seconds long, say, so it ends on its last frame.
- Draw characters **facing right** and upright. They are mirrored and rotated for you.
- Centre the character horizontally in the image. Empty space around it is cropped.
- The lowest solid row of an animation is taken as the ground.
- `{a..b}` counts through numbered files. Images can be up to 512×512.
