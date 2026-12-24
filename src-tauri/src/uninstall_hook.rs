//! Tests of `windows/hooks.nsh`. They build a small installer around the real hook and run it with
//! names of their own, so the installed app and its start at login are not touched.

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use crate::worker::AUTOSTART_REMOVED;

const RUN: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const APPROVED: &str =
    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
/// What Windows writes when the owner turns the app off in the settings.
const TURNED_OFF: &str = "0300000000A1B2C3D4E5F607";

/// The parts of Tauri's `installer.nsi` that the hook depends on.
const INSTALLER: &str = r#"
Unicode true
SetCompress off
!define AUTOSTART_NAME "@NAME@"
!include LogicLib.nsh
!include FileFunc.nsh
!include "@HOOKS@"
!define BUNDLEID "@NAME@"
Name "test"
OutFile "@SETUP@"
RequestExecutionLevel user
Var UpdateMode
Section Install
  SetOutPath $INSTDIR
  WriteUninstaller "$INSTDIR\uninstall.exe"
SectionEnd
Function un.onInit
  SetShellVarContext current
  SetRegView 64
  ${un.GetParameters} $R0
  ${GetOptions} $R0 "/UPDATE" $UpdateMode
  ${IfNot} ${Errors}
    StrCpy $UpdateMode 1
  ${EndIf}
FunctionEnd
Section Uninstall
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  !insertmacro NSIS_HOOK_POSTUNINSTALL
  FileOpen $R1 "@DONE@" w
  FileClose $R1
SectionEnd
"#;

/// The one Tauri 2.13.1 builds the installer with.
const NSIS: &str = "nsis-3.13";
const NSIS_URL: &str =
    "https://github.com/tauri-apps/binary-releases/releases/download/nsis-3.13/nsis-3.13.zip";
const NSIS_SHA256: &str = "ba63dffc4410ee89193e1cb5a41989991bd77c61068da17e3156d136b7b0b3d8";

/// The copy that Tauri keeps after building an installer. CI has none, so it is downloaded there.
fn makensis() -> Option<&'static Path> {
    static MAKENSIS: LazyLock<Option<PathBuf>> = LazyLock::new(|| {
        let cache = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("tauri");
        let kept = cache.join("NSIS-3.13").join("makensis.exe");
        if kept.exists() {
            return Some(kept);
        }
        std::env::var_os("CI").map(|_| download_nsis())
    });
    MAKENSIS.as_deref()
}

fn download_nsis() -> PathBuf {
    let run = |command: &mut Command| {
        let output = command.output().unwrap();
        assert!(output.status.success(), "{command:?}: {output:?}");
        String::from_utf8_lossy(&output.stdout).into_owned()
    };
    let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32");
    let folder = tempfile::tempdir().unwrap().keep();
    let zip = folder.join("nsis.zip");
    run(Command::new(system.join("curl.exe"))
        .args(["-sSfL", "--retry", "3", "-o"])
        .arg(&zip)
        .arg(NSIS_URL));
    let hash = run(Command::new(system.join("certutil.exe"))
        .arg("-hashfile")
        .arg(&zip)
        .arg("SHA256"));
    assert!(hash.contains(NSIS_SHA256), "{hash}");
    run(Command::new(system.join("tar.exe"))
        .arg("-xf")
        .arg(&zip)
        .arg("-C")
        .arg(&folder));
    folder.join(NSIS).join("makensis.exe")
}

fn reg(arguments: &[&str]) -> Option<String> {
    let output = Command::new("reg").args(arguments).output().unwrap();
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    output.status.success().then_some(text)
}

/// An installed app that starts at login but was turned off by the owner.
struct Installed {
    folder: tempfile::TempDir,
    name: String,
    data: PathBuf,
}

