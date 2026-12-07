//! Fork-aware updates (lightcraft-fujix): instead of downloading upstream's release builds, which
//! would replace this fork's build, compare the source checkout this app was built from with
//! `upstream/main` and, on request, run `fork/update.sh` in Terminal (fetch, merge, rebuild,
//! reinstall, relaunch).
//!
//! Only the desktop build has it; the checkout is the one the binary was compiled in.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

/// What the last check found.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Found {
    /// `behind` upstream commits are not in this checkout yet.
    Behind {
        behind: usize,
        upstream_version: Option<String>,
        latest: Vec<String>,
    },
    UpToDate,
}

#[derive(Debug, Default)]
enum State {
    #[default]
    Idle,
    Checking {
        rx: Receiver<Result<Found, String>>,
        manual: bool,
    },
    Show(Result<Found, String>),
    Launched,
}

#[derive(Debug, Default)]
pub(crate) struct ForkUpdate {
    state: State,
    started: bool,
}

/// The workspace root: this crate lives in `<root>/crates/ui-egui`.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2).map(Path::to_path_buf).unwrap_or_default()
}

fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git").arg("-C").arg(root).args(args).output().map_err(|e| format!("could not run git: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
    } else {
        Err(format!("git {} failed: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim()))
    }
}

/// `[workspace.package] version` from a Cargo.toml's text.
fn workspace_version(toml: &str) -> Option<String> {
    let mut in_pkg = false;
    for line in toml.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_pkg = line == "[workspace.package]";
            continue;
        }
        if in_pkg && let Some(rest) = line.strip_prefix("version") {
            return Some(rest.trim_start().trim_start_matches('=').trim().trim_matches('"').to_owned());
        }
    }
    None
}

fn check_checkout(root: &Path) -> Result<Found, String> {
    if !root.join(".git").exists() {
        return Err(format!("The source checkout this app was built from is missing: {}", root.display()));
    }
    git(root, &["fetch", "--quiet", "upstream"])?;
    let behind: usize = git(root, &["rev-list", "--count", "HEAD..upstream/main"])?.parse().map_err(|e| format!("unexpected git output: {e}"))?;
    if behind == 0 {
        return Ok(Found::UpToDate);
    }
    let upstream_version = git(root, &["show", "upstream/main:Cargo.toml"]).ok().and_then(|t| workspace_version(&t));
    let latest = git(root, &["log", "--format=%s", "-5", "HEAD..upstream/main"])?.lines().map(str::to_owned).collect();
    Ok(Found::Behind { behind, upstream_version, latest })
}

impl ForkUpdate {
    /// Call every frame. `manual`: Help ▸ Check for Updates was chosen; `at_start`: the startup
    /// check is enabled (it runs once per launch and only shows a dialog when updates exist).
    pub(crate) fn tick(&mut self, ctx: &egui::Context, manual: bool, at_start: bool) {
        let start = manual || (at_start && !self.started);
        if start && !matches!(self.state, State::Checking { .. }) {
            self.started = true;
            let (tx, rx) = channel();
            let ctx = ctx.clone();
            let root = root();
            std::thread::spawn(move || {
                let _ = tx.send(check_checkout(&root));
                ctx.request_repaint();
            });
            self.state = State::Checking { rx, manual };
        }
        if let State::Checking { rx, manual } = &self.state {
            let manual = *manual;
            match rx.try_recv() {
                Ok(found) => {
                    // At start, stay quiet unless there is something to install.
                    self.state = if manual || matches!(found, Ok(Found::Behind { .. })) { State::Show(found) } else { State::Idle };
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => self.state = State::Show(Err("the update check stopped unexpectedly".into())),
            }
        }
    }

    pub(crate) fn show(&mut self, ctx: &egui::Context) {
        let current = env!("CARGO_PKG_VERSION");
        match &self.state {
            State::Idle | State::Launched | State::Checking { manual: false, .. } => {}
            State::Checking { manual: true, .. } => {
                window().show(ctx, |ui| ui.label("Checking the main LightCraft repository for changes…"));
            }
            State::Show(Ok(Found::UpToDate)) => {
                self.show_message(ctx, &format!("You're up to date with the main LightCraft repository (version {current})."));
            }
            State::Show(Ok(Found::Behind { behind, upstream_version, latest })) => {
                let (behind, upstream_version, latest) = (*behind, upstream_version.clone(), latest.clone());
                self.show_behind(ctx, current, behind, upstream_version.as_deref(), &latest);
            }
            State::Show(Err(e)) => {
                let text = format!("Couldn't check for updates: {e}");
                self.show_message(ctx, &text);
            }
        }
    }

    fn show_message(&mut self, ctx: &egui::Context, text: &str) {
        let mut close = false;
        window().show(ctx, |ui| {
            ui.label(text);
            close = ui.button("OK").clicked();
        });
        if close {
            self.state = State::Idle;
        }
    }

    fn show_behind(&mut self, ctx: &egui::Context, current: &str, behind: usize, upstream: Option<&str>, latest: &[String]) {
        let (mut close, mut update) = (false, false);
        window().show(ctx, |ui| {
            let version = upstream.filter(|v| *v != current).map(|v| format!(" (version {v}; you have {current})")).unwrap_or_default();
            ui.label(format!("The main LightCraft repository has {behind} new change{}{version}.", if behind == 1 { "" } else { "s" }));
            if !latest.is_empty() {
                ui.add_space(4.0);
                ui.label("Latest:");
                for line in latest {
                    ui.label(format!("• {line}"));
                }
            }
            ui.add_space(6.0);
            ui.label("Update merges them into your Fujifilm fork, rebuilds LightCraft and reinstalls it in Applications. It runs in a Terminal window; if the merge has conflicts it stops without changing anything. Quit LightCraft when Terminal asks, and it reopens when done.");
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                update = ui.button("Update").clicked();
                close = ui.button("Later").clicked();
            });
        });
        if update {
            let script = root().join("fork/update.sh");
            self.state = match Command::new("open").args(["-a", "Terminal"]).arg(&script).spawn() {
                Ok(_) => State::Launched,
                Err(e) => State::Show(Err(format!("could not open {} in Terminal: {e}", script.display()))),
            };
        } else if close {
            self.state = State::Idle;
        }
    }
}

fn window() -> egui::Window<'static> {
    egui::Window::new("LightCraft Updates")
        .id(egui::Id::unique("lightcraft.fork_update"))
        .collapsible(false)
        .resizable(false)
        .default_width(420.0)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_workspace_version() {
        let toml = "[workspace]\nmembers = []\n\n[workspace.package]\nversion = \"0.22.0\"\nedition = \"2024\"\n";
        assert_eq!(workspace_version(toml).as_deref(), Some("0.22.0"));
        assert_eq!(workspace_version("[package]\nversion = \"1\"\n"), None);
    }

    #[test]
    fn root_is_the_workspace() {
        assert!(root().join("Cargo.toml").exists());
        assert!(root().join("crates/ui-egui").exists());
    }
}
