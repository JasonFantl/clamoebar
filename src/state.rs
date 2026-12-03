//! What each Claude Code session is doing, derived only from hook events.
//! No drawing here, so it can be tested without a compositor.

use serde_json::Value;
use std::collections::HashMap;
use std::time::{Duration, Instant, SystemTime};

/// When a background subagent finishes, Claude usually picks its report up
/// within a few seconds. Wait this long for that before calling it done.
pub const SETTLE: Duration = Duration::from_secs(6);
/// A subagent silent this long is assumed gone without a SubagentStop. Longer
/// than the longest foreground command (10 minutes).
pub const SUBAGENT_STALE: Duration = Duration::from_secs(15 * 60);
/// A cancelled compaction sends no hook. Never show one for longer than this.
pub const COMPACT_MOST: Duration = Duration::from_secs(5 * 60);
/// How long after finishing a session falls asleep. Override with CLAMOEBAR_SLEEP
/// (seconds).
pub const DEFAULT_SLEEP: Duration = Duration::from_secs(3 * 60);
/// How long a blob sleeps before it leaves the bar. Sessions are rarely closed,
/// so otherwise the bar fills up with sleepers. Any event brings it back.
/// Override with CLAMOEBAR_FORGET (seconds, 0 = never).
pub const DEFAULT_LEAVE: Duration = Duration::from_secs(60 * 60);
/// Sessions that went silent without a SessionEnd (window closed, crash) are dropped.
pub const FORGET_AFTER: Duration = Duration::from_secs(8 * 60 * 60);
pub const STUMBLE_FOR: Duration = Duration::from_millis(900);

/// A show to put on: the only thing that takes a blob out of the bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fanfare {
    /// The session finished: a quick pop out of the bar.
    Finished,
    /// It finished a long stretch of work: one of the big shows.
    LongFinished,
    /// A prompt has been waiting too long. Off unless `nag_after` is set.
    Nag,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// Waiting for a prompt with nothing finished to look at: new, resumed,
    /// cleared, or stopped by you. Green is only for things that finished.
    Idle,
    /// Running tools or thinking.
    Working,
    /// Blocked on a permission prompt or a question for you.
    NeedsYou,
    /// Finished its turn, waiting for your next prompt.
    Done,
    /// Finished a while ago and you have not come back.
    Asleep,
    /// The turn died on an API error.
    Error,
    /// The session ended. The blob evaporates and is removed.
    Leaving,
}

