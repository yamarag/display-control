//! The tray icon, and opening, closing and placing the panel. Runs on the main thread only.

use std::ops::RangeInclusive;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{
    AppHandle, Emitter, LogicalPosition, Manager, PhysicalPosition, PhysicalSize, Position,
    WebviewWindow,
};

pub const PANEL: &str = "panel";
pub const SETTINGS: &str = "settings";
const TRAY: &str = "tray";
const QUIT: &str = "quit";

/// Pressing the icon while the panel is open first takes the focus away and hides it, so a press
/// this soon after hiding means "close".
const REOPEN_DELAY: Duration = Duration::from_millis(200);

/// Physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

/// Physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub width: i32,
    pub height: i32,
}

/// Physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    fn center(self) -> (i32, i32) {
        (self.x + self.width / 2, self.y + self.height / 2)
    }

    fn contains(self, (x, y): (i32, i32)) -> bool {
        (self.x..self.x + self.width).contains(&x) && (self.y..self.y + self.height).contains(&y)
    }
}

impl From<tauri::Rect> for Rect {
    fn from(rect: tauri::Rect) -> Self {
        // The icon is already measured in physical pixels, so the scale is not used.
        let position = rect.position.to_physical::<i32>(1.0);
        let size = rect.size.to_physical::<i32>(1.0);
        Rect {
            x: position.x,
            y: position.y,
            width: size.width,
            height: size.height,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Screen {
    bounds: Rect,
    /// `bounds` without the menu bar, the Dock or the taskbar.
    work_area: Rect,
    scale: f64,
}

impl From<&tauri::Monitor> for Screen {
    fn from(monitor: &tauri::Monitor) -> Self {
        let rect = |position: PhysicalPosition<i32>, size: PhysicalSize<u32>| Rect {
            x: position.x,
            y: position.y,
            width: size.width as i32,
            height: size.height as i32,
        };
        let work_area = monitor.work_area();
        Screen {
            bounds: rect(*monitor.position(), *monitor.size()),
            work_area: rect(work_area.position, work_area.size),
            scale: monitor.scale_factor(),
        }
    }
}

/// Centered on the icon, below it when it is at the top of the screen (menu bar) and above it when
/// it is at the bottom (taskbar), and always inside the screen.
pub fn panel_position(icon: Rect, panel: Size, screen: Rect) -> Point {
    let (icon_x, icon_y) = icon.center();
    let x = icon_x - panel.width / 2;
    let y = if icon_y < screen.center().1 {
        icon.y + icon.height
    } else {
        icon.y - panel.height
    };
    let last_x = screen.x + (screen.width - panel.width).max(0);
    let last_y = screen.y + (screen.height - panel.height).max(0);
    Point {
        x: x.clamp(screen.x, last_x),
        y: y.clamp(screen.y, last_y),
    }
}

/// `since_hidden` is the time since the panel was last hidden.
pub fn should_open(visible: bool, since_hidden: Option<Duration>) -> bool {
    !visible && since_hidden.is_none_or(|time| time > REOPEN_DELAY)
}

/// The screen the icon is on.
///
/// An icon in the Mac's menu bar is at the top of its screen, or above it while a full-screen app
/// hides the menu bar, so the screen whose top is nearest wins. Each screen's pixels are counted
/// with its own scale there, so the pixels of two screens can overlap. If the
/// icon would not be as high as a menu bar with a screen's scale, it is on another one.
fn screen_of(icon: Rect, screens: &[Screen], in_menu_bar: bool) -> Option<Screen> {
    /// Points. The height depends on the Mac and the macOS version.
    const MENU_BAR_HEIGHT: RangeInclusive<f64> = 20.0..=42.0;
    let (x, y) = icon.center();
    if !in_menu_bar {
        let mut screens = screens.iter();
        return screens
            .find(|screen| screen.bounds.contains((x, y)))
            .copied();
    }
    screens
        .iter()
        .filter(|Screen { bounds, .. }| (bounds.x..bounds.x + bounds.width).contains(&x))
        .min_by_key(|Screen { bounds, scale, .. }| {
            let height = f64::from(icon.height) / scale;
            let wrong_scale = !MENU_BAR_HEIGHT.contains(&height);
            (wrong_scale, icon.y.abs_diff(bounds.y))
        })
        .copied()
}

/// Only the main thread uses it, and never while it calls anything else.
#[derive(Default)]
pub struct PanelState(Mutex<Memory>);

#[derive(Default)]
struct Memory {
    hidden_at: Option<Instant>,
    /// What the mouse button that is down on the icon does when it is released. Decided when it
    /// goes down, so that a slow click on the icon still closes the panel.
    opens_on_release: Option<bool>,
    /// Where the icon was when the panel was last opened.
    icon: Option<Rect>,
}

impl Memory {
    /// Whether a click on the icon opens (`true`) or closes the panel, or `None` while the button
    /// is still down.
    fn click(&mut self, button: MouseButtonState, visible: bool, now: Instant) -> Option<bool> {
        let since_hidden = self.hidden_at.map(|at| now.saturating_duration_since(at));
        let opens_now = should_open(visible, since_hidden);
        match button {
            MouseButtonState::Down => {
                self.opens_on_release = Some(opens_now);
                None
            }
            MouseButtonState::Up => Some(self.opens_on_release.take().unwrap_or(opens_now)),
        }
    }
}

impl PanelState {
    fn memory(&self) -> MutexGuard<'_, Memory> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub fn create_tray(app: &AppHandle) -> tauri::Result<()> {
    // The Mac recolors a black icon to fit the menu bar. Windows does not, so there the icon has a
    // color that can be seen on a dark and on a light taskbar.
    let icon = if cfg!(target_os = "windows") {
        tauri::include_image!("icons/tray-windows.png")
    } else {
        tauri::include_image!("icons/tray.png")
    };
    let quit = MenuItem::with_id(app, QUIT, "終了", true, None::<&str>)?;
    TrayIconBuilder::with_id(TRAY)
        .icon_templated(icon)
        .tooltip("ディスプレイ切り替え")
        .menu(&Menu::with_items(app, &[&quit])?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| {
            if event.id() == QUIT {
                app.exit(0);
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state,
                rect,
                ..
            } = event
            {
                icon_clicked(tray.app_handle(), button_state, rect.into());
            }
        })
        .build(app)?;
    Ok(())
}

fn icon_clicked(app: &AppHandle, button: MouseButtonState, icon: Rect) {
    let Some(panel) = app.get_webview_window(PANEL) else {
        return;
    };
    let visible = panel.is_visible().unwrap_or(false);
    let state = app.state::<PanelState>();
    let opens = state.memory().click(button, visible, Instant::now());
    match opens {
        Some(true) => show_at(app, Some(icon)),
        Some(false) => close(app),
        None => {}
    }
}

/// Opens the panel at the icon, or brings it to the front when it is open.
pub fn show(app: &AppHandle) {
    let tray = app.tray_by_id(TRAY);
    let icon = tray.and_then(|tray| tray.rect().ok().flatten());
    show_at(app, icon.map(Rect::from));
}

fn show_at(app: &AppHandle, icon: Option<Rect>) {
    if let Some(panel) = app.get_webview_window(PANEL) {
        app.state::<PanelState>().memory().icon = icon;
        // If the place cannot be found out, the panel opens where it was.
        if let Some(position) = icon.and_then(|icon| position_at(&panel, icon)) {
            let _ = panel.set_position(position);
        }
        open_window(&panel);
    }
}

/// Keeps the panel at the icon when its content changes its size. A panel above a taskbar would
/// otherwise grow over it. The Mac's panel hangs from the menu bar and grows down, so it can stay.
pub fn resized(app: &AppHandle) {
    let icon = app.state::<PanelState>().memory().icon;
    if !cfg!(target_os = "macos")
        && let Some(panel) = app.get_webview_window(PANEL)
        && let Some(position) = icon.and_then(|icon| position_at(&panel, icon))
    {
        let _ = panel.set_position(position);
    }
}

/// Windows draws a white edge around a window with a shadow, and gives the settings window a title
/// bar in the color of the system. Both would stand out against the black windows.
#[cfg(target_os = "windows")]
pub fn blacken_windows(app: &AppHandle) -> tauri::Result<()> {
    if let Some(panel) = app.get_webview_window(PANEL) {
        panel.set_shadow(false)?;
    }
    if let Some(settings) = app.get_webview_window(SETTINGS) {
        settings.set_theme(Some(tauri::Theme::Dark))?;
    }
    Ok(())
}

fn position_at(panel: &WebviewWindow, icon: Rect) -> Option<Position> {
    let monitors = panel.available_monitors().ok()?;
    let screens: Vec<_> = monitors.iter().map(Screen::from).collect();
    let screen = screen_of(icon, &screens, cfg!(target_os = "macos"))?;
    let size = panel.outer_size().ok()?;
    // The size is counted with the scale of the screen the panel was on last.
    let resize = screen.scale / panel.scale_factor().ok()?;
    let size = Size {
        width: (f64::from(size.width) * resize).round() as i32,
        height: (f64::from(size.height) * resize).round() as i32,
    };
    let Point { x, y } = panel_position(icon, size, screen.work_area);
    // The Mac would convert physical pixels with the scale of the screen the panel was on last.
    Some(if cfg!(target_os = "macos") {
        let (x, y) = (f64::from(x) / screen.scale, f64::from(y) / screen.scale);
        LogicalPosition::new(x, y).into()
    } else {
        PhysicalPosition::new(x, y).into()
    })
}

/// For when the user closes the panel without choosing another app.
pub fn close(app: &AppHandle) {
    hide(app);
    give_back_focus(app);
}

/// Lets the user go on typing in the app they used before. On the Mac an app stays in front after
/// its last window is hidden, so the app itself has to be hidden too. Elsewhere the system does it.
pub fn give_back_focus(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    {
        let mut windows = app.webview_windows().into_values();
        if !windows.any(|window| window.is_visible().unwrap_or(false))
            && let Err(error) = app.hide()
        {
            eprintln!("could not give back the focus: {error}");
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = app;
}

/// Hides only the window: the focus is already somewhere else, or `close` gives it back.
pub fn hide(app: &AppHandle) {
    if let Some(panel) = app.get_webview_window(PANEL)
        && panel.is_visible().unwrap_or(false)
        && panel.hide().is_ok()
    {
        app.state::<PanelState>().memory().hidden_at = Some(Instant::now());
    }
}

pub fn show_settings(app: &AppHandle) {
    if let Some(settings) = app.get_webview_window(SETTINGS) {
        let _ = settings.unminimize();
        open_window(&settings);
    }
}

/// Shows the window in front and tells it to look for the connected monitors again.
fn open_window(window: &WebviewWindow) {
    // `give_back_focus` hid the app, and a window of a hidden app does not get the focus.
    #[cfg(target_os = "macos")]
    if let Err(error) = window.app_handle().show() {
        eprintln!("could not show the app: {error}");
    }
    let shown = window
        .show()
        .and_then(|()| window.set_focus())
        .and_then(|()| window.emit_to(window.label(), "window-opened", ()));
    if let Err(error) = shown {
        eprintln!("could not open the {} window: {error}", window.label());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PANEL_SIZE: Size = Size {
        width: 320,
        height: 280,
    };
    const SCREEN: Rect = rect(0, 0, 1920, 1080);

    const fn rect(x: i32, y: i32, width: i32, height: i32) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn opens_below_an_icon_in_the_menu_bar() {
        let position = panel_position(rect(1000, 0, 40, 24), PANEL_SIZE, SCREEN);
        assert_eq!(position, Point { x: 860, y: 24 });
    }

    #[test]
    fn opens_above_an_icon_in_the_taskbar() {
        let position = panel_position(rect(1000, 1040, 40, 40), PANEL_SIZE, SCREEN);
        assert_eq!(position, Point { x: 860, y: 760 });
    }

    #[test]
    fn stays_inside_the_screen_at_the_edges() {
        let right = panel_position(rect(1890, 0, 30, 24), PANEL_SIZE, SCREEN);
        assert_eq!(right, Point { x: 1600, y: 24 });
        let left = panel_position(rect(0, 0, 30, 24), PANEL_SIZE, SCREEN);
        assert_eq!(left, Point { x: 0, y: 24 });
        // The icon is centered in the taskbar, which is outside the work area passed here.
        let work_area = rect(0, 0, 1920, 1030);
        let bottom = panel_position(rect(1000, 1040, 40, 30), PANEL_SIZE, work_area);
        assert_eq!(bottom, Point { x: 860, y: 750 });
    }

    #[test]
    fn stays_inside_a_second_screen_away_from_the_origin() {
        let right_of_main = rect(1920, -200, 2560, 1440);
        let position = panel_position(rect(4450, -200, 30, 24), PANEL_SIZE, right_of_main);
        assert_eq!(position, Point { x: 4160, y: -176 });

        let left_of_main = rect(-2560, 300, 2560, 1440);
        let position = panel_position(rect(-2560, 1700, 40, 40), PANEL_SIZE, left_of_main);
        assert_eq!(position, Point { x: -2560, y: 1420 });
    }

    #[test]
    fn a_panel_larger_than_the_screen_starts_at_its_corner() {
        let small = rect(100, 100, 200, 200);
        let position = panel_position(rect(150, 100, 20, 20), PANEL_SIZE, small);
        assert_eq!(position, Point { x: 100, y: 100 });
    }

    #[test]
    fn opens_when_closed_and_closes_when_open() {
        assert!(should_open(false, None));
        assert!(should_open(false, Some(Duration::from_secs(5))));
        assert!(!should_open(true, None));
        assert!(!should_open(true, Some(Duration::from_secs(5))));
    }

    #[test]
    fn does_not_reopen_right_after_hiding() {
        assert!(!should_open(false, Some(Duration::ZERO)));
        assert!(!should_open(false, Some(Duration::from_millis(200))));
        assert!(should_open(false, Some(Duration::from_millis(201))));
    }

    #[test]
    fn a_slow_click_on_the_icon_closes_the_panel() {
        let start = Instant::now();
        let after = |ms| start + Duration::from_millis(ms);
        // Pressing the icon takes the focus away, which hides the panel before the click arrives.
        let mut memory = Memory {
            hidden_at: Some(start),
            ..Memory::default()
        };
        assert_eq!(memory.click(MouseButtonState::Down, false, after(5)), None);
        let released = memory.click(MouseButtonState::Up, false, after(900));
        assert_eq!(released, Some(false));
        // The next click opens it again.
        memory.click(MouseButtonState::Down, false, after(1500));
        let released = memory.click(MouseButtonState::Up, false, after(1600));
        assert_eq!(released, Some(true));
    }

    #[test]
    fn a_release_without_a_press_is_decided_on_the_spot() {
        let mut memory = Memory::default();
        let now = Instant::now();
        assert_eq!(memory.click(MouseButtonState::Up, false, now), Some(true));
        assert_eq!(memory.click(MouseButtonState::Up, true, now), Some(false));
    }

    #[test]
    fn finds_the_screen_of_the_icon() {
        let main = Screen {
            bounds: SCREEN,
            work_area: rect(0, 24, 1920, 1056),
            scale: 1.0,
        };
        let second = Screen {
            bounds: rect(-2560, 300, 2560, 1440),
            work_area: rect(-2560, 324, 2560, 1416),
            scale: 1.0,
        };
        let screens = [main, second];
        assert_eq!(screen_of(rect(1800, 0, 30, 24), &screens, true), Some(main));
        assert_eq!(
            screen_of(rect(-100, 300, 30, 24), &screens, true),
            Some(second)
        );
        assert_eq!(screen_of(rect(5000, 0, 30, 24), &screens, true), None);
    }

    #[test]
    fn a_hidden_menu_bar_belongs_to_the_screen_below_it() {
        // Over a full-screen app the icon waits above the screen, here inside the one on top.
        let lower = Screen {
            bounds: rect(0, 0, 4096, 2560),
            work_area: rect(0, 0, 4096, 2560),
            scale: 2.0,
        };
        let upper = Screen {
            bounds: rect(-852, -2538, 6016, 2538),
            work_area: rect(-852, -2538, 6016, 2538),
            scale: 2.0,
        };
        let screens = [lower, upper];
        assert_eq!(
            screen_of(rect(2300, -62, 68, 60), &screens, true),
            Some(lower)
        );
        assert_eq!(
            screen_of(rect(2300, -2600, 68, 60), &screens, true),
            Some(upper)
        );
    }

    #[test]
    fn a_taskbar_icon_belongs_to_the_screen_around_it() {
        let screen = |bounds| Screen {
            bounds,
            work_area: bounds,
            scale: 1.0,
        };
        let upper = screen(rect(0, -1080, 1920, 1080));
        let lower = screen(SCREEN);
        let screens = [lower, upper];
        assert_eq!(
            screen_of(rect(1800, -40, 30, 40), &screens, false),
            Some(upper)
        );
        assert_eq!(
            screen_of(rect(1800, 1040, 30, 40), &screens, false),
            Some(lower)
        );
    }

    #[test]
    fn overlapping_screens_are_told_apart_by_the_scale() {
        // A 1440 point wide Retina screen, and a normal one to its right that starts at 1440.
        let retina = Screen {
            bounds: rect(0, 0, 2880, 1800),
            work_area: rect(0, 48, 2880, 1752),
            scale: 2.0,
        };
        let normal = Screen {
            bounds: rect(1440, 0, 2560, 1440),
            work_area: rect(1440, 24, 2560, 1416),
            scale: 1.0,
        };
        let screens = [retina, normal];
        assert_eq!(
            screen_of(rect(2400, 0, 60, 48), &screens, true),
            Some(retina)
        );
        assert_eq!(
            screen_of(rect(2400, 0, 30, 24), &screens, true),
            Some(normal)
        );
    }

    #[test]
    fn overlapping_full_screen_spaces_are_told_apart_by_the_scale() {
        // A Retina screen and a normal one to its right, with the menu bars hidden or just shown.
        let full = |bounds, scale| Screen {
            bounds,
            work_area: bounds,
            scale,
        };
        let retina = full(rect(0, 0, 4096, 2560), 2.0);
        let normal = full(rect(2048, 0, 1920, 1080), 1.0);
        for screens in [[retina, normal], [normal, retina]] {
            for (retina_y, normal_y) in [(-62, -31), (0, 0)] {
                let icon = rect(3394, retina_y, 68, 60);
                assert_eq!(screen_of(icon, &screens, true), Some(retina));
                let icon = rect(3394, normal_y, 34, 30);
                assert_eq!(screen_of(icon, &screens, true), Some(normal));
            }
        }
    }

    #[test]
    fn opens_at_the_top_when_the_icon_is_above_the_screen() {
        let screen = rect(0, 0, 4096, 2560);
        let position = panel_position(rect(2300, -62, 68, 60), PANEL_SIZE, screen);
        assert_eq!(position, Point { x: 2174, y: 0 });
    }
}
