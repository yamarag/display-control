//! The one thread that owns the shortcuts and the settings and sends the switch commands.
//!
//! Registering a shortcut runs on the main thread and blocks the caller until it is done, so the
//! main thread must never wait for the shortcuts or the monitors. It only puts jobs in a queue,
//! and this thread handles them in that order. Nothing else can reach the shortcuts, so there is
//! no lock to wait for.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::time::Instant;

use serde::Serialize;

use crate::monitor::{Model, SwitchError, Target};
use crate::settings::Settings;
use crate::shortcuts::{Registrar, ShortcutBook, ShortcutError, ShortcutState};
use crate::switcher::{Outcome, Switcher};

/// Called once with the answer.
pub type Reply<T> = Box<dyn FnOnce(T) + Send>;

pub enum Job {
    /// A button in the panel.
    Switch {
        target: Target,
        pressed_at: Instant,
    },
    ShortcutPressed {
        accelerator: String,
        pressed_at: Instant,
    },
    GetShortcuts {
        reply: Reply<Vec<ShortcutState>>,
    },
    SetShortcut {
        target: String,
        accelerator: Option<String>,
        reply: Reply<Result<Vec<ShortcutState>, ShortcutError>>,
    },
    SetPaused {
        paused: bool,
        reply: Reply<()>,
    },
}

/// The shortcuts were not paused because the settings window does not have the focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PauseError {
    NotFocused,
}

/// The way to the worker thread, used on the main thread. Nothing here blocks.
pub struct Jobs {
    queue: Sender<Job>,
    /// Follows the window's focus events. Asking the window does not work on Windows: there the
    /// page inside the window has the focus, not the window itself.
    settings_focused: AtomicBool,
}

impl Jobs {
    pub fn new(queue: Sender<Job>) -> Self {
        Self {
            queue,
            settings_focused: AtomicBool::new(false),
        }
    }

    pub fn send(&self, job: Job) {
        // It fails only when the app is ending.
        let _ = self.queue.send(job);
    }

    /// Call it for every focus event of the settings window, and with `false` when it closes.
    /// Without the focus the shortcuts always work, even if the page does not resume them.
    pub fn settings_focus_changed(&self, focused: bool) {
        self.settings_focused.store(focused, Ordering::Relaxed);
        if !focused {
            self.send(Job::SetPaused {
                paused: false,
                reply: Box::new(|()| {}),
            });
        }
    }

