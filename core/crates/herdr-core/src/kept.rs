//! Lost kept records stay live without a holder until a replacement shell starts.
use crate::holder_proto as proto;
use crate::input::{OUTPUT_SETTLE, PASTE_GAP, Step};
use crate::runtime::{Core, now_ms};
use crate::terminals::{KEEP_RETRY_MS, Terminal};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

/// The label naming the command that brings a lost program back, e.g.
/// `claude --resume <id>`. Whoever knows the program sets it; core types it
/// once into the replacement shell.
const RESUME: &str = "hc.resume";

impl Terminal {
    pub(crate) fn schedule_restart(&mut self, now: u64) {
        let stable = self.program_started_ms.is_some_and(|at| now.saturating_sub(at) >= 10_000);
        self.restart_delay_ms = if stable {
            KEEP_RETRY_MS
        } else {
            match self.restart_delay_ms {
                0 => KEEP_RETRY_MS,
                KEEP_RETRY_MS => 3000,
                3000 => 6000,
                6000 => 12_000,
                12_000 => 30_000,
                _ => 60_000,
            }
        };
        self.restart_after_ms = now + self.restart_delay_ms;
        self.program_started_ms = None;
    }
}

impl Core {
    pub(crate) fn spawn_failed(&self, st: &mut crate::runtime::State, id: u32) {
        let t = st.reg.terminals.get_mut(&id).expect("failed spawn");
        t.holder = None;
        t.pid = None;
        if st.killing.contains(&id) || !t.keep || t.reason.as_deref().is_none_or(|r| r == "spawn_pending") {
            let reason = t.reason.clone().filter(|r| r != "spawn_pending").unwrap_or_else(|| "holder_lost".into());
            self.record_finish(st, id, proto::Exit { code: None, signal: None }, &reason);
        } else {
            t.schedule_restart(now_ms());
        }
        self.save(st);
        self.changed.notify_waiters();
    }

    pub(crate) async fn recover_kept(self: Arc<Self>, startup: bool) {
        let pending = self.lock().reg.terminals.values().any(|t| t.is_live() && t.keep && t.holder.is_none());
        if !pending || crate::platform::host_shutdown_in_progress() {
            return;
        }
        if self.sweeps.load(Ordering::SeqCst) != 0 || self.lock().stopping || self.restart.load(Ordering::SeqCst) {
            return;
        }
        if let Err(e) = self.ensure_holder().await {
            eprintln!("core: kept terminals waiting for a holder: {e}");
            return;
        }
        let shell = match crate::config::load(&self.paths.config).and_then(|settings| settings.shell()) {
            Ok(shell) => shell,
            Err(e) => {
                eprintln!("core: kept terminals waiting for a shell: {}", e.message);
                return;
            }
        };
        let base_env = crate::platform::program_env().await;
        let mut st = self.lock();
        if st.stopping
            || self.restart.load(Ordering::SeqCst)
            || self.sweeps.load(Ordering::SeqCst) != 0
            || crate::platform::host_shutdown_in_progress()
        {
            return;
        }
        let ids: Vec<u32> = st
            .reg
            .terminals
            .values()
            .filter(|t| t.is_live() && t.keep && t.holder.is_none() && (startup || t.restart_after_ms <= now_ms()))
            .map(|t| t.id())
            .collect();
        let mut dropped = Vec::new();
        for id in ids {
            let Some(holder) = st.current() else { break };
            let instance = holder.instance.clone();
            let t = st.reg.terminals.get_mut(&id).expect("pending");
            // Someone who kills just the program means to end it. Before a core
            // start it was more likely the machine going down.
            let ended = !startup && t.reason.as_deref() == Some("signaled");
            let resumes = t.labels.contains_key(RESUME);
            let env = crate::api::child_env(base_env.clone(), t.restart_env.clone());
            let cwd = t
                .last_cwd
                .as_ref()
                .filter(|p| std::path::Path::new(p).is_dir())
                .or_else(|| std::path::Path::new(&t.cwd).is_dir().then_some(&t.cwd))
                .cloned()
                .unwrap_or_else(|| {
                    env.get("HOME").or_else(|| env.get("USERPROFILE")).cloned().unwrap_or_else(|| "/".into())
                });
            let (env, scope) = crate::api::terminal_env(&self, id, &cwd, env);
            t.scope = Some(scope);
            t.holder = Some(instance);
            t.argv = shell.clone();
            t.cwd = cwd.clone();
            t.template = None;
            t.reported = false;
            t.title.clear();
            t.full_screen = false;
            t.win32_input = false;
            t.printed = 0;
            t.screen = "exact".into();
            t.submit = None;
            t.stop = None;
            t.paste_gap_ms = None;
            let spawn = proto::Spawn { argv: t.argv.clone(), env, cwd, cols: t.cols, rows: t.rows };
            let mut screen = ghostty_vt::Terminal::new(t.cols, t.rows, self.history_bytes());
            screen.set_xtversion(&t.identity);
            st.screens.insert(id, screen);
            // Claim and queue the snapshot before sending: a slow holder never gets a second spawn.
            // If a crash leaves the spawn unrecorded, the next start kills it.
            self.save(&st);
            if let Some(link) = st.link(id) {
                link.send(&proto::json_frame(proto::SPAWN, id, &spawn));
            }
            match (resumes, ended) {
                (true, false) => drop(tokio::spawn(self.clone().resume(id, Instant::now()))),
                (true, true) => dropped.push(id),
                (false, _) => {}
            }
        }
        drop(st);
        for id in dropped {
            self.clear_resume(id);
        }
    }