impl Installed {
    /// `None` without NSIS, which happens only outside CI.
    fn new(case: &str) -> Option<Self> {
        let Some(makensis) = makensis() else {
            eprintln!("skipped: build the installer once to get NSIS");
            return None;
        };
        let name = format!("display-control-test-{case}-{}", std::process::id());
        let data = PathBuf::from(std::env::var_os("APPDATA").unwrap()).join(&name);
        let folder = tempfile::tempdir().unwrap();
        let installed = Self { folder, name, data };

        let hooks = Path::new(env!("CARGO_MANIFEST_DIR")).join(r"windows\hooks.nsh");
        let setup = installed.folder.path().join("test_x64-setup.exe");
        let script = INSTALLER
            .replace("@NAME@", &installed.name)
            .replace("@HOOKS@", hooks.to_str().unwrap())
            .replace("@SETUP@", setup.to_str().unwrap())
            .replace("@DONE@", installed.done().to_str().unwrap());
        let script_path = installed.folder.path().join("setup.nsi");
        // The mark at the start tells NSIS that the file is UTF-8.
        std::fs::write(&script_path, format!("\u{feff}{script}")).unwrap();
        let built = Command::new(makensis)
            .args(["/V2", "/WX"])
            .arg(&script_path)
            .output()
            .unwrap();
        assert!(
            built.status.success(),
            "{}{}",
            String::from_utf8_lossy(&built.stdout),
            String::from_utf8_lossy(&built.stderr)
        );
        // NSIS takes the folder without quotes, even with spaces.
        let status = Command::new(setup)
            .raw_arg(format!("/S /D={}", installed.program().display()))
            .status()
            .unwrap();
        assert!(status.success());

        std::fs::create_dir(&installed.data).unwrap();
        std::fs::write(installed.data.join("settings.json"), "{}").unwrap();
        let name = installed.name.as_str();
        reg(&["add", RUN, "/v", name, "/d", "app.exe", "/f"]).unwrap();
        let binary = ["/t", "REG_BINARY", "/d", TURNED_OFF, "/f"];
        reg(&[&["add", APPROVED, "/v", name], &binary[..]].concat()).unwrap();
        Some(installed)
    }

    /// With a space and Japanese, like the real one.
    fn program(&self) -> PathBuf {
        self.folder.path().join("ディスプレイ 切り替え")
    }

    fn done(&self) -> PathBuf {
        self.folder.path().join("done")
    }

    /// Waits for the end: the uninstaller goes on in a copy of itself after the first one exits.
    fn uninstall(&self, arguments: &str) {
        Command::new(self.program().join("uninstall.exe"))
            .raw_arg(arguments)
            .status()
            .unwrap();
        let start = Instant::now();
        while !self.done().exists() {
            assert!(start.elapsed() < Duration::from_secs(30), "did not finish");
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    fn assert_autostart_untouched(&self) {
        assert!(reg(&["query", RUN, "/v", &self.name]).is_some());
        let approved = reg(&["query", APPROVED, "/v", &self.name]).unwrap();
        assert!(approved.contains(TURNED_OFF), "{approved}");
        assert!(!self.data.join(AUTOSTART_REMOVED).exists());
    }

    fn assert_autostart_removed(&self) {
        assert!(reg(&["query", RUN, "/v", &self.name]).is_none());
        assert!(reg(&["query", APPROVED, "/v", &self.name]).is_none());
    }
}

impl Drop for Installed {
    fn drop(&mut self) {
        reg(&["delete", RUN, "/v", &self.name, "/f"]);
        reg(&["delete", APPROVED, "/v", &self.name, "/f"]);
        let _ = std::fs::remove_dir_all(&self.data);
    }
}

#[test]
fn uninstalling_removes_the_autostart_and_leaves_a_note() {
    let Some(app) = Installed::new("remove") else {
        return;
    };
    app.uninstall("/S");
    app.assert_autostart_removed();
    assert!(app.data.join(AUTOSTART_REMOVED).exists());
}

#[test]
fn uninstalling_with_the_app_data_leaves_no_folder() {
    let Some(app) = Installed::new("data") else {
        return;
    };
    // Tauri's uninstaller has deleted the folder by the time the hook runs.
    std::fs::remove_dir_all(&app.data).unwrap();
    app.uninstall("/S");
    app.assert_autostart_removed();
    assert!(!app.data.exists());
}

#[test]
fn an_update_keeps_the_autostart() {
    let Some(app) = Installed::new("update") else {
        return;
    };
    app.uninstall("/S /UPDATE");
    app.assert_autostart_untouched();
}

/// "Uninstall before installing", the first choice when a newer setup is opened by hand. The setup
/// runs the old uninstaller like this, without `/UPDATE`.
#[test]
fn uninstalling_from_a_newer_setup_keeps_the_autostart() {
    let Some(app) = Installed::new("overwrite") else {
        return;
    };
    app.uninstall(&format!("/S _?={}", app.program().display()));
    app.assert_autostart_untouched();
}
