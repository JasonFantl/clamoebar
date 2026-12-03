//! Interrupting Claude (Esc, or turning down a question or a plan) fires no
//! hook at all. Its transcript gets a line about it right away, though, so
//! watch for that. Only what is added to the file is read, and only to look
//! for that line and, while compacting, for a sign that it is over.

use crate::state::World;
use serde_json::Value;
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::time::{Duration, Instant, SystemTime};

const EVERY: Duration = Duration::from_secs(1);
/// How far back to look in a file seen for the first time. Lines from before
/// the latest prompt are ignored, so old ones do no harm.
const FIRST: u64 = 64 * 1024;
/// The most to read at once. After a gap bigger than this, skip ahead.
const MOST: u64 = 8 * 1024 * 1024;

#[derive(Debug, PartialEq)]
pub enum Line {
    Interrupted(SystemTime),
    /// Anything else on the user's side of the main conversation.
    User(SystemTime),
}

struct Tail {
    path: String,
    at: u64,
    /// The start of a line that is still being written. None while skipping
    /// the rest of a line we came in halfway through.
    partial: Option<Vec<u8>>,
}

#[derive(Default)]
pub struct Watcher {
    tails: HashMap<String, Tail>,
    titles: HashMap<String, Titles>,
    next: Option<Instant>,
}

impl Watcher {
    /// Returns true if anything visible changed.
    pub fn poll(&mut self, world: &mut World, now: Instant) -> bool {
        if self.next.is_some_and(|t| now < t) {
            return false;
        }
        self.next = Some(now + EVERY);
        self.tails.retain(|id, _| world.get(id).is_some());
        let watch: Vec<(String, String)> =
            world.sessions.iter().filter(|s| s.can_be_interrupted() && !s.transcript.is_empty()).map(|s| (s.id.clone(), s.transcript.clone())).collect();
        let mut changed = false;
        for (id, path) in watch {
            for line in self.read(&id, &path).unwrap_or_default() {
                changed |= match line {
                    Line::Interrupted(at) => world.interrupted(&id, at, now),
                    Line::User(at) => world.compact_over(&id, at),
                };
            }
        }
        changed
    }

    /// Its name is only on its tag, which shows while the pointer is on it.
    /// So read it then: only what was added since last time.
    pub fn name(&mut self, world: &mut World, id: &str) {
        self.titles.retain(|id, _| world.get(id).is_some());
        let Some(s) = world.sessions.iter_mut().find(|s| s.id == id && !s.transcript.is_empty()) else { return };
        let t = self.titles.entry(s.id.clone()).or_default();
        if t.update(&s.transcript).is_some() {
            s.named = t.best().map(|t| crate::state::clean_title(&t, crate::state::TITLE_MAX)).unwrap_or_default();
        }
    }

    fn read(&mut self, id: &str, path: &str) -> std::io::Result<Vec<Line>> {
        // The path comes from an HTTP request. Never open anything that could
        // block or is clearly not a transcript.
        let meta = std::fs::metadata(path)?;
        if !meta.is_file() || !path.ends_with(".jsonl") {
            return Ok(vec![]);
        }
        let len = meta.len();
        let from = |at: u64| Tail { path: path.to_string(), at, partial: (at == 0).then(Vec::new) };
        let tail = self.tails.entry(id.to_string()).or_insert_with(|| from(len.saturating_sub(FIRST)));
        if tail.path != path || len < tail.at || len - tail.at > MOST {
            *tail = from(len.saturating_sub(FIRST));
        }
        if len == tail.at {
            return Ok(vec![]);
        }
        let mut file = std::fs::File::open(path)?;
        file.seek(SeekFrom::Start(tail.at))?;
        let mut new = vec![];
        tail.at += file.take(len - tail.at).read_to_end(&mut new)? as u64;
        let mut lines = vec![];
        for piece in new.split_inclusive(|b| *b == b'\n') {
            let ends = piece.ends_with(b"\n");
            match &mut tail.partial {
                Some(partial) => {
                    partial.extend_from_slice(piece);
                    if ends {
                        lines.extend(parse(partial));
                        partial.clear();
                    } else if partial.len() as u64 > MOST {
                        tail.partial = None;
                    }
                }
                None if ends => tail.partial = Some(vec![]),
                None => {}
            }
        }
        Ok(lines)
    }
}