    /// Types a recovered terminal's resume command once its shell, spawned at
    /// `since`, waits at its prompt: it printed something, went quiet, and is
    /// not running something else (an ssh-add asking for a passphrase).
    /// A person who uses the shell first keeps it, and the command is dropped.
    async fn resume(self: Arc<Self>, id: u32, since: Instant) {
        let command = |st: &crate::runtime::State| st.reg.terminals.get(&id)?.labels.get(RESUME).cloned();
        let Some(resume) = command(&self.lock()) else { return };
        let person = |st: &crate::runtime::State, at| st.gates.get(&id).is_some_and(|g| g.person_since(at));
        let (mut seen, mut was_busy) = (since, false);
        let taken = loop {
            tokio::time::sleep(Duration::from_millis(150)).await;
            let shell = {
                let st = self.lock();
                let Some(t) = st.reg.terminals.get(&id).filter(|t| t.is_live() && t.holder.is_some()) else {
                    return; // lost again: the next recovery resumes it
                };
                t.pid
            };
            let Some(shell) = shell.map(|pid| pid as i32) else { continue };
            // Line editors turn bracketed paste on just while they read a line.
            // Without it, a child means busy: shells may run their startup
            // files' programs in their own process group.
            let mut busy = self.foreground(id).await != shell;
            if !busy && !self.lock().screens.get(&id).is_some_and(|s| s.dec_mode(2004)) {
                busy = crate::sweep::has_child(shell);
            }
            let st = self.lock();
            // Keys typed while the shell was busy answered that program.
            if person(&st, seen) && !was_busy {
                break true;
            }
            let quiet = |at: &Instant| *at > since && at.elapsed() >= OUTPUT_SETTLE;
            if !busy && st.last_output.get(&id).is_some_and(quiet) {
                break false;
            }
            (seen, was_busy) = (Instant::now(), busy);
        };
        let typed = self.type_in(id, Duration::ZERO, false, |st, t| {
            if taken || (person(st, seen) && !was_busy) || t.labels.get(RESUME) != Some(&resume) {
                return Ok(((), Vec::new()));
            }
            let screen = st.screens.get(&id).expect("live terminal has a screen");
            let text = crate::input::paste(screen.dec_mode(2004), &resume);
            Ok(((), vec![Step::Write(text), Step::Pause(PASTE_GAP), Step::Write(b"\r".to_vec())]))
        });
        if let Err(e) = typed.await {
            eprintln!("core: {} not resumed: {}", crate::terminals::address(id), e.message);
        } else if command(&self.lock()).as_ref() == Some(&resume) {
            self.clear_resume(id); // not one an agent the person started set meanwhile
        }
    }

    fn clear_resume(&self, id: u32) {
        let mut st = self.lock();
        let Some(was) = st.reg.terminals.get(&id).cloned() else { return };
        let _ = st.reg.label(id, &[(RESUME.to_owned(), String::new())].into());
        self.save(&st);
        let data = serde_json::json!({ "labels": st.reg.terminals[&id].labels });
        self.emit_from(&mut st, "labels", id, data, Some(&was));
    }
}

#[cfg(test)]
mod tests {
    use crate::terminals::{NewTerminal, Registry};

    #[test]
    fn retries_back_off_forever_and_reset_only_after_a_stable_program() {
        let mut reg = Registry::default();
        let id = reg.create(NewTerminal { argv: vec!["sh".into()], keep: true, ..Default::default() }, 0).unwrap();
        let t = reg.terminals.get_mut(&id).unwrap();
        for delay in [1500, 3000, 6000, 12_000, 30_000, 60_000, 60_000] {
            t.schedule_restart(100_000);
            assert_eq!(t.restart_delay_ms, delay);
            assert_eq!(t.restart_after_ms, 100_000 + delay);
        }
        t.program_started_ms = Some(90_001);
        t.schedule_restart(100_000);
        assert_eq!(t.restart_delay_ms, 60_000, "a short-lived program does not reset retries");
        t.program_started_ms = Some(90_000);
        t.schedule_restart(100_000);
        assert_eq!(t.restart_delay_ms, 1500);
        t.schedule_restart(100_000);
        assert_eq!(t.restart_delay_ms, 3000);
        assert!(t.is_live());
    }
}
