//! What floats over the window: on the Mac it stands in windows of its own,
//! where `ui.glass` shows nothing and a bare panel is the system's grey. No
//! test can draw that, so the interface's own code is read instead.

use std::path::{Path, PathBuf};

fn files(dir: &Path, into: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("the interface is there") {
        let path = entry.expect("a file").path();
        if path.is_dir() {
            files(&path, into);
        } else if path.extension().is_some_and(|kind| kind == "luau") {
            into.push(path);
        }
    }
}

fn sources() -> Vec<(String, String)> {
    let ui = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ui");
    let mut found = Vec::new();
    files(&ui.join("ds"), &mut found);
    files(&ui.join("screens"), &mut found);
    found
        .into_iter()
        .map(|path| {
            let name = path.strip_prefix(&ui).expect("inside").display();
            let text = std::fs::read_to_string(&path).expect("text");
            (name.to_string(), text)
        })
        .collect()
}

#[test]
fn every_panel_that_opens_is_drawn_on_a_pane() {
    const KINDS: [&str; 4] = ["ui.menu", "ui.submenu", "ui.popover", "ui.hover_card"];
    let mut seen = 0;
    for (name, text) in sources() {
        for kind in KINDS {
            for (at, _) in text.match_indices(kind) {
                let given = &text[at + kind.len()..];
                if given.starts_with(|next: char| next.is_alphanumeric() || next == '_') {
                    continue;
                }
                seen += 1;
                // Given at once, or made of it just above (`ds/select.luau`).
                let pane = given.starts_with("(pane.look {")
                    || given.starts_with("(pane_look.look {")
                    || (given.starts_with("(look)")
                        && text.contains("local look: any = pane.look {"));
                assert!(pane, "{name}: {kind} is not given `pane.look`");
            }
        }
    }
    assert!(seen >= 9, "only {seen} were found");
}

#[test]
fn only_the_bars_along_the_window_are_glass() {
    for (name, text) in sources() {
        let code = text
            .lines()
            .filter(|line| !line.trim_start().starts_with("--"));
        let glass = code.filter(|line| line.contains("ui.glass")).count();
        assert_eq!(glass > 0, name == "ds/bar_glass.luau", "{name}");
    }
}
