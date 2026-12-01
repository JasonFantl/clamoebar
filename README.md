# critters

One pixel blob per Claude Code session, living in your top bar, with little
white eyes. A working blob never sits still: it wobbles wildly, snaps into a
square and rolls, turns into a triangle and spins (and is dizzy after),
bounces, or melts into a puddle and springs back up so hard it launches into
the air. Light waves pulse out from its center and light up its whole edge. Subagents
bud off as small blobs that scurry around nearby, and when one finishes it runs back,
leaps in, and is absorbed. When a session is ready for you, its blob gets a
green outline, pops out of the bar for a moment with a name tag, and goes
straight back. Subagents move on their own, not with their parent.

It runs on Linux. It is built for and tested on GNOME (Wayland, through
Xwayland), and has an untested backend for compositors with wlr-layer-shell.
It is a personal project, not made by or affiliated with Anthropic.

## See it

Real Claude Code sessions in real terminals on a GNOME desktop, at three times
normal speed. Watch the top bar.

![Three sessions opening, working, asking, finishing and closing](demo/overview.gif)

The same recording at normal speed, one thing at a time:

**Opening sessions.** Each one gets a blob, in its project's color. With
nothing finished yet, it has no outline. Here one crosses under the clock on a
zipline.

![Opening two sessions](demo/open.gif)

**Working, then needing you.** Light waves while the blue one works, then a
blinking green outline while it waits for permission. Once it has an answer it
finishes, turns steady green, and pops out of the bar for a moment.

![A permission prompt](demo/needs-you.gif)

**Subagents.** Two small blobs bud off the orange one and move on their own. It
keeps working until they are done and Claude has read their reports.

![Two subagents](demo/subagents.gif)

**A long task finishes.** The orange one takes over the screen and knocks on the
glass. A little later, the pink one flies past with a banner.

![Big shows for long tasks](demo/finish.gif)

**Esc, then `/compact`.** Stopping the pink one clears its waves in about a
second, and it does not turn green, as nothing finished. Then it is squeezed
between two plates while it compacts.

![Interrupting and compacting](demo/esc-compact.gif)

**Closing sessions.** The blobs evaporate.

![Closing the sessions](demo/close.gif)

How it was recorded: in a separate 960x600 GNOME session, with a script opening
the terminals and typing. Claude's replies and everything the blobs do are
real. Long tasks counted from 20 seconds instead of 120 (`CRITTERS_LONG=20`),
group activities were more frequent (`CRITTERS_SOCIAL=25`), and the folder
names were picked to give different colors. The subscription name and session
ids were blanked out. The orange dot in the bar is GNOME's recording light.

The rest of the pictures below are drawn by critters itself, without a desktop.

Full size, one session's life: working, two subagents, done.

![stage](critters-stage.gif)

In the bar, next to blobs in other states:

![bar](critters-bar.gif)

## What they do all day

A blob in the bar is never just sitting there. It picks one activity after
another, 95 in all, from the pool that fits its mood, never one it did in its
last ten, and preferably not one any other blob did recently or is doing now.
Many randomize their details (which side, which gem, which fish), so even a
repeat looks different. Every so often, blobs that are free do something
together.

- **Working:** mining a rock for a gem, hammering on an anvil, digging down
  into the bar and popping out with a coin, juggling, typing on a tiny laptop,
  stacking a block tower (which topples), shoving a boulder, sawing a log,
  stirring a cauldron (which puffs), weightlifting, a hamster wheel,
  stargazing, trampoline jumps (the last one off the top of the screen), a
  Kirby-style inhale and star spit, puffing up and floating, kicking a ball, a
  paper plane, growing a flower, and the shape play: wobble, square roll,
  triangle spin, bounces, and the puddle launch.
- **Off the edge of the bar, down into the screen:** a rope swing, a bungee
  jump, fishing (catch, then eat), a yo-yo, peekaboo.
- **Things that happen to it:** a rock rolls in and it jumps it, an apple bonks
  it on the head, a rain cloud and an umbrella, a butterfly it lunges at, a bird
  landing on its head, a spider dropping in.
- **Waiting, relaxed** (finished, waiting for your next prompt): coffee,
  reading, bubbles, guitar, knitting, meditating, yawning, looking around,
  sneezing, napping. Relaxed blobs rest several seconds between activities.
- **Waiting on you** (blocked on a prompt): checking a pocket watch, tapping,
  jumping for attention, holding up a sign, pacing.