    /// Pauses the shortcuts only while the settings window has the focus. Losing it is what
    /// resumes them for sure, so a pause that comes after that would stay forever.
    pub fn set_paused(&self, paused: bool, reply: Reply<Result<(), PauseError>>) {
        if paused && !self.settings_focused.load(Ordering::Relaxed) {
            reply(Err(PauseError::NotFocused));
            return;
        }
        self.send(Job::SetPaused {
            paused,
            reply: Box::new(|()| reply(Ok(()))),
        });
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SwitchResult {
    /// `None` when a shortcut did not lead to one input.
    pub target: Option<String>,
    pub error: Option<SwitchError>,
}

/// Tells the windows what happened.
pub trait Reporter {
    /// `open_panel` is true when the owner may have no window open to see the error.
    fn switch_result(&self, result: SwitchResult, open_panel: bool);
    fn shortcuts_changed(&self, states: Vec<ShortcutState>);
}

pub struct Worker<R: Registrar, U: Reporter> {
    models: &'static [Model],
    switcher: Arc<Switcher>,
    book: ShortcutBook<R>,
    settings: Settings,
    settings_path: PathBuf,
    reporter: U,
}

impl<R: Registrar, U: Reporter> Worker<R, U> {
    pub fn new(
        models: &'static [Model],
        switcher: Arc<Switcher>,
        registrar: R,
        settings: Settings,
        settings_path: PathBuf,
        reporter: U,
    ) -> Self {
        Self {
            models,
            switcher,
            book: ShortcutBook::start(registrar, models, &settings.shortcuts),
            settings,
            settings_path,
            reporter,
        }
    }

    /// Handles the jobs in order until the app ends.
    pub fn run(mut self, jobs: Receiver<Job>) {
        for job in jobs {
            self.handle(job);
        }
    }

    fn handle(&mut self, job: Job) {
        match job {
            Job::Switch { target, pressed_at } => self.switch(target, pressed_at, false),
            Job::ShortcutPressed {
                accelerator,
                pressed_at,
            } => self.shortcut_pressed(&accelerator, pressed_at),
            Job::GetShortcuts { reply } => reply(self.book.states()),
            Job::SetShortcut {
                target,
                accelerator,
                reply,
            } => reply(self.set_shortcut(&target, accelerator)),
            Job::SetPaused { paused, reply } => {
                self.set_paused(paused);
                reply(());
            }
        }
    }

    fn shortcut_pressed(&self, accelerator: &str, pressed_at: Instant) {
        // The press can have been on its way when the shortcuts were paused or changed.
        let candidates = self.book.targets_for(accelerator);
        if self.book.is_paused() || candidates.is_empty() {
            return;
        }
        // Asked before looking at the monitors: just after a switch they may not answer, and a
        // repeated press must not end in an error.
        let is_repeat = |target: &Target| self.switcher.is_repeat(*target, pressed_at);
        if candidates.iter().any(is_repeat) {
            return;
        }
        let target = self
            .switcher
            .connected()
            .and_then(|connected| pick_target(&candidates, &connected));
        match target {
            Ok(target) => self.switch(target, pressed_at, true),
            Err(error) => self.reporter.switch_result(
                SwitchResult {
                    target: None,
                    error: Some(error),
                },
                true,
            ),
        }
    }

    fn switch(&self, target: Target, pressed_at: Instant, from_shortcut: bool) {
        let error = match self.switcher.switch(target, pressed_at) {
            Ok(Outcome::Sent) => None,
            Ok(Outcome::Ignored) => return,
            Err(error) => Some(error),
        };
        let result = SwitchResult {
            target: Some(target.key()),
            error,
        };
        self.reporter
            .switch_result(result, from_shortcut && error.is_some());
    }

    /// When the change cannot be saved it is taken back, so that what works now is also what works
    /// after the next start.
    fn set_shortcut(
        &mut self,
        target: &str,
        accelerator: Option<String>,
    ) -> Result<Vec<ShortcutState>, ShortcutError> {
        let target = Target::parse(self.models, target).ok_or(ShortcutError::Invalid)?;
        let before = self.book.to_saved();
        self.book.set(target, accelerator)?;

        let mut settings = self.settings.clone();
        // Added to what is there, so shortcuts of models this version does not know are kept.
        settings.shortcuts.extend(self.book.to_saved());
        let saved = settings.save(&self.settings_path).is_ok();
        if saved {
            self.settings = settings;
        } else {
            let previous = before.get(&target.key()).cloned().flatten();
            self.book.restore(target, previous);
        }
        let states = self.book.states();
        self.reporter.shortcuts_changed(states.clone());
        if saved {
            Ok(states)
        } else {
            Err(ShortcutError::SaveFailed)
        }
    }

    fn set_paused(&mut self, paused: bool) {
        if paused {
            self.book.pause();
        } else if self.book.is_paused() {
            self.book.resume();
            // Registering again can have found combinations that another app took meanwhile.
            self.reporter.shortcuts_changed(self.book.states());
        }
    }
}

/// Picks the input a shortcut means from the inputs that use it, by the models connected now.
pub fn pick_target(candidates: &[Target], connected: &[&Model]) -> Result<Target, SwitchError> {
    let is_connected = |target: &&Target| connected.iter().any(|m| m.id == target.model.id);
    let mut matches = candidates.iter().filter(is_connected);
    match (matches.next(), matches.next()) {
        (None, _) => Err(SwitchError::MonitorNotFound),
        (Some(target), None) => Ok(*target),
        (Some(_), Some(_)) => Err(SwitchError::SharedShortcut),
    }
}

/// The name of the start at login. The uninstaller removes it by this name (`windows/hooks.nsh`).
pub const AUTOSTART_NAME: &str = "display-control";

/// A file the Windows uninstaller leaves next to the settings after removing the start at login.
pub const AUTOSTART_REMOVED: &str = "autostart-removed";

/// Turns on the start at login the first time only, so it stays off once the owner turns it off.
/// The settings are saved first: if they cannot be saved, this would happen again on every start.
/// Installing the app again after an uninstall counts as the first time.
pub fn initialize_autostart(settings: &mut Settings, path: &Path, enable: impl FnOnce() -> bool) {
    let removed = path.with_file_name(AUTOSTART_REMOVED);
    if removed.exists() {
        let mut first_time = settings.clone();
        first_time.autostart_initialized = false;
        // Tried again on the next start if the settings cannot be saved. Nothing is turned on while
        // the file is there: that would overrule the owner on every start.
        if first_time.save(path).is_err() || std::fs::remove_file(removed).is_err() {
            return;
        }
        *settings = first_time;
    }
    if settings.autostart_initialized {
        return;
    }
    settings.autostart_initialized = true;
    let saved = settings.save(path).is_ok();
    if saved && enable() {
        return;
    }
    settings.autostart_initialized = false;
    if saved {
        // If this fails too, it is not tried again: staying off is better than overruling the owner.
        let _ = settings.save(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::BTreeSet;
    use std::rc::Rc;
    use std::sync::{Mutex, mpsc};
    use std::time::Duration;

    use crate::monitor::{Connector, Method, ModelInput, MonitorLink};

    static INPUTS: &[ModelInput] = &[
        ModelInput {
            id: "usbC",
            name: "USB-C",
            connector: Connector::UsbC,
            value: 1,
        },
        ModelInput {
            id: "displayPort",
            name: "DisplayPort",
            connector: Connector::DisplayPort,
            value: 2,
        },
    ];

    static TEST_MODELS: &[Model] = &[
        Model {
            id: "first",
            name: "First",
            method: Method::EizoUsb { product_id: 1 },
            inputs: INPUTS,
        },
        Model {
            id: "second",
            name: "Second",
            method: Method::EizoUsb { product_id: 2 },
            inputs: INPUTS,
        },
    ];

    const KEY_1: &str = "Control+Alt+Digit1";
    const KEY_2: &str = "Control+Alt+Digit2";
    const KEY_Z: &str = "Control+Alt+KeyZ";

    fn target(key: &str) -> Target {
        Target::parse(TEST_MODELS, key).unwrap()
    }

    type Connected = Result<Vec<&'static Model>, SwitchError>;

    /// A link to the given models that records what was sent. Tests can change its answers.
    #[derive(Clone)]
    struct FakeLink {
        connected: Arc<Mutex<Connected>>,
        switch: Arc<Mutex<Result<(), SwitchError>>>,
        sent: Arc<Mutex<Vec<String>>>,
    }

    impl MonitorLink for FakeLink {
        fn connected(&self) -> Connected {
            self.connected.lock().unwrap().clone()
        }

        fn switch(&self, target: Target) -> Result<(), SwitchError> {
            self.sent.lock().unwrap().push(target.key());
            *self.switch.lock().unwrap()
        }
    }

    #[derive(Clone, Default)]
    struct FakeRegistrar(Rc<RefCell<BTreeSet<String>>>);

    impl Registrar for FakeRegistrar {
        fn register(&self, accelerator: &str) -> bool {
            self.0.borrow_mut().insert(accelerator.to_string())
        }

        fn unregister(&self, accelerator: &str) {
            self.0.borrow_mut().remove(accelerator);
        }
    }

    #[derive(Clone, Debug, PartialEq)]
    enum Report {
        Switch(Option<String>, Option<SwitchError>, bool),
        Shortcuts(Vec<ShortcutState>),
    }

    #[derive(Clone, Default)]
    struct FakeReporter(Rc<RefCell<Vec<Report>>>);

    impl Reporter for FakeReporter {
        fn switch_result(&self, result: SwitchResult, open_panel: bool) {
            let report = Report::Switch(result.target, result.error, open_panel);
            self.0.borrow_mut().push(report);
        }

        fn shortcuts_changed(&self, states: Vec<ShortcutState>) {
            self.0.borrow_mut().push(Report::Shortcuts(states));
        }
    }

    /// A worker with fakes around it and a real settings file in a temporary folder.
    struct Bench {
        worker: Worker<FakeRegistrar, FakeReporter>,
        link: FakeLink,
        registrar: FakeRegistrar,
        reporter: FakeReporter,
        dir: tempfile::TempDir,
        start: Instant,
    }

    impl Bench {
        fn new(connected: Connected, switch: Result<(), SwitchError>) -> Self {
            let link = FakeLink {
                connected: Arc::new(Mutex::new(connected)),
                switch: Arc::new(Mutex::new(switch)),
                sent: Arc::default(),
            };
            let registrar = FakeRegistrar::default();
            let reporter = FakeReporter::default();
            let dir = tempfile::tempdir().unwrap();
            let worker = Worker::new(
                TEST_MODELS,
                Arc::new(Switcher::new(Box::new(link.clone()))),
                registrar.clone(),
                Settings::default(),
                dir.path().join("settings.json"),
                reporter.clone(),
            );
            Self {
                worker,
                link,
                registrar,
                reporter,
                dir,
                start: Instant::now(),
            }
        }

        /// With only the first model connected, and sending works.
        fn first_connected() -> Self {
            Self::new(Ok(vec![&TEST_MODELS[0]]), Ok(()))
        }

        fn press_shortcut(&mut self, accelerator: &str, ms: u64) {
            self.worker.handle(Job::ShortcutPressed {
                accelerator: accelerator.into(),
                pressed_at: self.start + Duration::from_millis(ms),
            });
        }

        fn press_button(&mut self, key: &str, ms: u64) {
            self.worker.handle(Job::Switch {
                target: target(key),
                pressed_at: self.start + Duration::from_millis(ms),
            });
        }

        fn set(
            &mut self,
            target: &str,
            accelerator: Option<&str>,
        ) -> Result<Vec<ShortcutState>, ShortcutError> {
            let (tx, rx) = mpsc::channel();
            self.worker.handle(Job::SetShortcut {
                target: target.into(),
                accelerator: accelerator.map(str::to_string),
                reply: Box::new(move |result| tx.send(result).unwrap()),
            });
            rx.try_recv().unwrap()
        }

        fn set_paused(&mut self, paused: bool) {
            let (tx, rx) = mpsc::channel();
            self.worker.handle(Job::SetPaused {
                paused,
                reply: Box::new(move |()| tx.send(()).unwrap()),
            });
            rx.try_recv().unwrap();
        }

        fn states(&mut self) -> Vec<ShortcutState> {
            let (tx, rx) = mpsc::channel();
            self.worker.handle(Job::GetShortcuts {
                reply: Box::new(move |states| tx.send(states).unwrap()),
            });
            rx.try_recv().unwrap()
        }

        fn accelerator(&mut self, key: &str) -> Option<String> {
            let states = self.states();
            let state = states.into_iter().find(|s| s.target == key);
            state.unwrap().accelerator
        }

        fn sent(&self) -> Vec<String> {
            self.link.sent.lock().unwrap().clone()
        }

        fn reports(&self) -> Vec<Report> {
            self.reporter.0.take()
        }

        /// Makes saving fail: a folder is in the place of the settings file.
        fn break_saving(&self) {
            std::fs::create_dir(self.settings_path()).unwrap();
        }

        fn settings_path(&self) -> PathBuf {
            self.dir.path().join("settings.json")
        }
    }

    fn picked(candidates: &[&str], connected: &[&Model]) -> Result<String, SwitchError> {
        let candidates: Vec<_> = candidates.iter().map(|key| target(key)).collect();
        pick_target(&candidates, connected).map(|t| t.key())
    }

    #[test]
    fn picks_the_candidate_that_is_connected() {
        let both = ["first/usbC", "second/usbC"];
        assert_eq!(
            picked(&both, &[&TEST_MODELS[1]]),
            Ok("second/usbC".to_string())
        );
        assert_eq!(picked(&both, &[]), Err(SwitchError::MonitorNotFound));
        assert_eq!(
            picked(&["first/usbC"], &[&TEST_MODELS[1]]),
            Err(SwitchError::MonitorNotFound)
        );
    }

    #[test]
    fn a_shortcut_shared_by_two_connected_models_is_refused() {
        assert_eq!(
            picked(
                &["first/usbC", "second/usbC"],
                &[&TEST_MODELS[0], &TEST_MODELS[1]]
            ),
            Err(SwitchError::SharedShortcut)
        );
    }

    #[test]
    fn the_same_model_twice_is_one_candidate() {
        assert_eq!(
            picked(
                &["first/usbC", "second/usbC"],
                &[&TEST_MODELS[0], &TEST_MODELS[0]]
            ),
            Ok("first/usbC".to_string())
        );
    }

    #[test]
    fn button_and_shortcut_send_once_between_them() {
        let mut bench = Bench::first_connected();
        bench.press_button("first/usbC", 0);
        bench.press_shortcut(KEY_1, 100);
        assert_eq!(bench.sent(), ["first/usbC"]);
        // The ignored press reports nothing.
        assert_eq!(
            bench.reports(),
            [Report::Switch(Some("first/usbC".into()), None, false)]
        );
    }

    #[test]
    fn a_repeated_shortcut_is_ignored_while_the_monitor_is_away() {
        let mut bench = Bench::first_connected();
        bench.press_shortcut(KEY_1, 0);
        // Changing inputs, the monitor does not answer for a while.
        *bench.link.connected.lock().unwrap() = Ok(vec![]);
        bench.press_shortcut(KEY_1, 100);
        bench.press_shortcut(KEY_1, 1400);
        assert_eq!(
            bench.reports(),
            [Report::Switch(Some("first/usbC".into()), None, false)]
        );
        // Later it is a new press, and the missing monitor is worth telling.
        bench.press_shortcut(KEY_1, 1600);
        assert_eq!(
            bench.reports(),
            [Report::Switch(
                None,
                Some(SwitchError::MonitorNotFound),
                true
            )]
        );
    }

    #[test]
    fn a_shortcut_can_be_retried_right_after_a_failure() {
        let mut bench = Bench::new(Ok(vec![]), Err(SwitchError::SendFailed));
        bench.press_shortcut(KEY_1, 0);
        *bench.link.connected.lock().unwrap() = Ok(vec![&TEST_MODELS[0]]);
        bench.press_shortcut(KEY_1, 100);
        *bench.link.switch.lock().unwrap() = Ok(());
        bench.press_shortcut(KEY_1, 200);
        let target = Some("first/usbC".to_string());
        assert_eq!(
            bench.reports(),
            [
                Report::Switch(None, Some(SwitchError::MonitorNotFound), true),
                Report::Switch(target.clone(), Some(SwitchError::SendFailed), true),
                Report::Switch(target, None, false),
            ]
        );
    }

    #[test]
    fn a_shortcut_goes_to_the_connected_model() {
        let mut bench = Bench::new(Ok(vec![&TEST_MODELS[1]]), Ok(()));
        bench.press_shortcut(KEY_2, 0);
        assert_eq!(bench.sent(), ["second/displayPort"]);
        assert_eq!(
            bench.reports(),
            [Report::Switch(
                Some("second/displayPort".into()),
                None,
                false
            )]
        );
    }

    #[test]
    fn a_shortcut_that_cannot_be_sent_opens_the_panel() {
        let first: &[&'static Model] = &[&TEST_MODELS[0]];
        let both: &[&'static Model] = &[&TEST_MODELS[0], &TEST_MODELS[1]];
        let cases = [
            (Ok(vec![]), None, SwitchError::MonitorNotFound),
            (Ok(both.to_vec()), None, SwitchError::SharedShortcut),
            (
                Err(SwitchError::Unsupported),
                None,
                SwitchError::Unsupported,
            ),
            (
                Ok(first.to_vec()),
                Some("first/usbC".to_string()),
                SwitchError::SendFailed,
            ),
        ];
        for (connected, target, error) in cases {
            let mut bench = Bench::new(connected, Err(SwitchError::SendFailed));
            bench.press_shortcut(KEY_1, 0);
            assert_eq!(bench.reports(), [Report::Switch(target, Some(error), true)]);
        }
    }

    #[test]
    fn a_button_that_cannot_be_sent_reports_in_the_open_panel() {
        let mut bench = Bench::new(Ok(vec![]), Err(SwitchError::MonitorNotFound));
        bench.press_button("first/usbC", 0);
        assert_eq!(
            bench.reports(),
            [Report::Switch(
                Some("first/usbC".into()),
                Some(SwitchError::MonitorNotFound),
                false
            )]
        );
    }

    #[test]
    fn a_shortcut_pressed_while_recording_does_not_switch() {
        let mut bench = Bench::first_connected();
        bench.set_paused(true);
        assert!(bench.registrar.0.borrow().is_empty());
        // A press that was already on its way when the shortcuts were paused.
        bench.press_shortcut(KEY_1, 0);
        assert!(bench.sent().is_empty());
        assert!(bench.reports().is_empty());

        bench.set_paused(false);
        bench.press_shortcut(KEY_1, 100);
        assert_eq!(bench.sent(), ["first/usbC"]);
    }

    #[test]
    fn a_combination_nobody_uses_any_more_is_ignored() {
        let mut bench = Bench::first_connected();
        bench.press_shortcut(KEY_Z, 0);
        assert!(bench.sent().is_empty());
        assert!(bench.reports().is_empty());
    }

    #[test]
    fn resuming_tells_the_windows_only_when_it_was_paused() {
        let mut bench = Bench::first_connected();
        bench.set_paused(false);
        bench.set_paused(true);
        assert!(bench.reports().is_empty());
        bench.set_paused(false);
        let states = bench.states();
        assert_eq!(bench.reports(), [Report::Shortcuts(states)]);
    }

    #[test]
    fn a_new_shortcut_is_saved_and_announced() {
        let mut bench = Bench::first_connected();
        let states = bench.set("first/usbC", Some(KEY_Z)).unwrap();
        assert_eq!(states, bench.states());
        assert_eq!(bench.accelerator("first/usbC").as_deref(), Some(KEY_Z));
        assert_eq!(bench.reports(), [Report::Shortcuts(states)]);
        let saved = Settings::load(&bench.settings_path());
        assert_eq!(saved.shortcuts["first/usbC"].as_deref(), Some(KEY_Z));
    }

    #[test]
    fn saving_keeps_shortcuts_of_models_that_are_not_in_the_table() {
        let mut bench = Bench::first_connected();
        let key = "other/usbC".to_string();
        let shortcuts = &mut bench.worker.settings.shortcuts;
        shortcuts.insert(key.clone(), Some(KEY_Z.into()));
        bench.set("first/usbC", None).unwrap();
        let saved = Settings::load(&bench.settings_path()).shortcuts;
        assert_eq!(saved["first/usbC"], None);
        assert_eq!(saved[&key].as_deref(), Some(KEY_Z));
    }

    #[test]
    fn a_shortcut_that_cannot_be_saved_is_taken_back() {
        let mut bench = Bench::first_connected();
        bench.break_saving();
        let before = bench.states();
        assert_eq!(
            bench.set("first/usbC", Some(KEY_Z)),
            Err(ShortcutError::SaveFailed)
        );
        assert_eq!(bench.states(), before);
        assert!(bench.registrar.0.borrow().contains(KEY_1));
        assert!(!bench.registrar.0.borrow().contains(KEY_Z));
        assert_eq!(bench.reports(), [Report::Shortcuts(before)]);

        // Once saving works again, only the new change is saved.
        std::fs::remove_dir(bench.settings_path()).unwrap();
        bench.set("first/displayPort", None).unwrap();
        let saved = Settings::load(&bench.settings_path()).shortcuts;
        assert_eq!(saved["first/usbC"].as_deref(), Some(KEY_1));
    }

    #[test]
    fn refused_shortcuts_change_nothing() {
        let mut bench = Bench::first_connected();
        assert_eq!(
            bench.set("first/usbC", Some(KEY_2)),
            Err(ShortcutError::Duplicate)
        );
        for unknown in ["nope/usbC", "first/vga", ""] {
            assert_eq!(bench.set(unknown, Some(KEY_Z)), Err(ShortcutError::Invalid));
        }
        assert!(bench.reports().is_empty());
        assert!(!bench.settings_path().exists());
    }

    #[test]
    fn jobs_are_handled_in_order_until_the_queue_closes() {
        let bench = Bench::first_connected();
        let (jobs, queue) = mpsc::channel();
        let pause = |paused| Job::SetPaused {
            paused,
            reply: Box::new(|()| {}),
        };
        let press = |accelerator: &str| Job::ShortcutPressed {
            accelerator: accelerator.into(),
            pressed_at: bench.start,
        };
        for job in [pause(true), press(KEY_1), pause(false), press(KEY_2)] {
            jobs.send(job).unwrap();
        }
        drop(jobs);
        bench.worker.run(queue);
        assert_eq!(*bench.link.sent.lock().unwrap(), ["first/displayPort"]);
    }

    /// The pauses and resumes in the queue.
    fn queued(queue: &Receiver<Job>) -> Vec<bool> {
        let paused = |job| match job {
            Job::SetPaused { paused, reply } => {
                reply(());
                paused
            }
            _ => panic!("not a pause"),
        };
        queue.try_iter().map(paused).collect()
    }

    #[test]
    fn pausing_needs_the_focus_and_says_so_when_it_is_missing() {
        let (sender, queue) = mpsc::channel();
        let jobs = Jobs::new(sender);
        let (answers, answered) = mpsc::channel();
        let set_paused = |paused| {
            let answers = answers.clone();
            jobs.set_paused(paused, Box::new(move |a| answers.send(a).unwrap()));
        };

        // Before the window ever had the focus. The page hears at once that it is not paused.
        set_paused(true);
        assert_eq!(answered.try_recv(), Ok(Err(PauseError::NotFocused)));
        assert!(queued(&queue).is_empty());

        // With the focus, the page hears it only when the worker has done it.
        jobs.settings_focus_changed(true);
        set_paused(true);
        assert!(answered.try_recv().is_err());
        assert_eq!(queued(&queue), [true]);
        assert_eq!(answered.try_recv(), Ok(Ok(())));

        // Losing the focus resumes, and a pause that comes too late does nothing.
        jobs.settings_focus_changed(false);
        set_paused(true);
        assert_eq!(queued(&queue), [false]);
        assert_eq!(answered.try_recv(), Ok(Err(PauseError::NotFocused)));

        // Resuming never needs the focus, and the focus can come back.
        set_paused(false);
        jobs.settings_focus_changed(true);
        set_paused(true);
        assert_eq!(queued(&queue), [false, true]);
    }

    #[test]
    fn a_pause_error_is_sent_as_its_name() {
        let error = serde_json::to_value(PauseError::NotFocused).unwrap();
        assert_eq!(error, "notFocused");
    }

    #[test]
    fn switch_result_has_the_shape_the_windows_expect() {
        let result = SwitchResult {
            target: None,
            error: Some(SwitchError::SharedShortcut),
        };
        assert_eq!(
            serde_json::to_value(result).unwrap(),
            serde_json::json!({ "target": null, "error": "sharedShortcut" })
        );
    }

    #[test]
    fn autostart_is_turned_on_only_once() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let mut settings = Settings::default();
        let mut calls = 0;
        for _ in 0..2 {
            initialize_autostart(&mut settings, &path, || {
                calls += 1;
                true
            });
            settings = Settings::load(&path);
        }
        assert_eq!(calls, 1);
        assert!(settings.autostart_initialized);
    }

    #[test]
    fn autostart_is_turned_on_once_more_after_an_uninstall() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let mut settings = Settings {
            autostart_initialized: true,
            ..Settings::default()
        };
        settings.save(&path).unwrap();
        std::fs::write(dir.path().join(AUTOSTART_REMOVED), "").unwrap();
        let mut calls = 0;
        for _ in 0..2 {
            initialize_autostart(&mut settings, &path, || {
                calls += 1;
                true
            });
            settings = Settings::load(&path);
        }
        assert_eq!(calls, 1);
        assert!(settings.autostart_initialized);
    }

    #[test]
    fn autostart_after_an_uninstall_waits_until_the_settings_can_be_saved() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let initialized = Settings {
            autostart_initialized: true,
            ..Settings::default()
        };
        initialized.save(&path).unwrap();
        std::fs::write(dir.path().join(AUTOSTART_REMOVED), "").unwrap();
        // A folder in place of the temporary file, so saving fails.
        let blocker = dir.path().join("settings.json.tmp");
        std::fs::create_dir(&blocker).unwrap();
        initialize_autostart(&mut Settings::load(&path), &path, || {
            panic!("must not be turned on")
        });

        std::fs::remove_dir(&blocker).unwrap();
        let mut calls = 0;
        initialize_autostart(&mut Settings::load(&path), &path, || {
            calls += 1;
            true
        });
        assert_eq!(calls, 1);
    }

    #[test]
    fn the_uninstaller_knows_the_name_of_the_autostart() {
        let hooks = include_str!("../windows/hooks.nsh");
        assert!(hooks.contains(&format!("!define AUTOSTART_NAME \"{AUTOSTART_NAME}\"")));
    }

    #[test]
    fn autostart_is_tried_again_after_a_failure() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let mut settings = Settings::default();
        initialize_autostart(&mut settings, &path, || false);
        assert!(!settings.autostart_initialized);
        assert!(!Settings::load(&path).autostart_initialized);
    }

    #[test]
    fn autostart_stays_off_when_the_settings_cannot_be_saved() {
        let dir = tempfile::tempdir().unwrap();
        let mut settings = Settings::default();
        // The path is a folder, so saving fails.
        initialize_autostart(&mut settings, dir.path(), || {
            panic!("must not be turned on")
        });
        assert!(!settings.autostart_initialized);
    }
}
