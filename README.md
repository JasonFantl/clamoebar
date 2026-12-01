# critters

A pixel blob for each of your Claude Code sessions. They live in your top bar
and show at a glance which sessions are working, which need you, and which are
done.

![One session starts subagents, then a second session joins in](demo/main.gif)

| Blob | Session |
|---|---|
| light waves that light up its edge | working |
| blinking green edge | needs you: a permission, question or plan |
| steady green edge | done |
| no edge | ready, with nothing new to see |
| squeezed between two plates | compacting |
| flat and asleep | left alone for a while (green edge if it had finished) |
| flat with a red edge | stopped by an API error |

Small blobs are subagents. Each project gets its own color. Hover over a blob
for details. Click it to open its session in VS Code; for a terminal session,
that only raises a VS Code window that has the project open.

Eight at once:

![Eight sessions at once](demo/eight.gif)

When a session finishes, its blob pops out of the bar for a moment. After more
than 2 minutes of work, it puts on a show:

![Three long tasks finishing](demo/long-task.gif)

<sub>Real Claude Code sessions, with scripted typing. Group activities were
made more frequent, and long tasks were shortened and their shows chosen.
Account details are hidden.</sub>

## Animations

There are 143:

- **95 on their own**: working, relaxing, waiting for you, hanging out of the
  bar, and playing with the clock and icons
- **22 together**, for two or more blobs
- **14 ways to get around**: along the bar, over or under the clock, and past
  other blobs
- **6 for finishing**
- **4 for groups of subagents**
- **2 for sleeping and compacting**

## Install

For Linux with GNOME. It also has an untested mode for other Wayland desktops
that support layer-shell. You need [Rust](https://rustup.rs), Python 3 and curl.

```sh
git clone https://github.com/JasonFantl/critters && cd critters
cargo build --release
install -Dm755 target/release/critters ~/.local/bin/critters
python3 install-hooks.py    # adds hooks to ~/.claude/settings.json, after a backup
~/.local/bin/critters &
```

Then restart your Claude Code sessions. To try it with made-up sessions, run
`critters --demo` while it is not already running.

To start it when you log in:

```sh
mkdir -p ~/.config/autostart
sed "s|^Exec=.*|Exec=$HOME/.local/bin/critters|" critters.desktop > ~/.config/autostart/critters.desktop
```

To remove the hooks, run `python3 install-hooks.py --remove`. Settings are
environment variables, listed at the top of [src/main.rs](src/main.rs).

## Privacy

Everything stays on your computer. Claude Code's hooks send events, including
prompts and tool input, to critters on 127.0.0.1. It also checks new lines in
the transcripts of busy sessions, to notice when you press Esc. On GNOME, it
uses accessibility information to find the clock and icons, without reading
their text. It saves nothing.

Not made by or affiliated with Anthropic.