- **Longer stories:** plants a seed under the bar, waters it, and watches a
  tree grow down the screen and off the bottom, then chops it and watches it
  fall away (22 seconds); digs a shaft down into the screen, finds a chest, and
  climbs back up with a coin; rolls and stacks a snowman, decorates it, and
  watches the sun melt it (then eats the carrot); builds a rocket, blasts off
  the top of the screen, and floats back down by parachute.
- **Tricks only a blob can do:** splits in two and merges back with a gulp,
  reaches out a stretchy arm to grab an apple, teleports in a burst of its own
  pixels, pulls a tiny blob out of a magic hat, scratches an itch with a bit of
  itself.
- **More play:** archery, rolling up into a ball and slamming into a wall
  (stars, then walking it off), spinning until it is wide and dizzy and falls
  over, a computer whose build goes green, skateboarding with a kickflip, a
  pogo stick, blowing up a balloon until it pops, flying a kite out over the
  screen, painting a picture pixel by pixel, flipping pancakes (the last one
  lands on its head), basketball (one miss), drums, a donut, a shower, a hula
  hoop, a moonwalk, a tightrope strung under the bar, zoomies, hiccups,
  stretching, singing, a party horn, and hiding in a cardboard box.
- **Waiting on you, now more sulky:** leaning over the edge of the bar to peer
  down at your windows, sulking under its own raincloud, a stomping tantrum.
- **Together:** a synchronized dance party, a stadium wave, a conga line,
  catch, high fives, leapfrog, stacking on each other's heads, a chat, tug of
  war, hockey (with a goal), a campfire with marshmallows, tag (the chaser
  turns at the end and the pack runs back), two blobs merging into one big
  blob and splitting again, sumo, a seesaw, jump rope (two swing, the rest
  jump), hide and seek in the bar, a snowball fight, copycat, a group photo,
  dominoes, and a choir. Some need three blobs.
- **Subagents together:** now and then a blob's subagents stop running
  errands and do something as a group: go for a walk on leashes, form a train
  that hops over the parent's head, bolt off in every direction with wide eyes,
  or climb on each other into a little pyramid.

They are not busy every second. Between activities a blob idles: it wanders
along the bar with little hops, stops, looks around. Working blobs idle for a
few seconds and wander a lot; relaxed ones sit for five to fifteen seconds and
only sometimes wander. Activities start wherever the blob happens to be, and
every handoff, including one cut short by a state change or a group act, is
blended over a third of a second, so nothing ever jumps.

**Sleep.** A session you left alone after it finished falls asleep: it melts
flat, breathes slowly, Z's drift up, a snore bubble grows and pops, and now
and then it rolls over. Sleep redraws only a few times a second. When the
session wakes, so does the blob, with a start.

![tour](critters-tour.gif)

The full catalog, six moments of each:
[critters-catalog.png](critters-catalog.png) (the first batch, drawn with the
older, fainter working wave) and
[critters-catalog-new.png](critters-catalog-new.png) (the second).

Some of the longer ones, back to back:

![reel](critters-reel.gif)

Subagents on a leash, as a train, scattering, and in a pyramid:

![subagents](critters-subagents.gif)

**Poking.** Hovering over a blob makes it jiggle and blink in surprise.

## Getting around

Blobs have no fixed places. They use every free stretch of the bar, and each
claims the room it needs, props and subagents included. Claims never overlap,
so blobs at rest, doing activities, or travelling along the bar are not drawn
over each other. If an activity does not fit where a blob is, the blob first
goes somewhere it does. Group acts start once everyone has come together.

Two things can still pass over others: the rocket, which flies above their
heads, and shows, which use the whole screen.

- **Along the bar:** walking, tumbling, skateboarding, and golf (tee off at a
  flag, then run over and pick up the ball).
- **Past the clock, when nobody is in the way:** under it by monkey bars,
  upside down like a gecko, on a rope, on a zipline, or with a balloon. Over it
  by flattening out and oozing, or by pole vault.
- **Past anything:** a little rocket, a cannon, or a tunnel. Blobs on their way
  to meet others use these more.

A blob with subagents stays near them, and does not join group acts.

