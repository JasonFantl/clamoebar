//! COSMIC only: a click brings up the window a session runs in. That takes
//! COSMIC's own window protocols, which do not say which process a window
//! belongs to. The desktop app is found by its app id, and a terminal by its
//! title, which Claude Code sets to the session's title. VS Code's own terminal
//! does not set the window's title, but that has the project's folder in it.
//!
//! Each click makes its own short connection. Watching the windows all the
//! time would wake clamoebar whenever any title changes, and Claude Code's
//! titles change constantly.

use smithay_client_toolkit::reexports::client::{
    self as wayland_client, event_created_child,
    globals::{registry_queue_init, GlobalListContents},
    protocol::{wl_registry, wl_seat},
    Connection, Dispatch, Proxy, QueueHandle,
};
use wayland_protocols::ext::foreign_toplevel_list::v1::client::{
    ext_foreign_toplevel_handle_v1::{self as handle, ExtForeignToplevelHandleV1},
    ext_foreign_toplevel_list_v1::{self as list, ExtForeignToplevelListV1},
};

#[allow(dead_code, non_camel_case_types, non_upper_case_globals, non_snake_case, unused_imports, unused_variables, clippy::all)]
mod protocol {
    use super::wayland_client;
    use wayland_client::protocol::*;
    use wayland_protocols::ext::foreign_toplevel_list::v1::client::*;

    pub mod __interfaces {
        use super::wayland_client;
        use wayland_client::protocol::__interfaces::*;
        use wayland_protocols::ext::foreign_toplevel_list::v1::client::__interfaces::*;
        wayland_scanner::generate_interfaces!("src/cosmic-toplevel.xml");
    }
    use self::__interfaces::*;
    wayland_scanner::generate_client_code!("src/cosmic-toplevel.xml");
}
use protocol::{
    zcosmic_toplevel_handle_v1::{self as cosmic_handle, ZcosmicToplevelHandleV1},
    zcosmic_toplevel_info_v1::{self as info, ZcosmicToplevelInfoV1},
    zcosmic_toplevel_manager_v1::{self as manager, ZcosmicToplevelManagerV1},
};

/// What to bring up.
#[derive(Debug, PartialEq)]
pub enum Target {
    Desktop,
    /// With the session's title, if it has one yet.
    Terminal(Option<String>),
    /// VS Code's own terminal, in this directory.
    VsCode(String),
}

