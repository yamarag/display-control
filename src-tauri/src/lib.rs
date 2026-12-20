pub mod monitor;
pub mod panel;
pub mod settings;
pub mod shortcuts;
pub mod switcher;
pub mod worker;

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Instant;

use serde::Deserialize;
use serde::de::DeserializeOwned;
use tauri::ipc::{Invoke, InvokeBody, InvokeError};
use tauri::{AppHandle, Emitter, Manager, State, Window, WindowEvent};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_global_shortcut::GlobalShortcutExt;

use monitor::{MODELS, MonitorInfo, SwitchError, Target, platform_link};
use panel::{PANEL, PanelState, SETTINGS};
use settings::Settings;
use shortcuts::{Registrar, ShortcutState};
use switcher::Switcher;
use worker::{Job, Reporter, SwitchResult, Worker, initialize_autostart};

/// The way to the worker thread. Sending never blocks, so the main thread can do it.
struct Jobs(Sender<Job>);

impl Jobs {
    fn send(&self, job: Job) {
        // It fails only when the app is ending.
        let _ = self.0.send(job);
    }

    fn resume_shortcuts(&self) {
        self.send(Job::SetPaused {
            paused: false,
            reply: Box::new(|()| {}),
        });
    }
}

struct OsShortcuts(AppHandle);

impl Registrar for OsShortcuts {
    fn register(&self, accelerator: &str) -> bool {
        self.0.global_shortcut().register(accelerator).is_ok()
    }

    fn unregister(&self, accelerator: &str) {
        let _ = self.0.global_shortcut().unregister(accelerator);
    }
}

struct AppWindows(AppHandle);

impl Reporter for AppWindows {
    fn switch_result(&self, result: SwitchResult, open_panel: bool) {
        let app = self.0.clone();
        // Both in one go: the panel gets `window-opened` first, then the result to show.
        let _ = self.0.run_on_main_thread(move || {
            if open_panel {
                panel::show(&app);
            }
            let _ = app.emit("switch-result", result);
        });
    }

    fn shortcuts_changed(&self, states: Vec<ShortcutState>) {
        let _ = self.0.emit("shortcuts-changed", states);
    }
}

/// Reads the monitors, which can take a while, so it runs outside the main thread.
#[tauri::command(async)]
fn connected_monitors(switcher: State<Arc<Switcher>>) -> Result<Vec<MonitorInfo>, SwitchError> {
    Ok(MonitorInfo::list(&switcher.connected()?))
}

/// The result comes as a `switch-result` event. Only an input that is not in the table fails here.
#[tauri::command]
fn switch_input(target: &str, jobs: State<Jobs>) -> Result<(), SwitchError> {
    let target = Target::parse(MODELS, target).ok_or(SwitchError::MonitorNotFound)?;
    jobs.send(Job::Switch {
        target,
        pressed_at: Instant::now(),
    });
    Ok(())
}

#[tauri::command]
fn open_settings(app: AppHandle) {
    panel::show_settings(&app);
}

#[tauri::command]
fn hide_panel(app: AppHandle) {
    panel::hide(&app);
}

#[derive(Deserialize)]
struct SetShortcutArgs {
    target: String,
    accelerator: Option<String>,
}

#[derive(Deserialize)]
struct SetPausedArgs {
    paused: bool,
}

fn args<T: DeserializeOwned>(body: &InvokeBody) -> Result<T, InvokeError> {
    match body {
        InvokeBody::Json(json) => T::deserialize(json).map_err(InvokeError::from_error),
        InvokeBody::Raw(_) => Err("expected JSON arguments".into()),
    }
}

/// `get_shortcuts`, `set_shortcut` and `set_shortcuts_paused`. Returns false for other commands.
///
/// They are not `#[tauri::command]`s: those either answer on the main thread, which must not wait
/// for the worker, or start on a thread pool, where two calls can overtake each other. Here they
/// get their place in the queue on the main thread, and the worker answers.
fn queue_shortcut_command(invoke: &Invoke) -> bool {
    let webview = invoke.message.webview_ref();
    let resolver = invoke.resolver.clone();
    let body = invoke.message.payload();
    let job = match invoke.message.command() {
        "get_shortcuts" => Ok(Job::GetShortcuts {
            reply: Box::new(|states| resolver.resolve(states)),
        }),
        "set_shortcut" => args(body).map(|args: SetShortcutArgs| Job::SetShortcut {
            target: args.target,
            accelerator: args.accelerator,
            reply: Box::new(|result| resolver.respond(result.map_err(InvokeError::from))),
        }),
        "set_shortcuts_paused" => args(body).map(|args: SetPausedArgs| Job::SetPaused {
            // Losing the focus resumes the shortcuts. When that came first, this call is late and
            // would leave them paused.
            paused: args.paused && settings_focused(webview.app_handle()),
            reply: Box::new(|()| resolver.resolve(())),
        }),
        _ => return false,
    };
    match job {
        Ok(job) => webview.state::<Jobs>().send(job),
        Err(error) => invoke.resolver.clone().invoke_error(error),
    }
    true
}