**The things in the bar.** On GNOME, a small Python helper
(`src/panel_items.py`, built into the program) asks the accessibility tree once
a minute where the workspaces, clock and icons are. It reads positions, roles
and whether things are showing, never their text. The names of running apps
are read only until it finds GNOME Shell. Blobs keep off those things, and next
to them they lean (and slip), shove, knock, polish, or nod along to the
ticking. Without python3-gobject, blobs use fixed stretches instead
(`CRITTERS_FREE`) and skip those five.

**Out of the bottom of the bar**, new: hanging like a bat, pull-ups, a drip, a
swing seat, a window washer, and a bucket that brings something up.

## Shows: getting your attention

Blobs live in the bar. The only thing that takes one out is a show when its
session finishes, meaning its turn is over and all its subagents are done. A
show lasts a few seconds and always ends back in the bar.

- **Any finish:** the blob pops out just under the bar with a "DONE: PROJECT"
  tag, hops, and goes back. 2.6 seconds.
- **A long one** (at least `CRITTERS_LONG` seconds of work, default 120): one
  of a victory lap bouncing across the bottom of the screen, a flyby towing a
  banner, fireworks, growing huge and knocking on the glass, or a confetti
  shower. 4 to 6 seconds.

Permission prompts and errors stay in the bar, and so does a turn you
interrupted. If you want a reminder about unanswered prompts, set
`CRITTERS_NAG` to a number of seconds: the blob then knocks or does a lap
after that long, and every two minutes until you answer or click it.

Clicks pass through the show to whatever is underneath, except on the blob
itself. `CRITTERS_SHOWS=0` turns them off.

![shows](critters-shows.gif)

## What they tell you

| Blob | Meaning |
|---|---|
| **light waves pulsing out, lighting up the whole edge about once a second**, shape-shifting | working |
| a squish | one tool call. A blob that moves without squishing is thinking |
| a shiver, eyes squeezed shut | a tool call failed |
| small blobs around it, each with its own light pulse | running subagents |
| a small blob leaping back in | that subagent finished |
| blinking green outline, little hops, eyes up at you | needs you: a permission prompt, a question, a plan to approve, an MCP server's form or link, or Enter after a usage limit |
| no outline and no wave, calm | ready for a prompt with nothing finished to look at: new, resumed, cleared, or stopped by you |
| squeezed smaller between two plates, with the working wave | compacting the conversation |
| steady green outline, calm and round, slow blinks | finished its turn and all its subagents, waiting for your next prompt |
| melted flat, eyes closed | left alone for a while. Green outline only if it finished something |
| grey puddle, red outline, eyes closed | its turn died on an API error |
| dotted marker in its color | its bar slot, while it is out for a show |
| evaporates | the session ended |

**Eyes.** Blinks follow animators' timing: two frames closing, a hold, three
opening, every 2 to 4 seconds while working and 4 to 7 when idle, with the
occasional double blink. Eyes dart around while working, blink on big darts,
glance at a subagent as it buds off or comes home, go wide when launched,
squeeze shut on a splat, look where the blob is going, and follow your cursor
when you hover. Idle blobs still blink, but the program sleeps between blinks
instead of redrawing.

The tag (hover a blob)
shows the project, the start of the first prompt you gave that session, and
the status with how long it has been in it and how many subagents are running.

**Telling them apart.** Color comes from the project directory, so a repo's
sessions are one color family, and a second session in the same repo is
shifted in hue. Project colors skip red and green, which are reserved for
"error" and "ready".

**Clicking.** Left-click opens that session in VS Code. Either button stops
any reminders about its current prompt. Everywhere else, clicks go straight
through to whatever is underneath.

**Staying put.** `CRITTERS_SHOWS=0` keeps every blob in the bar, even when it
finishes. The green outline alone tells you a session is ready.

## Install

```sh
# 1. Build it. Needs Rust (https://rustup.rs, or your distribution's cargo).
cargo build --release
install -Dm755 target/release/critters ~/.local/bin/critters

# 2. Watch the demo to learn the vocabulary (fake sessions, loops forever).
#    It runs for real on your screen. Stop any running copy first.
critters --demo

# 3. Point Claude Code at it. Adds hooks to ~/.claude/settings.json, keeps
#    yours, writes a backup first. Reload VS Code windows afterwards.
python3 install-hooks.py

# 4. Run it for real, and start it at login.
critters &      # or: systemd-run --user --unit=critters --collect ~/.local/bin/critters
mkdir -p ~/.config/autostart
sed "s|^Exec=.*|Exec=$HOME/.local/bin/critters|" critters.desktop > ~/.config/autostart/critters.desktop
```

