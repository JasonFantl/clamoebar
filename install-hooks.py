#!/usr/bin/env python3
"""Add the clamoebar hooks to ~/.claude/settings.json (user level, so every
Claude Code session reports, including the VS Code extension's).

Keeps every hook you already have, makes a backup first, and is safe to run
twice. Run with --remove to take the clamoebar hooks back out.
"""
import json, re, shutil, sys, time
from pathlib import Path

PORT = 7357
BACKUP, KEEP = "settings.json.bak-", 3
EVENTS = [
    "SessionStart", "UserPromptSubmit", "PreToolUse", "PostToolUse",
    "PostToolUseFailure", "PermissionRequest", "PermissionDenied",
    "Notification", "Elicitation", "ElicitationResult",
    "SubagentStart", "SubagentStop", "Stop", "StopFailure", "SessionEnd",
    "PreCompact", "PostCompact",
]
# Silent and fast: if clamoebar is not running, curl fails in a millisecond.
# The 3 s is only for a computer too busy to answer, where 1 s lost events, and `|| true` keeps Claude Code from showing a hook error.
COMMAND = (
    "curl -s -m 3 -o /dev/null -H 'Content-Type: application/json' "
    # Says whether the session runs in a terminal or the VS Code extension.
    '-H "X-Clamoebar-Host: $CLAUDE_CODE_ENTRYPOINT" '
    # Says which terminal: VS Code's own is "vscode". curl leaves out empty
    # headers, hence "none", so that a resumed session does not keep an old one.
    '-H "X-Clamoebar-Term: ${TERM_PROGRAM:-none}" '
    f"--data-binary @- http://127.0.0.1:{PORT}/hook || true"
)
HANDLER = {"type": "command", "command": COMMAND, "timeout": 5}


def is_ours(group):
    # By URL, so older versions of the command are replaced too.
    return any(f"127.0.0.1:{PORT}/hook" in h.get("command", "") for h in group.get("hooks", []))


def main():
    path = Path.home() / ".claude" / "settings.json"
    try:
        settings = json.loads(path.read_text()) if path.exists() else {}
    except ValueError as e:
        sys.exit(f"clamoebar: {path} is not valid JSON, so it was left alone. Please fix it first. ({e})")
    before = json.dumps(settings)

    hooks = settings.setdefault("hooks", {})
    remove = "--remove" in sys.argv
    for event in EVENTS:
        groups = [g for g in hooks.get(event, []) if not is_ours(g)]
        if not remove:
            groups.append({"hooks": [HANDLER]})
        if groups:
            hooks[event] = groups
        else:
            hooks.pop(event, None)
    if not hooks:
        settings.pop("hooks", None)

    if json.dumps(settings) == before:
        print(f"nothing to change in {path}")
        return
    if path.exists():
        backup = path.with_name(f"{BACKUP}{int(time.time())}")
        shutil.copy2(path, backup)
        print(f"backup: {backup}")
        # Keep our newest few. Only ones named just like ours.
        ours = [p for p in path.parent.iterdir() if re.fullmatch(re.escape(BACKUP) + r"\d{10}", p.name)]
        for old in sorted(ours)[:-KEEP]:
            old.unlink()

    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(settings, indent=2) + "\n")
    print(("removed clamoebar hooks from " if remove else "installed clamoebar hooks in ") + str(path))
    print("new Claude Code sessions pick this up; restart open ones (or reload the VS Code window)")


if __name__ == "__main__":
    main()
