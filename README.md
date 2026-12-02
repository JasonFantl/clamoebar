<p align="center">
  <img src="demo/logo.svg" width="384" alt="A red-orange pixel blob on a top bar, with two small subagent blobs next to it">
</p>

# clamoebar

*Claude + amoeba + bar*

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
for details. Click it to open its session in VS Code. For a terminal or desktop
app session, on COSMIC it brings up the terminal window or the app, if it can
tell which. For VS Code's own terminal, that is the VS Code window. On GNOME it
only raises a VS Code window that has the project open.

Sessions are rarely closed, so a blob that has slept for an hour leaves the
bar. Right-click one to send it away sooner. Either way it comes back as soon
as its session does something.

Eight at once:

![Eight sessions at once](demo/eight.gif)

When a session finishes, its blob pops out of the bar for a moment. After more
than 2 minutes of work, it puts on a show:

![Three long tasks finishing](demo/long-task.gif)

<sub>Real Claude Code sessions, with scripted typing. Group activities were
made more frequent, and long tasks were shortened and their shows chosen.
Account details are hidden.</sub>

## Animations

Blobs wander all over the bar, slipping past the clock and each other, and do
small, quiet things, alone or with a neighbor. About every 30 seconds, one of
the bigger animations plays. Only one plays at a time, however many sessions you
have.

There are 244, all listed in [ANIMATIONS.md](ANIMATIONS.md):

- **154 on their own**: working, relaxing, waiting for you, hanging out of the
  bar, and playing with the clock and icons
- **63 together**: 34 for pairs, and 29 for groups
- **15 ways to get around**: along the bar, over or under the clock, and past
  other blobs
- **6 for finishing**
- **4 for groups of subagents**
- **2 for sleeping and compacting**

## Install

For Linux with GNOME or COSMIC (newer, and less tested). It should also run on
other Wayland desktops that support layer-shell, but that is untested. Needs
Python 3 and curl, but not root. The download is self-contained, for x86_64 and
ARM64.

```sh
curl -fsSL https://raw.githubusercontent.com/JasonFantl/clamoebar/main/install.sh | bash
```

This adds hooks to `~/.claude/settings.json` (after a backup), starts clamoebar,
and starts it again whenever you log in. Then restart your Claude Code sessions.

It was called critters until version 0.2. Installing clamoebar replaces
critters, and your `CRITTERS_` settings still work.

To build it yourself with [Rust](https://rustup.rs), clone the repo and run
`./install.sh --build`.

To remove everything:

```sh
curl -fsSL https://raw.githubusercontent.com/JasonFantl/clamoebar/main/install.sh | bash -s -- --uninstall
```

Settings are environment variables, listed at the top of
[src/main.rs](src/main.rs). For example, `CLAMOEBAR_BIG=60` plays a bigger
animation about once a minute, `CLAMOEBAR_FORGET=0` keeps sleepers on the bar, and `CLAMOEBAR_FPS=15` uses a little
less CPU than the usual 20.

## Privacy

Everything stays on your computer. Claude Code's hooks send events, including
prompts and tool input, to clamoebar on 127.0.0.1. It also checks new lines in
the transcripts of busy sessions, to notice when you press Esc. On GNOME, it
uses accessibility information to find the clock and icons, without reading
their text. On COSMIC, clicking a terminal or desktop app session reads the
titles of your open windows, and for a terminal also its session's title from
the transcript. It saves nothing.

Not made by or affiliated with Anthropic.

## License

[MIT](LICENSE)