On GNOME it also uses `python3-gobject` (Fedora has it already) to find the
clock and icons. It works without. `~/.local/bin` needs to be on your `PATH`
to run `critters` by name.

To uninstall the hooks: `python3 install-hooks.py --remove`. After an update,
run `install-hooks.py` again, in case it uses new ones.

## Privacy

Nothing leaves your computer. critters listens on 127.0.0.1 only and refuses
requests from web pages. Other programs on your computer can send it events.
Hooks send it everything Claude Code gives them, including prompts and tool
input. It keeps only what it shows: the folder, the start of your first
prompt, and the state, all in memory.

Interrupting Claude sends no hook, so while a session is busy critters also
reads what is added to its transcript, once a second. It looks for the line
saying you interrupted it and, while compacting, for any new line on your side
of the conversation. The first time, it starts up to 64 KB back. It keeps none
of it. See `src/transcript.rs`.

## Tuning

| Variable | Default | |
|---|---|---|
| `CRITTERS_BAR_H` | 32 | height of your top panel in logical pixels. Set it to your panel size |
| `CRITTERS_FREE` | found automatically | where blobs may go, as from-to pairs: fractions of the width, or pixels. Without the helper: `0.18-0.445,0.555-0.91`. Setting it turns off the helper |
| `CRITTERS_BAR_R` | 0.28 x `BAR_H` | blob radius in the bar |
| `CRITTERS_R` | 26 | blob radius during a show |
| `CRITTERS_BAR_PIXEL` | 2 | logical pixels per blob pixel in the bar |
| `CRITTERS_PIXEL` | 3 | logical pixels per blob pixel during a show |
| `CRITTERS_STAY` | 0 | 1 = same as `CRITTERS_SHOWS=0` |
| `CRITTERS_SOCIAL` | 45 | average seconds between group activities |
| `CRITTERS_SHOWS` | 1 | 0 = never leave the bar, even on finishing |
| `CRITTERS_LONG` | 120 | seconds of work that earn a big show instead of the quick pop-out |
| `CRITTERS_NAG` | 0 | seconds a prompt waits before the first reminder. 0 = no reminders |
| `CRITTERS_SLEEP` | 180 | seconds after finishing before a blob falls asleep |
| `CRITTERS_PORT` | 7357 | must match the port in `install-hooks.py` |
| `CRITTERS_BACKEND` | auto | `wayland` (layer-shell) or `x11`. Auto uses layer-shell if there is one |
| `CRITTERS_SCALE` | 1 | X11 only: device pixels per logical pixel, a whole number |
| `CRITTERS_LOG` | 0 | 1 = print each hook event received (names, ids and directory, never prompts) and, on X11, each status change |
| `CRITTERS_OPEN` | see `main.rs` | shell snippet run on left-click. `$1` is the project dir, `$2` the session id |

`critters --catalog DIR` renders six moments of every activity,
`critters --shows DIR` every show,
`critters --tour DIR` the tour above, `critters --reel DIR` the longer
activities, `critters --kids DIR` the subagent group acts,
`critters --frames DIR` the bar animation,
`critters --frames DIR --stage` the full-size one, and
`critters --mock out.ppm` renders a fake desktop with blobs in several
states. Neither needs a compositor.

## How it works

Claude Code hooks run `curl` on 17 events (session start and end, compacting, prompts,
tool calls, permission requests, subagents, stop, API errors) and POST the
event's JSON to `127.0.0.1:7357`. If critters is not running, curl fails
silently and Claude Code carries on. critters keeps one state per
`session_id`, and subagents by `agent_id`, and draws everything into a single
transparent overlay above the panel. Where the compositor has wlr-layer-shell,
that is a layer surface. GNOME does not, so there it is an X11
override-redirect window shown through Xwayland (`src/x11.rs`), one pixel
shorter than the monitor so that GNOME does not take it for a fullscreen app
and hide the panel. Only the blobs and their
tags accept input.

Each blob is a metaball field sampled on a coarse pixel grid fixed to the
screen: every ball adds a smooth bump that falls to zero at twice its radius,
and a cell is filled where the sum crosses a threshold. A subagent
budding off or leaping back in is another, smaller ball in its parent's field,
so the two pull apart and merge with no special cases. In between, each is its
own field with its own position on the screen.
Shapes come from three knobs per ball: a superellipse exponent (round to
square), a strong three-lobe wave (triangle), and a few drifting waves on the
radius (the wobble), plus squash and stretch.