impl Status {
    pub fn word(self) -> &'static str {
        match self {
            Status::Idle => "READY",
            Status::Working => "WORKING",
            Status::NeedsYou => "WAITING ON YOU",
            Status::Done => "DONE",
            Status::Asleep => "ASLEEP",
            Status::Error => "ERROR",
            Status::Leaving => "BYE",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Session {
    pub id: String,
    /// Directory from the first event seen. Usually the VS Code workspace root.
    pub cwd: String,
    pub name: String,
    /// Stable per project: sets the color family.
    pub seed: u64,
    /// Stable per session: sets markings.
    pub session_seed: u64,
    /// How many sessions in the same project already existed when this one
    /// appeared. Siblings get different head shapes from this.
    pub variant: u8,
    /// Session title, or the start of the first prompt. Tells same-repo sessions apart.
    pub title: String,
    /// Its name in the transcript: given by you or the desktop app, or else
    /// Claude's. Shown instead of `title` when there is one.
    pub named: String,
    /// Its transcript file. See `transcript`.
    pub transcript: String,
    /// When you last sent it a prompt, or we first heard of it.
    prompted_at: SystemTime,
    /// Summarizing the conversation to make room, since when.
    compacting: Option<(Instant, SystemTime)>,
    /// Finished something you may not have looked at yet, even if it has
    /// fallen asleep since.
    pub finished: bool,
    /// Where it runs: "cli", "claude-vscode", "claude-desktop", or empty if unknown.
    pub host: String,
    /// Which terminal, from TERM_PROGRAM: "vscode" for VS Code's own, "none",
    /// or empty if its hooks are too old to say.
    pub term: String,
    /// Who is blocked on you while in NeedsYou: a subagent's id, or None for
    /// the main thread.
    asker: Option<String>,
    /// You clicked it since its last change, so it does not nag.
    pub acked: bool,
    pub status: Status,
    pub since: Instant,
    pub last_event: Instant,
    /// Tool calls not yet turned into a squish.
    pub kicks: u32,
    /// Running subagents, by agent_id, oldest first.
    pub subagent_ids: Vec<String>,
    /// When each of them last sent an event.
    subagent_seen: HashMap<String, Instant>,
    /// The main thread's turn ended. With subagents still running, the session
    /// is still working.
    turn_over: bool,
    /// Subagents that finished, but whose reports Claude has not read yet. It
    /// may read them one at a time, with a turn for each.
    unread: Vec<String>,
    /// The turn is over and so are its subagents: done at this time, unless
    /// Claude picks up a report first.
    done_at: Option<Instant>,
    anon: u32,
    pub stumble_until: Option<Instant>,
    /// Right-clicked away, or asleep for `leave_after`. Comes back on the next event.
    pub hidden: bool,
    /// When the current stretch of work began.
    pub work_since: Option<Instant>,
    /// A show waiting to be put on.
    pub fanfare: Option<Fanfare>,
    pub last_nag: Option<Instant>,
}

pub struct World {
    pub sessions: Vec<Session>,
    pub sleep_after: Duration,
    /// An asleep blob leaves the bar after this long. None = never.
    pub leave_after: Option<Duration>,
    /// Shows on or off.
    pub fanfare: bool,
    /// A stretch of work at least this long earns a big show when it finishes.
    pub long: Duration,
    /// If set, a prompt unanswered this long gets a show, then again every `nag_every`.
    pub nag_after: Option<Duration>,
    pub nag_every: Duration,
}

impl Default for World {
    fn default() -> Self {
        World {
            sessions: vec![],
            sleep_after: DEFAULT_SLEEP,
            leave_after: Some(DEFAULT_LEAVE),
            fanfare: true,
            long: Duration::from_secs(120),
            nag_after: None,
            nag_every: Duration::from_secs(120),
        }
    }
}

impl Session {
    /// Compacting, and nothing more important to show.
    pub fn is_compacting(&self) -> bool {
        self.compacting.is_some() && !matches!(self.status, Status::NeedsYou | Status::Error | Status::Leaving)
    }

    /// Shows the working wave.
    pub fn looks_busy(&self) -> bool {
        self.status == Status::Working || self.is_compacting()
    }

    /// There is something Esc would stop.
    pub fn can_be_interrupted(&self) -> bool {
        matches!(self.status, Status::Working | Status::NeedsYou) || self.compacting.is_some()
    }

    /// The main thread stopped. That is only "done" if no subagent is running.
    fn end_turn(&mut self, now: Instant) {
        self.turn_over = true;
        let next = if self.subagent_ids.is_empty() && self.unread.is_empty() {
            self.done_at = None;
            Status::Done
        } else if self.subagent_ids.is_empty() && self.status == Status::Working {
            // One finished just before the turn did. Claude is about to start
            // again to read its report.
            self.done_at = Some(now + SETTLE);
            Status::Working
        } else if self.subagent_ids.is_empty() {
            self.done_at = None;
            Status::Done
        } else if self.status == Status::NeedsYou && self.asker.as_ref().is_some_and(|a| self.subagent_ids.contains(a)) {
            // A running subagent is still waiting on you.
            Status::NeedsYou
        } else {
            Status::Working
        };
        if self.status != next {
            self.status = next;
            self.since = now;
        }
    }

    /// Call after a subagent goes away.
    fn settle(&mut self, now: Instant) {
        if self.turn_over && self.subagent_ids.is_empty() && self.status == Status::Working {
            self.done_at.get_or_insert(now + SETTLE);
        }
    }

    /// Bookkeeping for a status change. A new state is news again, even if you
    /// clicked the last one away. `quiet` means it is not.
    fn status_changed(&mut self, before: Status, quiet: bool, fanfare_on: bool, long: Duration, now: Instant) {
        self.acked = quiet;
        self.last_nag = None;
        self.finished = self.status == Status::Done;
        match self.status {
            Status::Working => {
                self.work_since.get_or_insert(now);
            }
            Status::NeedsYou => {}
            Status::Done => {
                if fanfare_on && !quiet && before == Status::Working {
                    let worked = self.work_since.map(|w| now.duration_since(w));
                    let big = worked.is_some_and(|d| d >= long);
                    self.fanfare = Some(if big { Fanfare::LongFinished } else { Fanfare::Finished });
                }
                self.work_since = None;
            }
            _ => self.work_since = None,
        }
    }
}

/// A background task's report, rather than something you typed.
fn is_report(prompt: &str) -> bool {
    prompt.trim_start().starts_with("<task-notification>") || prompt.contains("\n<task-notification>")
}

/// The longest title on a tag.
pub const TITLE_MAX: usize = 24;

/// Keep only characters the pixel font can draw; squash the rest to spaces.
/// If it is too long, end it at a space rather than halfway through a word.
pub fn clean_title(raw: &str, max: usize) -> String {
    let mut out = String::new();
    let mut cut = false;
    for c in raw.chars() {
        let c = c.to_ascii_uppercase();
        let ok = c.is_ascii_alphanumeric() || "-_./!".contains(c);
        let c = if ok { c } else { ' ' };
        if c == ' ' && (out.is_empty() || out.ends_with(' ')) {
            continue;
        }
        if out.chars().count() >= max {
            cut = c != ' ';
            break;
        }
        out.push(c);
    }
    if cut {
        if let Some(i) = out.rfind(' ').filter(|i| *i >= max / 2) {
            out.truncate(i);
        }
    }
    out.trim_end().to_string()
}

pub fn fnv1a(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    // Final mix so similar paths still get different looks.
    h ^= h >> 33;
    h = h.wrapping_mul(0xff51afd7ed558ccd);
    h ^= h >> 33;
    h
}

fn basename(path: &str) -> String {
    let trimmed = path.trim_end_matches('/');
    let name = trimmed.rsplit('/').next().unwrap_or(trimmed);
    if name.is_empty() { "?".into() } else { name.to_string() }
}

impl World {
    pub fn get(&self, id: &str) -> Option<&Session> {
        self.sessions.iter().find(|s| s.id == id)
    }

    fn get_or_create(&mut self, id: &str, cwd: Option<&str>, now: Instant) -> &mut Session {
        if let Some(i) = self.sessions.iter().position(|s| s.id == id) {
            let s = &mut self.sessions[i];
            if s.cwd.is_empty() {
                if let Some(c) = cwd {
                    s.cwd = c.to_string();
                    s.name = basename(c);
                    s.seed = fnv1a(c);
                }
            }
            return s;
        }
        let cwd = cwd.unwrap_or("").to_string();
        let variant = if cwd.is_empty() {
            0
        } else {
            // Lowest variant not already taken by a live sibling.
            (0u8..).find(|v| !self.sessions.iter().any(|s| s.cwd == cwd && s.variant == *v)).unwrap()
        };
        self.sessions.push(Session {
            id: id.to_string(),
            name: if cwd.is_empty() { "?".into() } else { basename(&cwd) },
            seed: fnv1a(if cwd.is_empty() { id } else { &cwd }),
            session_seed: fnv1a(id),
            variant,
            title: String::new(),
            named: String::new(),
            transcript: String::new(),
            prompted_at: SystemTime::now(),
            compacting: None,
            finished: false,
            host: String::new(),
            term: String::new(),
            asker: None,
            acked: false,
            cwd,
            // A session we first hear about mid-flight is assumed to be working;
            // the event itself corrects this below.
            status: Status::Working,
            since: now,
            last_event: now,
            kicks: 0,
            subagent_ids: vec![],
            subagent_seen: HashMap::new(),
            turn_over: false,
            unread: vec![],
            done_at: None,
            anon: 0,
            stumble_until: None,
            hidden: false,
            // First heard of mid-work: count the work from now.
            work_since: Some(now),
            fanfare: None,
            last_nag: None,
        });
        self.sessions.last_mut().unwrap()
    }

    /// Apply one hook event. Returns true if anything visible changed.
    pub fn apply(&mut self, ev: &Value, now: Instant) -> bool {
        let Some(id) = ev.get("session_id").and_then(Value::as_str) else { return false };
        let Some(name) = ev.get("hook_event_name").and_then(Value::as_str) else { return false };
        let cwd = ev.get("cwd").and_then(Value::as_str);

        // A session we never saw end should not be revived by its own late events.
        if name == "SessionEnd" && self.get(id).is_none() {
            return false;
        }
        // One that already left the bar should not come back just to say bye.
        if name == "SessionEnd" && self.get(id).is_some_and(|s| s.hidden) {
            self.remove(id);
            return false;
        }

        let (fanfare_on, long) = (self.fanfare, self.long);
        let known = self.get(id).is_some();
        let s = self.get_or_create(id, cwd, now);
        s.last_event = now;
        s.hidden = false;
        if let Some(h) = ev.get("clamoebar_host").and_then(Value::as_str).filter(|h| !h.is_empty()) {
            s.host = h.to_string();
        }
        if let Some(t) = ev.get("clamoebar_term").and_then(Value::as_str).filter(|t| !t.is_empty()) {
            s.term = t.to_string();
        }
        let before = (s.status, s.kicks, s.subagent_ids.len(), s.stumble_until, s.is_compacting());

        let set = |s: &mut Session, st: Status| {
            if s.status != st {
                s.status = st;
                s.since = now;
            }
        };

        // Subagents' tool events carry the parent's session_id plus their own
        // agent_id. Only whoever asked can clear a prompt, so a busy subagent
        // does not hide another's. And once a session is done, which takes
        // all its subagents finishing, a late event from one is not new work.
        let agent = ev.get("agent_id").and_then(Value::as_str);
        if let Some(seen) = agent.and_then(|a| s.subagent_seen.get_mut(a)) {
            *seen = now;
        }
        if let Some(t) = ev.get("transcript_path").and_then(Value::as_str).filter(|_| agent.is_none()) {
            s.transcript = t.to_string();
        }
        let main_busy = match name {
            "UserPromptSubmit" | "UserPromptExpansion" | "StopFailure" | "SessionEnd" => true,
            "SessionStart" => ev.get("source").and_then(Value::as_str) != Some("compact"),
            "PreToolUse" | "PostToolUse" | "PostToolUseFailure" | "PostToolBatch" | "PermissionRequest" | "PermissionDenied" => agent.is_none(),
            _ => false,
        };
        if main_busy {
            s.turn_over = false;
            s.done_at = None;
        }
        // Anything else from the main thread means compacting is over.
        if main_busy || matches!(name, "Stop" | "PostCompact" | "SessionStart") {
            s.compacting = None;
        }
        let resumes = match s.status {
            Status::NeedsYou => s.asker.as_deref() == agent,
            Status::Done | Status::Idle | Status::Asleep => agent.is_none(),
            Status::Leaving => false,
            _ => true,
        };

        match name {
            "SessionStart" => {
                let source = ev.get("source").and_then(Value::as_str).unwrap_or("startup");
                // Compacting happens mid-work. Every other start waits for a prompt.
                if source != "compact" {
                    set(s, Status::Idle);
                    s.kicks = 0;
                    s.subagent_ids.clear();
                    s.subagent_seen.clear();
                    s.unread.clear();
                }
                if let Some(t) = ev.get("session_title").and_then(Value::as_str) {
                    s.title = clean_title(t, TITLE_MAX);
                }
            }
            "UserPromptSubmit" | "UserPromptExpansion" => {
                s.prompted_at = SystemTime::now();
                // Reports come as prompts too, with the subagent's id in them.
                if let Some(p) = ev.get("prompt").and_then(Value::as_str) {
                    let before = s.unread.len();
                    s.unread.retain(|id| !p.contains(id.as_str()));
                    if is_report(p) && s.unread.len() == before && before > 0 {
                        // Not by a name we know: take it to be the oldest.
                        s.unread.remove(0);
                    }
                }
                if s.title.is_empty() {
                    if let Some(p) = ev.get("prompt").and_then(Value::as_str).filter(|p| !is_report(p)) {
                        s.title = clean_title(p, TITLE_MAX);
                    }
                }
                set(s, Status::Working)
            }
            "PreToolUse" => {
                if resumes {
                    set(s, Status::Working);
                }
                s.kicks = (s.kicks + 1).min(8);
            }
            "PostToolUse" | "PermissionDenied" | "PostToolBatch" | "ElicitationResult" => {
                // One it waited for reports through the tool call instead.
                if name == "PostToolUse" && agent.is_none() && !s.unread.is_empty() && matches!(ev.get("tool_name").and_then(Value::as_str), Some("Agent" | "Task")) {
                    let report = ev.get("tool_response").map(Value::to_string).unwrap_or_default();
                    s.unread.retain(|id| !report.contains(id.as_str()));
                }
                if resumes {
                    set(s, Status::Working);
                }
            }
            "PostToolUseFailure" => {
                if resumes {
                    set(s, Status::Working);
                }
                s.stumble_until = Some(now + STUMBLE_FOR);
            }
            "PreCompact" => {
                s.compacting = Some((now, SystemTime::now()));
                // First heard of when you ran /compact: it was not working.
                if !known && ev.get("trigger").and_then(Value::as_str) == Some("manual") {
                    set(s, Status::Idle);
                }
            }
            // These also come for AskUserQuestion and ExitPlanMode, in every mode.
            "PermissionRequest" | "Elicitation" => {
                set(s, Status::NeedsYou);
                s.asker = agent.map(str::to_string);
            }
            "Notification" => {
                match ev.get("notification_type").and_then(Value::as_str) {
                    // Not agent_needs_input: that is about another session,
                    // which sends its own events. quota_auto_resume_stale waits
                    // for you to press Enter.
                    Some("permission_prompt" | "elicitation_dialog" | "elicitation_url_dialog" | "quota_auto_resume_stale") => {
                        // Follows the PermissionRequest, which said who asked.
                        if s.status != Status::NeedsYou {
                            set(s, Status::NeedsYou);
                            s.asker = agent.map(str::to_string);
                        }
                    }
                    // Comes a minute after Claude finishes, so only matters if
                    // we missed the Stop. It does not come after an interrupt:
                    // `transcript` handles those.
                    Some("idle_prompt") if matches!(s.status, Status::Working | Status::NeedsYou) => {
                        s.end_turn(now)
                    }
                    _ => {}
                }
            }
            "SubagentStart" => {
                let id = match ev.get("agent_id").and_then(Value::as_str) {
                    Some(id) => id.to_string(),
                    None => {
                        s.anon += 1;
                        format!("anon-{}", s.anon)
                    }
                };
                if !s.subagent_ids.contains(&id) && s.subagent_ids.len() < 32 {
                    s.subagent_seen.insert(id.clone(), now);
                    s.subagent_ids.push(id);
                    s.done_at = None;
                }
                if !matches!(s.status, Status::NeedsYou | Status::Leaving) {
                    set(s, Status::Working);
                }
            }
            "SubagentStop" => {
                // No id at all: retire the oldest. An id we never saw start is
                // not one of ours (Claude Code runs some agents of its own
                // that only send a stop), so it retires nobody.
                let id = agent;
                // It was the one asking, and it is gone: so is its prompt.
                if s.status == Status::NeedsYou && id.is_some() && s.asker.as_deref() == id {
                    set(s, Status::Working);
                }
                match id.and_then(|id| s.subagent_ids.iter().position(|x| x == id)) {
                    Some(i) => {
                        let gone = s.subagent_ids.remove(i);
                        s.subagent_seen.remove(&gone);
                        s.unread.push(gone);
                        s.settle(now);
                    }
                    None if id.is_none() && !s.subagent_ids.is_empty() => {
                        let gone = s.subagent_ids.remove(0);
                        s.subagent_seen.remove(&gone);
                        s.settle(now);
                    }
                    None => {}
                }
            }
            "Stop" => s.end_turn(now),
            "StopFailure" => set(s, Status::Error),
            "SessionEnd" => set(s, Status::Leaving),
            _ => {}
        }

        // A session waiting for its first prompt is not news, and nor is a late
        // notice that a turn is over.
        if s.status != before.0 {
            let quiet = s.status == Status::Idle || (name == "Notification" && s.status == Status::Done);
            s.status_changed(before.0, quiet, fanfare_on, long, now);
        }
        before != (s.status, s.kicks, s.subagent_ids.len(), s.stumble_until, s.is_compacting())
    }

    /// You interrupted it at this time, according to its transcript. Returns
    /// true if anything visible changed.
    pub fn interrupted(&mut self, id: &str, at: SystemTime, now: Instant) -> bool {
        let (fanfare_on, long) = (self.fanfare, self.long);
        let Some(s) = self.sessions.iter_mut().find(|s| s.id == id) else { return false };
        // Older than the latest prompt: that was an earlier turn.
        if at < s.prompted_at || !s.can_be_interrupted() {
            return false;
        }
        let (before, was_compacting) = (s.status, s.compacting.take().is_some());
        if matches!(before, Status::Working | Status::NeedsYou) {
            s.unread.clear();
            s.end_turn(now);
            if s.status == Status::Done {
                s.status = Status::Idle;
            }
            if s.status != before {
                s.status_changed(before, true, fanfare_on, long, now);
            }
        }
        was_compacting || s.status != before
    }

    /// Something was added to your side of the conversation at this time. That
    /// does not happen while compacting, so it finished or was cancelled.
    pub fn compact_over(&mut self, id: &str, at: SystemTime) -> bool {
        let Some(s) = self.sessions.iter_mut().find(|s| s.id == id) else { return false };
        s.compacting.take_if(|c| at > c.1).is_some()
    }

    /// Time-based transitions. Returns true if anything visible changed.
    pub fn tick(&mut self, now: Instant) -> bool {
        let mut changed = false;
        let (sleep_after, leave_after) = (self.sleep_after, self.leave_after);
        let (fanfare_on, nag_after, nag_every) = (self.fanfare, self.nag_after, self.nag_every);
        let long = self.long;
        for s in &mut self.sessions {
            // Forget subagents that vanished, but never one waiting on you.
            let asking = if s.status == Status::NeedsYou { s.asker.clone() } else { None };
            let (seen, count) = (&s.subagent_seen, s.subagent_ids.len());
            s.subagent_ids.retain(|id| {
                asking.as_ref() == Some(id) || seen.get(id).is_some_and(|t| now.duration_since(*t) < SUBAGENT_STALE)
            });
            if s.subagent_ids.len() != count {
                let ids = &s.subagent_ids;
                s.subagent_seen.retain(|id, _| ids.contains(id));
                s.settle(now);
                changed = true;
            }
            if s.done_at.is_some_and(|t| now >= t) {
                s.done_at = None;
                s.unread.clear();
                if s.status == Status::Working {
                    s.status = Status::Done;
                    s.since = now;
                    s.status_changed(Status::Working, false, fanfare_on, long, now);
                    changed = true;
                }
            }
            // A prompt left waiting: knock, and knock again later.
            if fanfare_on && s.status == Status::NeedsYou && !s.acked && nag_after.is_some_and(|n| now.duration_since(s.since) >= n) {
                let due = s.last_nag.is_none_or(|l| now.duration_since(l) >= nag_every);
                if due {
                    s.fanfare = Some(Fanfare::Nag);
                    s.last_nag = Some(now);
                    changed = true;
                }
            }
            if s.compacting.take_if(|c| now.duration_since(c.0) >= COMPACT_MOST).is_some() {
                changed = true;
            }
            if matches!(s.status, Status::Done | Status::Idle) && s.compacting.is_none() && now.duration_since(s.since) >= sleep_after {
                s.status = Status::Asleep;
                s.since = now;
                changed = true;
            }
            if s.status == Status::Asleep && !s.hidden && leave_after.is_some_and(|l| now.duration_since(s.since) >= l) {
                s.hidden = true;
                changed = true;
            }
            if let Some(t) = s.stumble_until {
                if now >= t {
                    s.stumble_until = None;
                    changed = true;
                }
            }
        }
        let n = self.sessions.len();
        self.sessions.retain(|s| now.duration_since(s.last_event) < FORGET_AFTER);
        changed || n != self.sessions.len()
    }

    /// Right-clicked: send it off the bar until its next event. Not while it
    /// works, since the next event would bring it straight back.
    pub fn dismiss(&mut self, id: &str) -> bool {
        let Some(s) = self.sessions.iter_mut().find(|s| s.id == id) else { return false };
        if matches!(s.status, Status::Working | Status::Leaving) || s.hidden {
            return false;
        }
        s.hidden = true;
        true
    }

    #[cfg(test)]
    pub fn get_mut_for_test(&mut self, id: &str) -> &mut Session {
        self.sessions.iter_mut().find(|s| s.id == id).unwrap()
    }

    pub fn remove(&mut self, id: &str) {
        self.sessions.retain(|s| s.id != id);
    }
}

/// "3M", "1H", "40S": how long a session has been in its state.
pub fn short_duration(d: Duration) -> String {
    let s = d.as_secs();
    if s < 60 {
        format!("{s}S")
    } else if s < 3600 {
        format!("{}M", s / 60)
    } else {
        format!("{}H", s / 3600)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn ev(name: &str, extra: Value) -> Value {
        let mut v = json!({"session_id": "s1", "cwd": "/home/j/proj/textbook", "hook_event_name": name});
        if let (Some(o), Some(e)) = (v.as_object_mut(), extra.as_object()) {
            for (k, val) in e {
                o.insert(k.clone(), val.clone());
            }
        }
        v
    }

    #[test]
    fn a_missed_stop_is_caught_by_the_idle_notification() {
        let t0 = Instant::now();
        let mut w = World::default();
        w.apply(&ev("UserPromptSubmit", json!({"prompt": "x"})), t0);
        w.apply(&ev("Notification", json!({"notification_type": "idle_prompt"})), t0);
        assert_eq!(w.get("s1").unwrap().status, Status::Done);
        assert_eq!(w.get("s1").unwrap().fanfare, None, "a minute late is not news");
    }

    #[test]
    fn resumed_session_waits_for_a_prompt() {
        for (source, want) in [("resume", Status::Idle), ("fork", Status::Idle), ("compact", Status::Working)] {
            let mut w = World::default();
            w.apply(&ev("SessionStart", json!({"source": source})), Instant::now());
            assert_eq!(w.get("s1").unwrap().status, want, "{source}");
        }
    }

    /// From a real session: Claude Code also sends stops for agents of its own
    /// that never sent a start.
    #[test]
    fn stop_for_an_unknown_subagent_retires_nobody() {
        let t0 = Instant::now();
        let mut w = World::default();
        for id in ["x", "y", "z"] {
            w.apply(&ev("SubagentStart", json!({"agent_id": id})), t0);
        }
        w.apply(&ev("Stop", json!({})), t0);
        w.apply(&ev("SubagentStop", json!({"agent_id": "internal"})), t0);
        assert_eq!(w.get("s1").unwrap().subagent_ids, ["x", "y", "z"]);
        w.apply(&ev("SubagentStop", json!({"agent_id": "x"})), t0);
        assert_eq!(w.get("s1").unwrap().subagent_ids, ["y", "z"]);
    }

    /// The order and timing of a real run with background subagents.
    #[test]
    fn not_done_until_background_subagents_are() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let mut w = World { long: Duration::from_secs(20), ..World::default() };
        let is = |w: &World, st| assert_eq!(w.get("s1").unwrap().status, st);
        w.apply(&ev("UserPromptSubmit", json!({})), t0);
        for id in ["x", "y"] {
            w.apply(&ev("SubagentStart", json!({"agent_id": id})), t0);
        }
        w.apply(&ev("Stop", json!({})), at(7_000));
        w.apply(&ev("SubagentStop", json!({"agent_id": "internal"})), at(9_000));
        w.apply(&ev("Notification", json!({"notification_type": "idle_prompt"})), at(20_000));
        w.tick(at(25_000));
        is(&w, Status::Working);
        // One finishes and Claude picks up, then ends its turn again.
        w.apply(&ev("SubagentStop", json!({"agent_id": "x"})), at(32_000));
        w.apply(&ev("UserPromptSubmit", json!({"prompt": "<task-notification>x"})), at(32_100));
        w.apply(&ev("Stop", json!({})), at(33_000));
        is(&w, Status::Working);
        // The last one finishes. Claude picks up 1.6 s later: no green flash.
        w.apply(&ev("SubagentStop", json!({"agent_id": "y"})), at(34_700));
        w.tick(at(36_200));
        is(&w, Status::Working);
        w.apply(&ev("UserPromptSubmit", json!({"prompt": "<task-notification>y"})), at(36_300));
        w.tick(at(40_000));
        is(&w, Status::Working);
        assert!(w.get("s1").unwrap().fanfare.is_none());
        w.apply(&ev("Stop", json!({})), at(41_000));
        is(&w, Status::Done);
        assert_eq!(w.get("s1").unwrap().fanfare, Some(Fanfare::LongFinished));
    }

    /// Recorded from a real session: the second subagent finished while Claude
    /// was still writing about the first. It stopped, then started again to
    /// read the second report. That used to show as done, with a victory lap.
    #[test]
    fn not_done_with_a_report_still_to_read() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let report = |id: &str| ev("UserPromptSubmit", json!({"prompt": format!("<task-notification>\n<task-id>{id}</task-id>")}));
        let (x, y) = ("a0565f216fc922044", "a1c7836699fd59bbf");
        // The second one finishes before or after Claude starts on the first.
        for (second_at, read_at) in [(21_000, 20_100), (20_050, 20_100)] {
            for named in [true, false] {
                let mut w = World { long: Duration::from_secs(1), ..World::default() };
                let is = |w: &World, st| assert_eq!(w.get("s1").unwrap().status, st, "{second_at} {named}");
                w.apply(&ev("UserPromptSubmit", json!({"prompt": "go"})), t0);
                for id in [x, y] {
                    w.apply(&ev("SubagentStart", json!({"agent_id": id})), t0);
                }
                w.apply(&ev("Stop", json!({})), at(1_000));
                let mut events = vec![
                    (20_000, ev("SubagentStop", json!({"agent_id": x}))),
                    (second_at, ev("SubagentStop", json!({"agent_id": y}))),
                    (read_at, report(if named { x } else { "other" })),
                ];
                events.sort_by_key(|e| e.0);
                for (ms, e) in &events {
                    w.apply(e, at(*ms));
                }
                w.apply(&ev("Stop", json!({})), at(23_000));
                w.tick(at(26_000));
                is(&w, Status::Working);
                assert_eq!(w.get("s1").unwrap().fanfare, None, "no show yet");
                w.apply(&report(if named { y } else { "other" }), at(26_100));
                w.tick(at(40_000));
                is(&w, Status::Working);
                // Nothing left to read now, so this time there is no wait.
                w.apply(&ev("Stop", json!({})), at(41_000));
                is(&w, Status::Done);
                assert_eq!(w.get("s1").unwrap().fanfare, Some(Fanfare::LongFinished));
                assert_eq!(w.get("s1").unwrap().title, "GO");
            }
        }
        // Both read at once.
        let mut w = World::default();
        for id in [x, y] {
            w.apply(&ev("SubagentStart", json!({"agent_id": id})), t0);
            w.apply(&ev("SubagentStop", json!({"agent_id": id})), t0);
        }
        w.apply(&ev("UserPromptSubmit", json!({"prompt": format!("<task-notification>{x}\n<task-notification>{y}")})), t0);
        w.apply(&ev("Stop", json!({})), t0);
        assert_eq!(w.get("s1").unwrap().status, Status::Done);
        assert_eq!(w.get("s1").unwrap().title, "", "a report is not a title");
    }

    #[test]
    fn a_report_that_was_read_or_never_will_be_does_not_hold_things_up() {
        let t0 = Instant::now();
        let start = || {
            let mut w = World::default();
            w.apply(&ev("UserPromptSubmit", json!({})), t0);
            w.apply(&ev("SubagentStart", json!({"agent_id": "agent-x"})), t0);
            w.apply(&ev("SubagentStop", json!({"agent_id": "agent-x"})), t0);
            w
        };
        let status = |w: &World| w.get("s1").unwrap().status;
        // One Claude waited for: the report came back through the tool call.
        let mut w = start();
        w.apply(&ev("PostToolUse", json!({"tool_name": "Agent", "tool_response": {"agentId": "agent-x"}})), t0);
        w.apply(&ev("Stop", json!({})), t0);
        assert_eq!(status(&w), Status::Done);
        // Claude never picks it up.
        let mut w = start();
        w.apply(&ev("Stop", json!({})), t0);
        assert_eq!(status(&w), Status::Working);
        w.tick(t0 + SETTLE);
        assert_eq!(status(&w), Status::Done);
        // You stopped it, so there is nothing to wait for.
        let mut w = start();
        assert!(w.interrupted("s1", SystemTime::now() + Duration::from_secs(1), t0));
        w.tick(t0 + SETTLE * 2);
        assert_eq!((status(&w), w.get("s1").unwrap().fanfare), (Status::Idle, None));
    }

    #[test]
    fn done_after_the_last_subagent_if_claude_does_not_pick_up() {
        let t0 = Instant::now();
        let mut w = World::default();
        w.apply(&ev("SubagentStart", json!({"agent_id": "x"})), t0);
        w.apply(&ev("Stop", json!({})), t0);
        w.apply(&ev("SubagentStop", json!({"agent_id": "x"})), t0);
        assert_eq!(w.get("s1").unwrap().status, Status::Working);
        w.tick(t0 + SETTLE);
        assert_eq!(w.get("s1").unwrap().status, Status::Done);
        assert_eq!(w.get("s1").unwrap().fanfare, Some(Fanfare::Finished));
    }

    #[test]
    fn stop_keeps_a_running_subagents_prompt() {
        let t0 = Instant::now();
        let mut w = World::default();
        w.apply(&ev("SubagentStart", json!({"agent_id": "x"})), t0);
        w.apply(&ev("PermissionRequest", json!({"agent_id": "x"})), t0);
        w.apply(&ev("Stop", json!({})), t0);
        // Waiting on you is not going missing, however long it takes.
        w.tick(t0 + SUBAGENT_STALE * 2);
        assert_eq!(w.get("s1").unwrap().status, Status::NeedsYou);
        assert_eq!(w.get("s1").unwrap().subagent_ids, ["x"]);
        w.apply(&ev("PostToolUse", json!({"agent_id": "x"})), t0 + SUBAGENT_STALE * 2);
        w.tick(t0 + SUBAGENT_STALE * 2);
        assert_eq!(w.get("s1").unwrap().status, Status::Working);
    }

    #[test]
    fn a_vanished_subagent_does_not_hold_the_session_forever() {
        let t0 = Instant::now();
        let mut w = World::default();
        w.apply(&ev("SubagentStart", json!({"agent_id": "x"})), t0);
        w.apply(&ev("Stop", json!({})), t0);
        // Any event from it counts as a sign of life.
        w.apply(&ev("PreToolUse", json!({"agent_id": "x"})), t0 + SUBAGENT_STALE / 2);
        w.tick(t0 + SUBAGENT_STALE);
        assert_eq!(w.get("s1").unwrap().status, Status::Working);
        let gone = t0 + SUBAGENT_STALE / 2 + SUBAGENT_STALE;
        w.tick(gone);
        w.tick(gone + SETTLE);
        assert_eq!(w.get("s1").unwrap().status, Status::Done);
    }

    /// Green means something finished, awake or asleep.
    #[test]
    fn only_finished_sessions_count_as_finished() {
        let t0 = Instant::now();
        let mut w = World::default();
        w.apply(&ev("SessionStart", json!({"source": "startup"})), t0);
        w.tick(t0 + DEFAULT_SLEEP);
        let s = w.get("s1").unwrap();
        assert_eq!((s.status, s.finished), (Status::Asleep, false));
        w.apply(&ev("UserPromptSubmit", json!({})), t0);
        assert!(!w.get("s1").unwrap().finished);
        w.apply(&ev("Stop", json!({})), t0);
        assert!(w.get("s1").unwrap().finished);
        w.tick(t0 + DEFAULT_SLEEP);
        let s = w.get("s1").unwrap();
        assert_eq!((s.status, s.finished), (Status::Asleep, true));
        w.apply(&ev("SessionStart", json!({"source": "clear"})), t0);
        assert!(!w.get("s1").unwrap().finished);
    }

    #[test]
    fn compacting_shows_and_always_ends() {
        let t0 = Instant::now();
        let is = |w: &World| w.get("s1").unwrap().is_compacting();
        let start = || {
            let mut w = World::default();
            w.apply(&ev("UserPromptSubmit", json!({})), t0);
            w.apply(&ev("Stop", json!({})), t0);
            assert!(w.apply(&ev("PreCompact", json!({"trigger": "manual"})), t0), "worth a redraw");
            let s = w.get("s1").unwrap();
            assert!(s.is_compacting() && s.looks_busy());
            w
        };
        // The real order of a finished one. It goes back to how it was.
        let mut w = start();
        w.apply(&ev("SubagentStop", json!({"agent_id": "internal"})), t0);
        assert!(is(&w));
        w.sessions[0].fanfare = None;
        w.apply(&ev("SessionStart", json!({"source": "compact"})), t0);
        w.apply(&ev("PostCompact", json!({"trigger": "manual"})), t0);
        let s = w.get("s1").unwrap();
        assert_eq!((s.is_compacting(), s.status, s.finished, s.fanfare), (false, Status::Done, true, None));
        // Cancelled: a later line in the transcript, or your next prompt, or
        // in the end just time.
        let mut w = start();
        assert!(!w.compact_over("s1", SystemTime::now() - Duration::from_secs(60)) && is(&w));
        assert!(w.compact_over("s1", SystemTime::now() + Duration::from_secs(1)) && !is(&w));
        let mut w = start();
        w.apply(&ev("UserPromptSubmit", json!({})), t0);
        assert!(!is(&w));
        let mut w = start();
        w.tick(t0 + COMPACT_MOST - Duration::from_secs(1));
        assert!(is(&w) && w.get("s1").unwrap().status == Status::Done, "not asleep while compacting");
        w.tick(t0 + COMPACT_MOST);
        assert!(!is(&w));
        // A subagent's prompt matters more.
        let mut w = start();
        w.apply(&ev("PermissionRequest", json!({"agent_id": "k"})), t0);
        assert!(!is(&w) && !w.get("s1").unwrap().looks_busy());
        // Never left working just because /compact is how we heard of it.
        let mut w = World::default();
        w.apply(&ev("PreCompact", json!({"trigger": "manual"})), t0);
        w.apply(&ev("PostCompact", json!({"trigger": "manual"})), t0);
        assert_eq!(w.get("s1").unwrap().status, Status::Idle);
    }

    #[test]
    fn notifications_that_need_you() {
        let t0 = Instant::now();
        for (kind, want) in [
            ("permission_prompt", Status::NeedsYou),
            ("elicitation_dialog", Status::NeedsYou),
            ("elicitation_url_dialog", Status::NeedsYou),
            ("quota_auto_resume_stale", Status::NeedsYou),
            ("agent_needs_input", Status::Working),
            ("agent_completed", Status::Working),
            ("quota_auto_resume_fired", Status::Working),
        ] {
            let mut w = World::default();
            w.apply(&ev("UserPromptSubmit", json!({})), t0);
            w.apply(&ev("Notification", json!({"notification_type": kind})), t0);
            assert_eq!(w.get("s1").unwrap().status, want, "{kind}");
        }
    }

    /// Questions and plans, as recorded from a real session.
    #[test]
    fn questions_and_plans_need_you() {
        let t0 = Instant::now();
        for tool in ["AskUserQuestion", "ExitPlanMode"] {
            let mut w = World::default();
            w.apply(&ev("UserPromptSubmit", json!({})), t0);
            for name in ["PreToolUse", "PermissionRequest"] {
                w.apply(&ev(name, json!({"tool_name": tool})), t0);
            }
            w.apply(&ev("Notification", json!({"notification_type": "permission_prompt"})), t0);
            assert_eq!(w.get("s1").unwrap().status, Status::NeedsYou, "{tool}");
            w.apply(&ev("PostToolUse", json!({"tool_name": tool})), t0);
            assert_eq!(w.get("s1").unwrap().status, Status::Working, "{tool}");
        }
    }

    #[test]
    fn only_the_asker_clears_a_prompt() {
        let t0 = Instant::now();
        let mut w = World::default();
        let is = |w: &World, st| assert_eq!(w.get("s1").unwrap().status, st);
        w.apply(&ev("SubagentStart", json!({"agent_id": "a"})), t0);
        w.apply(&ev("SubagentStart", json!({"agent_id": "b"})), t0);
        w.apply(&ev("PermissionRequest", json!({"agent_id": "a"})), t0);
        w.apply(&ev("Notification", json!({"notification_type": "permission_prompt"})), t0);
        w.apply(&ev("PreToolUse", json!({"agent_id": "b"})), t0);
        w.apply(&ev("PostToolUse", json!({"agent_id": "b"})), t0);
        is(&w, Status::NeedsYou);
        w.apply(&ev("PostToolUse", json!({"agent_id": "a"})), t0);
        is(&w, Status::Working);
        w.apply(&ev("SubagentStop", json!({"agent_id": "a"})), t0);
        w.apply(&ev("SubagentStop", json!({"agent_id": "b"})), t0);
        // Claude reads their reports.
        w.apply(&ev("UserPromptSubmit", json!({"prompt": "<task-notification>a\n<task-notification>b"})), t0);
        w.apply(&ev("Stop", json!({})), t0);
        // A late event from a finished subagent is not new work.
        w.apply(&ev("PreToolUse", json!({"agent_id": "b"})), t0);
        is(&w, Status::Done);
        w.apply(&ev("PreToolUse", json!({})), t0);
        is(&w, Status::Working);
    }

    #[test]
    fn remembers_the_latest_terminal() {
        let mut w = World::default();
        let mut send = |term: Option<&str>| {
            let mut e = json!({"session_id": "a", "cwd": "/x", "hook_event_name": "SessionStart"});
            if let Some(t) = term {
                e["clamoebar_term"] = json!(t);
            }
            w.apply(&e, Instant::now());
            w.get("a").unwrap().term.clone()
        };
        assert_eq!(send(None), "");
        assert_eq!(send(Some("vscode")), "vscode");
        assert_eq!(send(None), "vscode", "not said is not changed");
        assert_eq!(send(Some("none")), "none", "resumed somewhere else");
    }

    /// Sessions are rarely closed. Sleepers leave the bar after a while, and
    /// right-click sends one away. Either comes back when its session does something.
    #[test]
    fn sleepers_leave_the_bar_and_come_back() {
        let t0 = Instant::now();
        let mut w = World::default();
        w.apply(&ev("Stop", json!({})), t0);
        w.tick(t0 + DEFAULT_SLEEP);
        assert_eq!(w.get("s1").unwrap().status, Status::Asleep);
        let asleep = t0 + DEFAULT_SLEEP;
        assert!(!w.tick(asleep + DEFAULT_LEAVE / 2) && !w.get("s1").unwrap().hidden);
        assert!(w.tick(asleep + DEFAULT_LEAVE) && w.get("s1").unwrap().hidden);
        assert!(w.get("s1").unwrap().finished, "remembered while away");
        w.apply(&ev("UserPromptSubmit", json!({})), asleep + DEFAULT_LEAVE);
        let s = w.get("s1").unwrap();
        assert!(!s.hidden && s.status == Status::Working && s.variant == 0);

        w.leave_after = None;
        w.apply(&ev("Stop", json!({})), t0);
        w.tick(t0 + DEFAULT_SLEEP);
        w.tick(t0 + DEFAULT_SLEEP + DEFAULT_LEAVE * 4);
        assert!(!w.get("s1").unwrap().hidden, "0 means never");

        // Right-click.
        w.apply(&ev("UserPromptSubmit", json!({})), t0);
        assert!(!w.dismiss("s1"), "not while it works: it would be right back");
        for (name, extra) in [("PermissionRequest", json!({"tool_name": "Bash"})), ("Stop", json!({}))] {
            w.apply(&ev(name, extra), t0);
            assert!(w.dismiss("s1") && w.get("s1").unwrap().hidden, "{name}");
            w.apply(&ev("UserPromptSubmit", json!({})), t0);
            assert!(!w.get("s1").unwrap().hidden);
        }

        // Closing a session that already left does not bring it back to say bye.
        w.apply(&ev("Stop", json!({})), t0);
        w.dismiss("s1");
        w.apply(&ev("SessionEnd", json!({})), t0);
        assert!(w.get("s1").is_none());
    }

    #[test]
    fn long_titles_end_at_a_word() {
        assert_eq!(clean_title("Fingerprint unlock at first login on COSMIC", TITLE_MAX), "FINGERPRINT UNLOCK AT");
        assert_eq!(clean_title("Caps lock remapping to arrow keys", TITLE_MAX), "CAPS LOCK REMAPPING TO");
        assert_eq!(clean_title("New laptop setup (fork)", TITLE_MAX), "NEW LAPTOP SETUP FORK");
        assert_eq!(clean_title("exactly twenty-four char", TITLE_MAX), "EXACTLY TWENTY-FOUR CHAR");
        assert_eq!(clean_title("exactly twenty-four char and more", TITLE_MAX), "EXACTLY TWENTY-FOUR CHAR");
        assert_eq!(clean_title("averyveryverylongsinglewordhere", TITLE_MAX), "AVERYVERYVERYLONGSINGLEW", "no space to end at");
    }

    #[test]
    fn full_turn() {
        let t0 = Instant::now();
        let mut w = World::default();
        w.apply(&ev("SessionStart", json!({"source": "startup"})), t0);
        assert_eq!(w.get("s1").unwrap().status, Status::Idle);
        assert_eq!(w.get("s1").unwrap().name, "textbook");

        w.apply(&ev("UserPromptSubmit", json!({})), t0);
        assert_eq!(w.get("s1").unwrap().status, Status::Working);

        w.apply(&ev("PreToolUse", json!({"tool_name": "Bash"})), t0);
        assert_eq!(w.get("s1").unwrap().kicks, 1);

        w.apply(&ev("PermissionRequest", json!({"tool_name": "Bash"})), t0);
        assert_eq!(w.get("s1").unwrap().status, Status::NeedsYou);

        w.apply(&ev("PostToolUse", json!({})), t0);
        assert_eq!(w.get("s1").unwrap().status, Status::Working);

        w.apply(&ev("Stop", json!({})), t0);
        assert_eq!(w.get("s1").unwrap().status, Status::Done);

        assert_eq!(w.sessions[0].fanfare.take(), Some(Fanfare::Finished));
        w.tick(t0 + DEFAULT_SLEEP);
        assert_eq!(w.get("s1").unwrap().status, Status::Asleep);
        assert_eq!(w.get("s1").unwrap().fanfare, None);

        w.apply(&ev("SessionEnd", json!({})), t0);
        assert_eq!(w.get("s1").unwrap().status, Status::Leaving);
    }

    #[test]
    fn fresh_session_is_not_news() {
        let mut w = World::default();
        w.apply(&ev("SessionStart", json!({"source": "startup"})), Instant::now());
        assert_eq!(w.get("s1").unwrap().fanfare, None);
    }

    #[test]
    fn click_is_forgotten_on_the_next_change() {
        let t0 = Instant::now();
        let mut w = World::default();
        w.apply(&ev("UserPromptSubmit", json!({"prompt": "Fix the parser's tests, please"})), t0);
        assert_eq!(w.get("s1").unwrap().title, "FIX THE PARSER S TESTS");
        w.apply(&ev("PermissionRequest", json!({})), t0);
        assert!(!w.get("s1").unwrap().acked);
        w.sessions[0].acked = true;
        w.apply(&ev("PostToolUse", json!({})), t0);
        w.apply(&ev("Stop", json!({})), t0);
        assert!(!w.get("s1").unwrap().acked);
    }

    #[test]
    fn subagents_tracked_by_id() {
        let t0 = Instant::now();
        let mut w = World::default();
        w.apply(&ev("SubagentStart", json!({"agent_id": "a"})), t0);
        w.apply(&ev("SubagentStart", json!({"agent_id": "b"})), t0);
        w.apply(&ev("SubagentStop", json!({"agent_id": "a"})), t0);
        assert_eq!(w.get("s1").unwrap().subagent_ids, vec!["b".to_string()]);
        w.apply(&ev("SubagentStop", json!({"agent_id": "b"})), t0);
        assert!(w.get("s1").unwrap().subagent_ids.is_empty());
    }

    #[test]
    fn late_session_end_does_not_create() {
        let mut w = World::default();
        w.apply(&ev("SessionEnd", json!({})), Instant::now());
        assert!(w.sessions.is_empty());
    }

    #[test]
    fn siblings_get_different_variants() {
        let t0 = Instant::now();
        let mut w = World::default();
        let mut a = ev("UserPromptSubmit", json!({}));
        a["session_id"] = json!("a");
        let mut b = ev("UserPromptSubmit", json!({}));
        b["session_id"] = json!("b");
        w.apply(&a, t0);
        w.apply(&b, t0);
        assert_ne!(w.get("a").unwrap().variant, w.get("b").unwrap().variant);
        assert_eq!(w.get("a").unwrap().seed, w.get("b").unwrap().seed);
    }

    #[test]
    fn every_finish_is_news_and_long_work_earns_a_big_show() {
        let t0 = Instant::now();
        let mut w = World::default();
        w.apply(&ev("UserPromptSubmit", json!({})), t0);
        w.apply(&ev("Stop", json!({})), t0 + Duration::from_secs(30));
        assert_eq!(w.sessions[0].fanfare.take(), Some(Fanfare::Finished));
        w.apply(&ev("UserPromptSubmit", json!({})), t0 + Duration::from_secs(40));
        w.apply(&ev("PermissionRequest", json!({})), t0 + Duration::from_secs(60));
        w.apply(&ev("PostToolUse", json!({})), t0 + Duration::from_secs(70));
        w.apply(&ev("Stop", json!({})), t0 + Duration::from_secs(200));
        assert_eq!(w.get("s1").unwrap().fanfare, Some(Fanfare::LongFinished));
    }

    #[test]
    fn unanswered_prompt_nags_only_if_asked_to() {
        let t0 = Instant::now();
        let mut w = World::default();
        w.apply(&ev("PermissionRequest", json!({})), t0);
        w.tick(t0 + Duration::from_secs(3000));
        assert_eq!(w.get("s1").unwrap().fanfare, None, "off by default");

        let mut w = World { nag_after: Some(Duration::from_secs(90)), ..World::default() };
        w.apply(&ev("PermissionRequest", json!({})), t0);
        w.tick(t0 + Duration::from_secs(60));
        assert_eq!(w.get("s1").unwrap().fanfare, None);
        w.tick(t0 + Duration::from_secs(91));
        assert_eq!(w.sessions[0].fanfare.take(), Some(Fanfare::Nag));
        w.tick(t0 + Duration::from_secs(150));
        assert_eq!(w.get("s1").unwrap().fanfare, None, "not again so soon");
        w.tick(t0 + Duration::from_secs(212));
        assert_eq!(w.get("s1").unwrap().fanfare, Some(Fanfare::Nag));
    }

    #[test]
    fn same_project_same_seed() {
        assert_eq!(fnv1a("/a/b"), fnv1a("/a/b"));
        assert_ne!(fnv1a("/a/b"), fnv1a("/a/c"));
    }
}