/// The session's title: yours if you renamed it (the desktop app names its
/// sessions this way too), or else Claude's. It is written again every so
/// often, so the end of the file is enough.
pub fn title(path: &str) -> Option<String> {
    let mut t = Titles::default();
    t.update(path)?;
    t.best()
}

/// Titles found so far in one transcript, and how far it has been read.
#[derive(Default)]
struct Titles {
    path: String,
    at: u64,
    custom: Option<String>,
    ai: Option<String>,
}

impl Titles {
    fn best(&self) -> Option<String> {
        self.custom.clone().or(self.ai.clone())
    }

    /// Read what was added since last time, only whole lines. The first time,
    /// or if the file was replaced, the end of it.
    fn update(&mut self, path: &str) -> Option<()> {
        let meta = std::fs::metadata(path).ok()?;
        // As in `read`.
        if !meta.is_file() || !path.ends_with(".jsonl") {
            return None;
        }
        let len = meta.len();
        if self.path != path || len < self.at || len - self.at > MOST {
            *self = Titles { path: path.to_string(), at: len.saturating_sub(MOST), ..Titles::default() };
        }
        if len == self.at {
            return Some(());
        }
        let mut file = std::fs::File::open(path).ok()?;
        file.seek(SeekFrom::Start(self.at)).ok()?;
        let mut new = vec![];
        file.take(len - self.at).read_to_end(&mut new).ok()?;
        let whole = new.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
        self.at += whole as u64;
        for line in new[..whole].split(|b| *b == b'\n') {
            // The type comes first. A title quoted in a message does not count.
            let (key, to) = if line.starts_with(br#"{"type":"custom-title""#) {
                ("customTitle", &mut self.custom)
            } else if line.starts_with(br#"{"type":"ai-title""#) {
                ("aiTitle", &mut self.ai)
            } else {
                continue;
            };
            if let Some(t) = serde_json::from_slice::<Value>(line).ok().and_then(|v| v[key].as_str().map(str::to_string)) {
                *to = Some(t).filter(|t| !t.trim().is_empty());
            }
        }
        Some(())
    }
}

fn parse(line: &[u8]) -> Option<Line> {
    // Most lines are something else, and some are huge. Skip those cheaply.
    if !line.windows(13).any(|w| w == br#""type":"user""#) {
        return None;
    }
    let v: Value = serde_json::from_slice(line).ok()?;
    if v["type"] != "user" || v["isSidechain"] == true {
        return None;
    }
    let at = parse_time(v["timestamp"].as_str()?)?;
    let content = &v["message"]["content"];
    // The whole message, so that quoting it does not count.
    let text = match content.as_array() {
        Some(parts) if parts.len() == 1 && parts[0]["type"] == "text" => parts[0]["text"].as_str(),
        Some(_) => None,
        None => content.as_str(),
    };
    Some(match text {
        Some("[Request interrupted by user]" | "[Request interrupted by user for tool use]") => Line::Interrupted(at),
        _ => Line::User(at),
    })
}