Every activity is a pure function of time (`src/activities.rs` and
`src/more.rs`): given how far
in it is, it returns where the blob is, what shape it is easing toward, where
its eyes look, and its props, which are pixel sprites, lines and dots drawn
on the same grid. Pure functions make each one self-contained and testable;
the tests check that every activity and group act starts and ends at home,
stays finite, and never jumps more than a body width between frames (except
while the blob is invisible, mid-teleport or inside its rocket). An activity
can also add balls of the blob's own stuff to its field: that is how it splits
in two or reaches out an arm. Subagents running errands are drawn as their
own small fields, so two that bump into each other stay two and can stand on
each other's heads. Hanging activities give the blob a free center instead of a spot
on the ground, which is how it can dangle off the bar. Everything is drawn on the CPU into a shared-memory buffer, only
where blobs were and are.

Left-click raises that project's VS Code window (directly on X11, otherwise by
running `code <project dir>`), then, unless the session is in a terminal, opens `vscode://anthropic.claude-code/open?session=<id>`, which the
Claude Code extension handles by focusing that session's tab, or resuming it.

## Known gaps

Tested on Fedora 43, GNOME Shell 49.9 (Wayland), 1920x1080 at scale 1. The
screenshots, clicks, hover and click-to-focus were checked in a separate
headless copy of GNOME Shell without extensions, using stand-in VS Code
windows. On a real desktop, what it draws was checked, as were the hooks from
real terminal sessions, including subagents, questions, interrupts and
compacting.

- Fixed: as the first X11 program in a session, which it can be at login, it
  ran but GNOME never showed it. Checked in fresh headless sessions, but not
  yet after a real login. If that ever happens, restart critters.
- Not yet checked: the VS Code extension's own hooks, opening the right
  session tab after a click, the real panel with its extensions, starting at
  login, more than one monitor, scales other than 1, and the layer-shell
  backend (COSMIC, Sway and others).
- On GNOME, blobs are hidden while the Activities overview is open.
- Clicking raises a VS Code window only if it runs through X11 and its title
  contains the project folder's name. Two windows on folders with the same
  name cannot be told apart. Otherwise it falls back to `code <dir>`.
- Clicking a terminal session raises a VS Code window that has that folder
  open, if there is one. It cannot raise a terminal window. It never resumes
  the session in VS Code, which would run it twice.
- Projects get their color from their path, so two can look alike.
- Interrupting Claude sends no hook, so critters looks for it in the
  transcript (see Privacy). Tried with real terminal sessions: while writing,
  during a command, and on a question. Each took about a second. It depends on
  the exact wording Claude Code 2.1.333 uses, so an update could break it.
  Not tried in the VS Code extension.
- A cancelled compaction sends no hook either. critters notices in the
  transcript (tried once, for `/compact`), and gives up after 5 minutes.
- Claude Code lists the hooks it ran, with their commands, after `/compact`.
- MCP forms and links, and the Enter after a usage limit, follow the hooks
  documentation. They have tests but have not been tried for real.
- `Stop` fires when the main agent's turn ends, even with background subagents
  still running, and Claude reads their reports afterwards, often one at a
  time. The blob stays "working" until they have finished and been read, or
  for 6 seconds if Claude does not pick a report up. Six real sessions with
  two subagents each showed "done" exactly once. If a subagent goes away without a
  `SubagentStop`, the blob can stay on
  "working" until that subagent has been silent for 15 minutes.
- Approving a permission prompt sends no event. A blob keeps its outline
  until the approved tool finishes (or you click it). Only the agent that
  asked can clear it, but parallel tools in that same agent still can.
- Measured: about 2% of one core with four busy demo blobs, and 0.0 to 0.2%
  idle. This is critters alone, not the compositor's or Xwayland's share.
- In a 32px panel blobs and subagents are small, and jumps have about 10px
  of headroom. Some activities draw over the window under the bar for a few
  seconds; clicks pass through them. A new panel item can be covered for up to a
  minute, until the helper sees it and the blob moves.
- One monitor: the primary one on X11, the compositor's pick on layer-shell.
- If Xwayland restarts, critters exits and has to be started again.
- Only local sessions. Sessions on other machines cannot reach
  127.0.0.1:7357.
