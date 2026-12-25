# Making the characters talk

Whatever your scripts print, the characters say: news, mail, build results, the weather.

## Scripts

Put an executable file in `~/.config/amormon/scripts/`, in any language, and restart
amormon. Every line it prints becomes a speech bubble.

```sh
mkdir -p ~/.config/amormon/scripts
cp examples/scripts/news.30m.py ~/.config/amormon/scripts/
```

The file name says how often to run it:

| Name            | Runs                                                       |
|-----------------|------------------------------------------------------------|
| `news.30m.py`   | at the start, and again 30 minutes after it finishes       |
| `weather.2h.sh` | every 2 hours; `s`, `m`, `h` and `d` work, from 5 seconds  |
| `watch.py`      | once; it may keep running and print whenever it likes      |

Start a line with `@` and a character or group to choose who speaks:

```sh
echo "@goblin The build is broken!"
echo "@birds Tweet from a friend"
```

If nobody by that name is about, somebody else says it.

Good to know:

- A script that keeps running must flush its output, as `print(..., flush=True)` does.
- Error output goes to the terminal amormon was started from; `amormon -v` shows more.
- Messages wait until a character is free, and while a fullscreen window is showing.
  At most 20 wait; after that the oldest are dropped. Long ones are cut at 240 characters.
- With the pomodoro timer on, messages wait for the break, `--say` included.
- The letters are plain and accented Latin ones; others show as a box.
- Scripts run as you, with all your rights. Only use ones you trust. What they print is
  only ever drawn, never run.
- Give anything that uses the network a time limit; a script that hangs is not repeated.

## Examples

In `examples/scripts/`:

- `hourly.1h.sh`: the time, every hour. A good one to start from.
- `news.30m.py`: headlines from any RSS or Atom feed.
- `mail.2m.py`: new mail from an IMAP account. Its first lines explain the setup.
- `notifications.py`: reads out every desktop notification, whichever program sent it.
  If your mail or chat program already notifies you, this is all you need.

Mail and notifications appear on your screen for anyone to see, so think of that before
sharing it.

## From anywhere else

To make a running amormon speak from a terminal, cron job or mail filter:

```sh
amormon --say "@volt The build is done"
```

It goes over D-Bus, so other programs can also call `Say` on `org.amormon.Amormon`
directly.

## Tips

Put your own in `~/.config/amormon/tips.txt`, one per line, to replace the built-in ones.
`--no-tips` turns them off, leaving only your scripts; `--no-scripts` does the opposite.