/// "2026-11-30T23:32:52.824Z"
fn parse_time(s: &str) -> Option<SystemTime> {
    let (date, time) = s.strip_suffix('Z')?.split_once('T')?;
    let mut d = date.split('-').map(|p| p.parse::<i64>().ok());
    let (y, m, day) = (d.next()??, d.next()??, d.next()??);
    let mut t = time.split(':');
    let (h, min) = (t.next()?.parse::<i64>().ok()?, t.next()?.parse::<i64>().ok()?);
    let secs: f64 = t.next()?.parse().ok()?;
    let sane = (1970..10_000).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&day);
    if !sane || !(0..24).contains(&h) || !(0..60).contains(&min) || !(0.0..61.0).contains(&secs) {
        return None;
    }
    // Days since 1970, counting years from March so leap days come last.
    let y = if m <= 2 { y - 1 } else { y };
    let days = 365 * y + y / 4 - y / 100 + y / 400 + (153 * ((m + 9) % 12) + 2) / 5 + day - 1 - 719_468;
    let whole = days * 86_400 + h * 3600 + min * 60;
    SystemTime::UNIX_EPOCH.checked_add(Duration::from_secs_f64(u64::try_from(whole).ok()? as f64 + secs))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Status;
    use serde_json::json;
    use std::io::Write;

    fn line(text: Value, extra: Value, at: SystemTime) -> String {
        let secs = at.duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs();
        // Only today's date is needed here: keep it simple and count days.
        let (mut y, mut days) = (1970, secs / 86_400);
        let leap = |y: u64| y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
        while days >= 365 + leap(y) as u64 {
            days -= 365 + leap(y) as u64;
            y += 1;
        }
        let mut m = 1;
        for len in [31, 28 + leap(y) as u64, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31] {
            if days < len {
                break;
            }
            days -= len;
            m += 1;
        }
        let s = secs % 86_400;
        let stamp = format!("{y}-{m:02}-{:02}T{:02}:{:02}:{:02}.000Z", days + 1, s / 3600, s / 60 % 60, s % 60);
        let mut v = json!({"type": "user", "isSidechain": false, "timestamp": stamp, "message": {"role": "user", "content": text}});
        v.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        format!("{v}\n")
    }

    #[test]
    fn times() {
        let secs = |s| parse_time(s).map(|t| t.duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs());
        assert_eq!(secs("1970-01-01T00:00:00.000Z"), Some(0));
        assert_eq!(secs("2000-02-29T12:00:00Z"), Some(951_825_600));
        assert_eq!(secs("2026-11-30T23:32:52.824Z"), Some(1_796_081_572));
        for bad in ["", "yesterday", "2026-13-01T00:00:00Z", "2026-11-30T25:00:00Z", "2026-11-30T00:00:00"] {
            assert_eq!(secs(bad), None, "{bad}");
        }
    }

    #[test]
    fn only_a_real_interruption_counts() {
        let now = SystemTime::now();
        let marker = "[Request interrupted by user]";
        let is = |text: Value, extra: Value| matches!(parse(line(text, extra, now).as_bytes()), Some(Line::Interrupted(_)));
        let part = |t: &str| json!([{"type": "text", "text": t}]);
        assert!(is(part(marker), json!({})));
        assert!(is(part("[Request interrupted by user for tool use]"), json!({})));
        assert!(is(json!(marker), json!({})));
        assert!(!is(part(&format!("what does {marker} mean?")), json!({})), "quoted in a prompt");
        assert!(!is(part(marker), json!({"isSidechain": true})), "in a subagent");
        assert!(!is(part(marker), json!({"type": "assistant"})));
        assert!(!is(json!([{"type": "tool_result", "content": marker}]), json!({})), "in a file it read");
        assert!(parse(b"{\"type\":\"user\" not json").is_none());
    }

    /// The whole thing, with a real file that grows a bit at a time.
    #[test]
    fn interruptions_are_picked_up_from_a_growing_file() {
        let path = std::env::temp_dir().join(format!("clamoebar-test-{}.jsonl", std::process::id()));
        let p = path.to_str().unwrap().to_string();
        let mut file = std::fs::File::create(&path).unwrap();
        let mut add = |s: &str| file.write_all(s.as_bytes()).unwrap();
        let (t0, wall) = (Instant::now(), SystemTime::now());
        let mut now = t0;
        let (mut w, mut watch) = (World::default(), Watcher::default());
        let mut poll = |w: &mut World| {
            now += EVERY;
            watch.poll(w, now);
            w.get("a").unwrap().status
        };
        let ev = |name: &str| json!({"session_id": "a", "cwd": "/x", "hook_event_name": name, "transcript_path": p});
        let stop = |secs: i64| {
            let at = if secs < 0 { wall - Duration::from_secs(-secs as u64) } else { wall + Duration::from_secs(secs as u64) };
            line(json!([{"type": "text", "text": "[Request interrupted by user]"}]), json!({}), at)
        };

        // One from before this prompt is old news.
        add(&stop(-60));
        w.apply(&ev("UserPromptSubmit"), t0);
        assert_eq!(poll(&mut w), Status::Working);
        // Half a line is not a line yet.
        let new = stop(5);
        add(&new[..40]);
        assert_eq!(poll(&mut w), Status::Working);
        add(&new[40..]);
        assert_eq!(poll(&mut w), Status::Idle);
        assert_eq!(w.get("a").unwrap().fanfare, None, "you stopped it, so it is not news");

        // A dismissed question stops blinking.
        w.apply(&ev("PermissionRequest"), t0);
        assert_eq!(poll(&mut w), Status::NeedsYou);
        add(&stop(6));
        assert_eq!(poll(&mut w), Status::Idle);

        // Subagents in the background carry on, so it is still working.
        w.apply(&ev("UserPromptSubmit"), t0);
        let mut start = ev("SubagentStart");
        start["agent_id"] = json!("k");
        w.apply(&start, t0);
        add(&stop(7));
        assert_eq!(poll(&mut w), Status::Working);
        std::fs::remove_file(&path).unwrap();
        assert_eq!(poll(&mut w), Status::Working, "a missing file is fine");
    }

    /// The desktop app names its sessions in the transcript. That name is on
    /// the tag, and follows renames, even while the session sleeps.
    #[test]
    fn tags_follow_the_name_in_the_transcript() {
        let path = std::env::temp_dir().join(format!("clamoebar-named-{}.jsonl", std::process::id()));
        let p = path.to_str().unwrap().to_string();
        let mut file = std::fs::File::create(&path).unwrap();
        let mut add = |s: &str| file.write_all(s.as_bytes()).unwrap();
        let (mut w, mut watch) = (World::default(), Watcher::default());
        // Pointed at.
        let mut poll = |w: &mut World| {
            watch.name(w, "a");
            w.get("a").unwrap().named.clone()
        };
        add(&format!("{}\n", r#"{"type":"ai-title","aiTitle":"Early guess","sessionId":"a"}"#));
        w.apply(&json!({"session_id": "a", "cwd": "/x", "hook_event_name": "UserPromptSubmit", "transcript_path": p, "prompt": "hello there"}), Instant::now());
        assert_eq!(poll(&mut w), "EARLY GUESS");
        add(r#"{"type":"custom-title","customTitle":"Fingerprint unlock"#);
        assert_eq!(poll(&mut w), "EARLY GUESS", "half a line");
        add(&format!("{}\n", r#" at first login","sessionId":"a"}"#));
        assert_eq!(poll(&mut w), "FINGERPRINT UNLOCK AT");
        w.get_mut_for_test("a").status = Status::Asleep;
        add(&format!("{}\n", r#"{"type":"custom-title","customTitle":"Side chat","sessionId":"a"}"#));
        assert_eq!(poll(&mut w), "SIDE CHAT");
        assert_eq!(w.get("a").unwrap().title, "HELLO THERE", "kept in case the name goes");
        std::fs::remove_file(&path).unwrap();
        assert_eq!(poll(&mut w), "SIDE CHAT", "a missing file is fine");
    }

    #[test]
    fn titles_come_from_the_end_and_yours_wins() {
        let path = std::env::temp_dir().join(format!("clamoebar-title-{}.jsonl", std::process::id()));
        let p = path.to_str().unwrap();
        let mut text = String::new();
        let mut check = |add: &str, want: Option<&str>| {
            text += add;
            text += "\n";
            std::fs::write(&path, &text).unwrap();
            assert_eq!(title(p).as_deref(), want, "after {add}");
        };
        check(r#"{"type":"user","message":{"content":"{\"type\":\"ai-title\",\"aiTitle\":\"No\"}"}}"#, None);
        check(r#"{"type":"ai-title","aiTitle":"First","sessionId":"a"}"#, Some("First"));
        check(r#"{"type":"ai-title","aiTitle":"Second","sessionId":"a"}"#, Some("Second"));
        check(r#"{"type":"custom-title","customTitle":"Mine","sessionId":"a"}"#, Some("Mine"));
        check(r#"{"type":"ai-title","aiTitle":"Third","sessionId":"a"}"#, Some("Mine"));
        check(r#"{"type":"custom-title","customTitle":"","sessionId":"a"}"#, Some("Third"));
        check(r#"{"type":"ai-title","aiTi"#, Some("Third"));
        std::fs::remove_file(&path).unwrap();
        for path in ["/dev/zero", "/etc/passwd", "/tmp", "", "/nope.jsonl"] {
            assert_eq!(title(path), None, "{path}");
        }
    }

    #[test]
    fn odd_paths_are_never_opened() {
        let mut watch = Watcher::default();
        for path in ["/dev/zero", "/dev/stdin", "/etc/passwd", "/tmp", "", "/nope.jsonl"] {
            assert!(watch.read("a", path).unwrap_or_default().is_empty(), "{path}");
        }
    }
}