impl Target {
    /// From the session's host and terminal. None for the ones that are not
    /// ours to raise, like the VS Code extension. Reads the transcript, so not
    /// for the drawing thread.
    pub fn of(host: &str, term: &str, cwd: &str, transcript: &str) -> Option<Target> {
        match host {
            "cli" if term == "vscode" => Some(Target::VsCode(cwd.to_string())),
            "cli" => Some(Target::Terminal(crate::transcript::title(transcript))),
            "claude-desktop" => Some(Target::Desktop),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Default)]
struct Window {
    app: String,
    title: String,
}

fn is_desktop(app: &str) -> bool {
    app == "com.anthropic.Claude"
}

/// Only terminals, as a browser tab can have the same title.
fn is_terminal(app: &str) -> bool {
    let app = app.to_lowercase();
    let last = app.rsplit('.').next().unwrap_or("");
    last.contains("term") || ["ptyxis", "console", "konsole", "kitty", "alacritty", "ghostty", "foot", "tilix"].contains(&last)
}

fn is_vscode(app: &str) -> bool {
    let app = app.to_lowercase();
    ["com.microsoft.vscode", "com.visualstudio.code", "code", "code-url-handler", "code_code"].contains(&app.as_str())
}

/// "✳ Some title — COSMIC Terminal" is the window of "Some title", and not of
/// "Some". The sign in front changes while Claude works.
fn is_titled(window: &str, title: &str) -> bool {
    let bare = |s: &str| s.trim_start_matches(|c: char| !c.is_alphanumeric()).trim_end().to_string();
    let (window, title) = (bare(window), bare(title));
    !title.is_empty() && window.strip_prefix(&title).is_some_and(|rest| rest.is_empty() || [" — ", " – ", " - "].iter().any(|s| rest.starts_with(s)))
}

/// Which window to bring up. None if that is not clear: the wrong one is worse
/// than nothing.
fn pick(windows: &[Window], target: &Target) -> Option<usize> {
    let find = |ok: &dyn Fn(&Window) -> bool| -> Vec<usize> { (0..windows.len()).filter(|i| ok(&windows[*i])).collect() };
    match target {
        Target::Desktop => find(&|w| is_desktop(&w.app)).first().copied(),
        Target::VsCode(cwd) => {
            let all = find(&|w| is_vscode(&w.app));
            let titles: Vec<&str> = all.iter().map(|i| windows[*i].title.as_str()).collect();
            match (crate::x11::titles_for(&titles, cwd).as_slice(), all.as_slice()) {
                ([one], _) => Some(all[*one]),
                // Perhaps its title is set up not to have the folder in it.
                ([], [only]) => Some(*only),
                _ => None,
            }
        }
        Target::Terminal(title) => {
            let titled = find(&|w| is_terminal(&w.app) && title.as_ref().is_some_and(|t| is_titled(&w.title, t)));
            let all = find(&|w| is_terminal(&w.app));
            match (titled.as_slice(), all.as_slice()) {
                ([one], _) => Some(*one),
                // Perhaps in another tab, or it has no title yet.
                ([], [only]) => Some(*only),
                _ => None,
            }
        }
    }
}

#[derive(Default)]
struct State {
    windows: Vec<(ExtForeignToplevelHandleV1, Window)>,
}

/// Bring up the window. Says whether it asked COSMIC to.
pub fn focus(target: &Target) -> Result<bool, Box<dyn std::error::Error>> {
    Ok(find(target, true)?.is_some())
}

/// The window, brought up if `activate`.
fn find(target: &Target, activate: bool) -> Result<Option<Window>, Box<dyn std::error::Error>> {
    let conn = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init::<State>(&conn)?;
    let qh = queue.handle();
    let _list: ExtForeignToplevelListV1 = globals.bind(&qh, 1..=1, ())?;
    // No newer versions than these: see the top of the XML file.
    let info: ZcosmicToplevelInfoV1 = globals.bind(&qh, 2..=2, ())?;
    let manager: ZcosmicToplevelManagerV1 = globals.bind(&qh, 1..=1, ())?;
    let seat: wl_seat::WlSeat = globals.bind(&qh, 1..=1, ())?;
    let mut state = State::default();
    // One for the windows, one more for anything sent in answer to that.
    queue.roundtrip(&mut state)?;
    queue.roundtrip(&mut state)?;
    let windows: Vec<Window> = state.windows.iter().map(|(_, w)| w.clone()).collect();
    let Some(i) = pick(&windows, target) else { return Ok(None) };
    let toplevel = info.get_cosmic_toplevel(&state.windows[i].0, &qh, ());
    queue.roundtrip(&mut state)?;
    if activate {
        manager.activate(&toplevel, &seat);
        // Make sure it arrives, and hear about it if it was refused.
        queue.roundtrip(&mut state)?;
    }
    Ok(Some(windows[i].clone()))
}

impl Dispatch<ExtForeignToplevelListV1, ()> for State {
    fn event(state: &mut Self, _: &ExtForeignToplevelListV1, ev: list::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let list::Event::Toplevel { toplevel } = ev {
            state.windows.push((toplevel, Window::default()));
        }
    }
    event_created_child!(State, ExtForeignToplevelListV1, [
        list::EVT_TOPLEVEL_OPCODE => (ExtForeignToplevelHandleV1, ()),
    ]);
}

impl Dispatch<ExtForeignToplevelHandleV1, ()> for State {
    fn event(state: &mut Self, h: &ExtForeignToplevelHandleV1, ev: handle::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let handle::Event::Closed = ev {
            state.windows.retain(|(w, _)| w.id() != h.id());
            return;
        }
        let Some((_, w)) = state.windows.iter_mut().find(|(w, _)| w.id() == h.id()) else { return };
        match ev {
            handle::Event::Title { title } => w.title = title,
            handle::Event::AppId { app_id } => w.app = app_id,
            _ => {}
        }
    }
}

impl Dispatch<ZcosmicToplevelInfoV1, ()> for State {
    fn event(_: &mut Self, _: &ZcosmicToplevelInfoV1, _: info::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
    // Never sent to version 2, but this has to be here.
    event_created_child!(State, ZcosmicToplevelInfoV1, [
        info::EVT_TOPLEVEL_OPCODE => (ZcosmicToplevelHandleV1, ()),
    ]);
}

impl Dispatch<ZcosmicToplevelHandleV1, ()> for State {
    fn event(_: &mut Self, _: &ZcosmicToplevelHandleV1, _: cosmic_handle::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<ZcosmicToplevelManagerV1, ()> for State {
    fn event(_: &mut Self, _: &ZcosmicToplevelManagerV1, _: manager::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<wl_seat::WlSeat, ()> for State {
    fn event(_: &mut Self, _: &wl_seat::WlSeat, _: wl_seat::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(_: &mut Self, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    const TERM: &str = "com.system76.CosmicTerm";

    fn windows(list: &[(&str, &str)]) -> Vec<Window> {
        list.iter().map(|(app, title)| Window { app: app.to_string(), title: title.to_string() }).collect()
    }

    fn terminal(title: &str) -> Target {
        Target::Terminal(Some(title.into()))
    }

    #[test]
    fn titles() {
        assert!(is_titled("✳ Fix the bug — COSMIC Terminal", "Fix the bug"));
        assert!(is_titled("⠂ Fix the bug — COSMIC Terminal", "Fix the bug"), "while it works");
        assert!(is_titled("Fix the bug", "Fix the bug"));
        assert!(is_titled("✳ Fix a - b — COSMIC Terminal", "Fix a - b"));
        assert!(!is_titled("✳ Fix the bug in the parser — COSMIC Terminal", "Fix the bug"));
        assert!(!is_titled("✳ Do not Fix the bug — COSMIC Terminal", "Fix the bug"));
        assert!(!is_titled("COSMIC Terminal", ""));
        assert!(!is_titled("anything", "✳ "));
    }

    #[test]
    fn terminals_are_told_from_other_apps() {
        for app in [TERM, "org.gnome.Ptyxis", "org.gnome.Console", "org.kde.konsole", "kitty", "Alacritty", "com.mitchellh.ghostty", "foot", "org.wezfurlong.wezterm"] {
            assert!(is_terminal(app), "{app}");
        }
        for app in ["brave-browser", "com.anthropic.Claude", "com.system76.CosmicFiles", "code", "spotify", ""] {
            assert!(!is_terminal(app), "{app}");
        }
    }

    #[test]
    fn picks_the_right_window() {
        let w = windows(&[
            ("brave-browser", "Sync files"),
            (TERM, "✳ Sync files — COSMIC Terminal"),
            ("com.anthropic.Claude", "Claude"),
            (TERM, "⠂ Install the app — COSMIC Terminal"),
        ]);
        assert_eq!(pick(&w, &terminal("Sync files")), Some(1), "and not the browser");
        assert_eq!(pick(&w, &terminal("Install the app")), Some(3));
        assert_eq!(pick(&w, &Target::Desktop), Some(2));
        assert_eq!(pick(&w[..2], &Target::Desktop), None);
    }

    #[test]
    fn vscode_terminals_go_by_folder() {
        const CODE: &str = "com.microsoft.VSCode";
        let vscode = |cwd: &str| Target::VsCode(cwd.into());
        let w = windows(&[
            (TERM, "✳ game — COSMIC Terminal"),
            (CODE, "main.rs - game - Visual Studio Code"),
            ("brave-browser", "game - Brave"),
            (CODE, "Welcome - example.github.io - Visual Studio Code"),
        ]);
        assert_eq!(pick(&w, &vscode("/p/game")), Some(1), "and not the terminal or the browser");
        assert_eq!(pick(&w, &vscode("/p/game/src/deep")), Some(1), "in a subfolder");
        assert_eq!(pick(&w, &vscode("/p/example.github.io")), Some(3));
        assert_eq!(pick(&w, &vscode("/p/other")), None, "two windows, and neither is it");
        assert_eq!(pick(&w[..2], &vscode("/p/other")), Some(1), "the only VS Code window");
        assert_eq!(pick(&w[..1], &vscode("/p/game")), None, "never a terminal");
        let same = windows(&[(CODE, "a.rs - game - Visual Studio Code"), (CODE, "b.rs - game - Visual Studio Code")]);
        assert_eq!(pick(&same, &vscode("/p/game")), None, "two with this folder");
        for app in [CODE, "code", "Code"] {
            assert!(is_vscode(app) && !is_terminal(app), "{app}");
        }
        assert!(!is_vscode(TERM) && !is_vscode("com.anthropic.Claude"));
    }

    #[test]
    fn unclear_means_nothing() {
        let two = windows(&[(TERM, "✳ Same — COSMIC Terminal"), (TERM, "✳ Same — COSMIC Terminal")]);
        assert_eq!(pick(&two, &terminal("Same")), None, "two with this title");
        assert_eq!(pick(&two, &terminal("Other")), None);
        assert_eq!(pick(&two, &Target::Terminal(None)), None);
        assert_eq!(pick(&two[..1], &terminal("Other")), Some(0), "the only terminal");
        assert_eq!(pick(&two[..1], &Target::Terminal(None)), Some(0));
        assert_eq!(pick(&[], &terminal("Same")), None);
    }

    /// On a real COSMIC desktop, without bringing anything up. Set
    /// CLAMOEBAR_LIVE to "host|term|cwd|transcript" lines, then
    /// `cargo test live -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn live() {
        for line in std::env::var("CLAMOEBAR_LIVE").unwrap().lines() {
            let [host, term, cwd, transcript] = line.split('|').collect::<Vec<_>>()[..] else { panic!("{line}") };
            let found = Target::of(host, term, cwd, transcript).map(|t| (find(&t, false).unwrap(), t));
            println!("{host}: {found:?}");
        }
    }

    #[test]
    fn only_terminals_and_the_desktop_app() {
        // "none", another terminal, or hooks too old to say.
        for term in ["none", "tmux", ""] {
            assert_eq!(Target::of("cli", term, "/p/game", ""), Some(Target::Terminal(None)), "{term}");
        }
        assert_eq!(Target::of("cli", "vscode", "/p/game", ""), Some(Target::VsCode("/p/game".into())));
        assert_eq!(Target::of("claude-desktop", "none", "", ""), Some(Target::Desktop));
        assert_eq!(Target::of("claude-desktop", "vscode", "", ""), Some(Target::Desktop), "only started from there");
        // Scripts have no window of their own, and VS Code has its own way.
        for host in ["claude-vscode", "sdk-cli", "sdk-py", ""] {
            assert_eq!(Target::of(host, "vscode", "/p/game", ""), None, "{host}");
        }
    }
}