fn settings_focused(app: &AppHandle) -> bool {
    app.get_webview_window(SETTINGS)
        .is_some_and(|window| window.is_focused().unwrap_or(false))
}

fn on_window_event(window: &Window, event: &WindowEvent) {
    let app = window.app_handle();
    let closing = match event {
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            true
        }
        WindowEvent::Focused(false) => false,
        _ => return,
    };
    match window.label() {
        PANEL => panel::hide(app),
        SETTINGS => {
            if closing {
                let _ = window.hide();
            }
            app.state::<Jobs>().resume_shortcuts();
        }
        _ => {}
    }
}

fn start_worker(app: &AppHandle, queue: Receiver<Job>) -> tauri::Result<()> {
    let app = app.clone();
    let path = app.path().app_config_dir()?.join("settings.json");
    let work = move || {
        let mut settings = Settings::load(&path);
        if !cfg!(debug_assertions) && !tauri::is_dev() {
            initialize_autostart(&mut settings, &path, || app.autolaunch().enable().is_ok());
        }
        let switcher = app.state::<Arc<Switcher>>().inner().clone();
        let registrar = OsShortcuts(app.clone());
        let windows = AppWindows(app.clone());
        Worker::new(MODELS, switcher, registrar, settings, path, windows).run(queue);
    };
    std::thread::Builder::new()
        .name("worker".into())
        .spawn(work)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let (jobs, queue) = mpsc::channel();
    let shortcut_jobs = Jobs(jobs.clone());
    let other_commands: Box<dyn Fn(Invoke) -> bool + Send + Sync> =
        Box::new(tauri::generate_handler![
            connected_monitors,
            switch_input,
            open_settings,
            hide_panel
        ]);
    tauri::Builder::default()
        // It must be the first plugin. Its callback does not run on the main thread.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || panel::show(&handle));
        }))
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .app_name("display-control")
                .build(),
        )
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(move |_, shortcut, event| {
                    if event.state == tauri_plugin_global_shortcut::ShortcutState::Pressed {
                        shortcut_jobs.send(Job::ShortcutPressed {
                            accelerator: shortcut.into_string(),
                            pressed_at: Instant::now(),
                        });
                    }
                })
                .build(),
        )
        .manage(Jobs(jobs))
        .manage(Arc::new(Switcher::new(platform_link())))
        .manage(PanelState::default())
        .invoke_handler(move |invoke| queue_shortcut_command(&invoke) || other_commands(invoke))
        .on_window_event(on_window_event)
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            panel::create_tray(app.handle())?;
            start_worker(app.handle(), queue)?;
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|_app, _event| {
            // On the Mac, opening the app again does not start a second one but sends this.
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = _event {
                panel::show(_app);
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_have_the_shape_the_windows_send() {
        let body = |json| InvokeBody::Json(json);
        let set: SetShortcutArgs = args(&body(serde_json::json!({
            "target": "45gx950a/usbC",
            "accelerator": "Control+Alt+Digit1",
        })))
        .unwrap();
        assert_eq!(set.target, "45gx950a/usbC");
        assert_eq!(set.accelerator.as_deref(), Some("Control+Alt+Digit1"));

        let cleared = serde_json::json!({ "target": "45gx950a/usbC", "accelerator": null });
        let cleared: SetShortcutArgs = args(&body(cleared)).unwrap();
        assert_eq!(cleared.accelerator, None);

        let paused: SetPausedArgs = args(&body(serde_json::json!({ "paused": true }))).unwrap();
        assert!(paused.paused);
    }

    #[test]
    fn wrong_arguments_are_an_error() {
        assert!(args::<SetPausedArgs>(&InvokeBody::Json(serde_json::json!({}))).is_err());
        assert!(args::<SetPausedArgs>(&InvokeBody::Raw(vec![1])).is_err());
    }
}
