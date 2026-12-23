//! Looks for new versions on GitHub Releases and installs one when the owner asks for it.
//!
//! Nothing is installed without being asked. The state lives here, so the panel and the settings
//! window always show the same.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

/// Just after the login the network is often not there yet.
const FIRST_CHECK: Duration = Duration::from_secs(30);
/// How often to see whether a check is due, and so also the wait after a failed one.
const RETRY: Duration = Duration::from_secs(60 * 60);
const CHECK_EVERY: Duration = Duration::from_secs(24 * 60 * 60);

/// Whether the releases have updates for this system. There is no Windows release yet, so a check
/// there could only fail.
const DELIVERED: bool = !cfg!(target_os = "windows");

const CHECK_TIMEOUT: Duration = Duration::from_secs(30);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(10 * 60);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    Idle,
    /// Only for a check the owner asked for.
    Checking,
    Installing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum UpdateProblem {
    CheckFailed,
    InstallFailed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateState {
    pub current_version: String,
    /// False where no updates are released. Then there is never a check.
    pub delivered: bool,
    pub new_version: Option<String>,
    /// The owner chose "later". It lasts until the next start.
    pub dismissed: bool,
    pub phase: Phase,
    pub problem: Option<UpdateProblem>,
}

/// What a check found: the new version and what it takes to install it, or `None` when this one is
/// the latest.
type Found<U> = Result<Option<(String, U)>, ()>;

#[derive(Debug, PartialEq, Eq)]
pub enum Install<U> {
    Found(U),
    /// The last install failed, perhaps because the version was withdrawn or replaced. Look again,
    /// and pass the answer to [`UpdateBook::found_again`].
    FindAgain,
}

/// What is known about updates. `U` is what it takes to install one.
pub struct UpdateBook<U: Clone> {
    state: UpdateState,
    update: Option<U>,
}

impl<U: Clone> UpdateBook<U> {
    pub fn new(current_version: String, delivered: bool) -> Self {
        Self {
            state: UpdateState {
                current_version,
                delivered,
                new_version: None,
                dismissed: false,
                phase: Phase::Idle,
                problem: None,
            },
            update: None,
        }
    }

    pub fn state(&self) -> UpdateState {
        self.state.clone()
    }

    /// Returns false when there must be no check now. One the owner did not ask for stays silent.
    pub fn begin_check(&mut self, by_owner: bool) -> bool {
        if !self.state.delivered {
            return false;
        }
        match self.state.phase {
            Phase::Installing => return false,
            Phase::Checking if by_owner => return false,
            _ => {}
        }
        if by_owner {
            self.state.phase = Phase::Checking;
            self.state.problem = None;
        }
        true
    }

    pub fn finish_check(&mut self, by_owner: bool, found: Found<U>) {
        // The owner can start the install while a check is still on its way.
        if self.state.phase == Phase::Installing {
            return;
        }
        if by_owner {
            self.state.phase = Phase::Idle;
        }
        match found {
            Ok(found) => self.set_found(found),
            Err(()) if by_owner => self.state.problem = Some(UpdateProblem::CheckFailed),
            Err(()) => {}
        }
    }

    fn set_found(&mut self, found: Option<(String, U)>) {
        let (version, update) = found.unzip();
        self.state.new_version = version;
        self.update = update;
    }

    pub fn dismiss(&mut self) {
        self.state.dismissed = true;
    }

    /// Returns what to install, or `None` when there is nothing or it has already started.
    pub fn begin_install(&mut self) -> Option<Install<U>> {
        if self.state.phase == Phase::Installing {
            return None;
        }
        let update = self.update.clone()?;
        self.state.phase = Phase::Installing;
        Some(match self.state.problem.take() {
            Some(UpdateProblem::InstallFailed) => Install::FindAgain,
            _ => Install::Found(update),
        })
    }

    /// Returns what to install. Without an answer the install has failed: what was found before is
    /// not used again.
    pub fn found_again(&mut self, found: Found<U>) -> Option<U> {
        match found {
            Ok(found) => {
                self.set_found(found);
                if self.update.is_none() {
                    self.state.phase = Phase::Idle;
                }
                self.update.clone()
            }
            Err(()) => {
                self.install_failed();
                None
            }
        }
    }

    pub fn install_failed(&mut self) {
        self.state.phase = Phase::Idle;
        self.state.problem = Some(UpdateProblem::InstallFailed);
    }
}

/// Goes by the wall clock, which also counts the time the computer sleeps.
pub fn is_due(last_success: Option<SystemTime>, now: SystemTime) -> bool {
    // It is an error when the clock was set back. Checking once more does no harm.
    last_success.is_none_or(|last| {
        now.duration_since(last)
            .map_or(true, |passed| passed >= CHECK_EVERY)
    })
}

pub struct Updates(Mutex<UpdateBook<Update>>);

impl Updates {
    pub fn new(current_version: String) -> Self {
        Self(Mutex::new(UpdateBook::new(current_version, DELIVERED)))
    }

    /// Held only for a moment, never during a check or an install.
    fn book(&self) -> MutexGuard<'_, UpdateBook<Update>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Changes the state and tells the windows.
fn change<T>(app: &AppHandle, change: impl FnOnce(&mut UpdateBook<Update>) -> T) -> T {
    let (result, state) = {
        let updates = app.state::<Updates>();
        let mut book = updates.book();
        (change(&mut book), book.state())
    };
    let _ = app.emit("update-changed", state);
    result
}

/// Checks from time to time as long as the app runs.
pub fn start(app: &AppHandle) -> std::io::Result<()> {
    if !DELIVERED {
        return Ok(());
    }
    let app = app.clone();
    let work = move || {
        let mut last_success = None;
        std::thread::sleep(FIRST_CHECK);
        loop {
            if is_due(last_success, SystemTime::now())
                && tauri::async_runtime::block_on(check(&app, false))
            {
                last_success = Some(SystemTime::now());
            }
            std::thread::sleep(RETRY);
        }
    };
    std::thread::Builder::new()
        .name("updates".into())
        .spawn(work)?;
    Ok(())
}

/// Returns whether the check succeeded.
async fn check(app: &AppHandle, by_owner: bool) -> bool {
    if !change(app, |book| book.begin_check(by_owner)) {
        return false;
    }
    let found = find(app).await;
    let succeeded = found.is_ok();
    change(app, |book| book.finish_check(by_owner, found));
    succeeded
}

async fn find(app: &AppHandle) -> Found<Update> {
    let answer = match app.updater_builder().timeout(CHECK_TIMEOUT).build() {
        Ok(updater) => updater.check().await,
        Err(error) => Err(error),
    };
    match answer {
        Ok(update) => Ok(update.map(|update| (update.version.clone(), update))),
        Err(error) => {
            eprintln!("could not check for updates: {error}");
            Err(())
        }
    }
}

#[tauri::command(async)]
pub fn get_update_state(updates: tauri::State<Updates>) -> UpdateState {
    updates.book().state()
}

#[tauri::command]
pub async fn check_for_update(app: AppHandle) {
    check(&app, true).await;
}

/// Restarts the app when it worked.
#[tauri::command]
pub async fn install_update(app: AppHandle) {
    let update = match change(&app, UpdateBook::begin_install) {
        Some(Install::Found(update)) => Some(update),
        Some(Install::FindAgain) => {
            let found = find(&app).await;
            change(&app, |book| book.found_again(found))
        }
        None => None,
    };
    let Some(mut update) = update else {
        return;
    };
    update.timeout = Some(DOWNLOAD_TIMEOUT);
    // It checks the signature before it touches the installed app.
    match update.download_and_install(|_, _| {}, || {}).await {
        Ok(()) => app.request_restart(),
        Err(error) => {
            eprintln!("could not install the update: {error}");
            change(&app, UpdateBook::install_failed);
        }
    }
}

#[tauri::command(async)]
pub fn dismiss_update(app: AppHandle) {
    change(&app, UpdateBook::dismiss);
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: Duration = Duration::from_secs(60 * 60);

    fn book() -> UpdateBook<u8> {
        UpdateBook::new("0.1.0".into(), true)
    }

    fn found(version: &str) -> Result<Option<(String, u8)>, ()> {
        Ok(Some((version.into(), 1)))
    }

    /// A book in which a check found 0.2.0.
    fn book_with_update() -> UpdateBook<u8> {
        let mut book = book();
        assert!(book.begin_check(false));
        book.finish_check(false, found("0.2.0"));
        book
    }

    #[test]
    fn a_new_version_is_offered_until_dismissed() {
        let mut book = book_with_update();
        assert_eq!(book.state().new_version.as_deref(), Some("0.2.0"));
        assert!(!book.state().dismissed);

        book.dismiss();
        assert!(book.state().dismissed);

        // "Later" lasts until the next start, even for a version that came out since.
        assert!(book.begin_check(false));
        book.finish_check(false, found("0.3.0"));
        assert_eq!(book.state().new_version.as_deref(), Some("0.3.0"));
        assert!(book.state().dismissed);
    }

    #[test]
    fn never_checks_where_no_updates_are_delivered() {
        let mut book = UpdateBook::<u8>::new("0.1.0".into(), false);
        assert!(!book.begin_check(false));
        assert!(!book.begin_check(true));
        let state = book.state();
        assert!(!state.delivered);
        assert_eq!(state.phase, Phase::Idle);
        assert_eq!(state.problem, None);
    }

    #[test]
    fn a_silent_check_shows_neither_progress_nor_failure() {
        let mut book = book();
        assert!(book.begin_check(false));
        assert_eq!(book.state().phase, Phase::Idle);
        book.finish_check(false, Err(()));
        assert_eq!(book.state().phase, Phase::Idle);
        assert_eq!(book.state().problem, None);
    }

    #[test]
    fn a_silent_check_leaves_the_owners_check_alone() {
        let mut book = book();
        assert!(book.begin_check(true));
        assert!(book.begin_check(false));
        book.finish_check(false, Ok(None));
        assert_eq!(book.state().phase, Phase::Checking);
        book.finish_check(true, Err(()));
        assert_eq!(book.state().problem, Some(UpdateProblem::CheckFailed));
    }

    #[test]
    fn the_owners_check_shows_progress_and_failure() {
        let mut book = book();
        assert!(book.begin_check(true));
        assert_eq!(book.state().phase, Phase::Checking);
        assert!(!book.begin_check(true), "one at a time");
        book.finish_check(true, Err(()));
        assert_eq!(book.state().phase, Phase::Idle);
        assert_eq!(book.state().problem, Some(UpdateProblem::CheckFailed));

        assert!(book.begin_check(true));
        assert_eq!(book.state().problem, None);
    }

    #[test]
    fn a_failed_check_keeps_the_version_found_before() {
        let mut book = book_with_update();
        assert!(book.begin_check(false));
        book.finish_check(false, Err(()));
        assert_eq!(book.state().new_version.as_deref(), Some("0.2.0"));
    }

    #[test]
    fn a_version_that_was_withdrawn_is_no_longer_offered() {
        let mut book = book_with_update();
        assert!(book.begin_check(false));
        book.finish_check(false, Ok(None));
        assert_eq!(book.state().new_version, None);
        assert_eq!(book.begin_install(), None);
    }

    #[test]
    fn installs_only_once() {
        assert_eq!(book().begin_install(), None);

        let mut book = book_with_update();
        assert_eq!(book.begin_install(), Some(Install::Found(1)));
        assert_eq!(book.state().phase, Phase::Installing);
        assert_eq!(book.begin_install(), None);
    }

    #[test]
    fn a_check_that_ends_during_the_install_changes_nothing() {
        let mut book = book_with_update();
        assert!(book.begin_check(true));
        assert_eq!(book.begin_install(), Some(Install::Found(1)));
        let installing = book.state();
        book.finish_check(true, Ok(None));
        assert_eq!(book.state(), installing);
        assert!(!book.begin_check(true));
        assert!(!book.begin_check(false));
    }

    /// A book in which installing 0.2.0 failed and the owner chose to try again.
    fn book_trying_again() -> UpdateBook<u8> {
        let mut book = book_with_update();
        book.begin_install();
        book.install_failed();
        let state = book.state();
        assert_eq!(state.phase, Phase::Idle);
        assert_eq!(state.problem, Some(UpdateProblem::InstallFailed));
        assert_eq!(state.new_version.as_deref(), Some("0.2.0"));

        assert_eq!(book.begin_install(), Some(Install::FindAgain));
        assert_eq!(book.state().phase, Phase::Installing);
        assert_eq!(book.state().problem, None);
        book
    }

    #[test]
    fn trying_again_installs_what_is_offered_now() {
        let mut book = book_trying_again();
        assert_eq!(book.found_again(Ok(Some(("0.3.0".into(), 2)))), Some(2));
        assert_eq!(book.state().phase, Phase::Installing);
        assert_eq!(book.state().new_version.as_deref(), Some("0.3.0"));
    }

    #[test]
    fn trying_again_offers_nothing_when_the_version_was_withdrawn() {
        let mut book = book_trying_again();
        assert_eq!(book.found_again(Ok(None)), None);
        assert_eq!(book.state(), self::book().state());
        assert_eq!(book.begin_install(), None);
    }

    #[test]
    fn trying_again_never_falls_back_to_the_old_find() {
        let mut book = book_trying_again();
        assert_eq!(book.found_again(Err(())), None);
        let state = book.state();
        assert_eq!(state.phase, Phase::Idle);
        assert_eq!(state.problem, Some(UpdateProblem::InstallFailed));
        assert_eq!(state.new_version.as_deref(), Some("0.2.0"));
        assert_eq!(book.begin_install(), Some(Install::FindAgain));
    }

    #[test]
    fn checks_once_a_day() {
        let now = SystemTime::UNIX_EPOCH + 1000 * HOUR;
        assert!(is_due(None, now));
        assert!(!is_due(Some(now - 23 * HOUR), now));
        assert!(is_due(Some(now - 24 * HOUR), now));
        assert!(is_due(Some(now + HOUR), now), "the clock was set back");
    }

    #[test]
    fn the_state_has_the_shape_the_windows_expect() {
        assert_eq!(
            serde_json::to_value(book().state()).unwrap(),
            serde_json::json!({
                "currentVersion": "0.1.0",
                "delivered": true,
                "newVersion": null,
                "dismissed": false,
                "phase": "idle",
                "problem": null,
            })
        );
        let mut book = book_with_update();
        book.begin_install();
        book.install_failed();
        assert_eq!(
            serde_json::to_value(book.state()).unwrap()["problem"],
            "installFailed"
        );
    }
}
