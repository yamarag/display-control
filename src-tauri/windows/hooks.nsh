; Included in Tauri's NSIS installer (`installerHooks` in tauri.conf.json).
; Tests: src/uninstall_hook.rs

; `AUTOSTART_NAME` in src/worker.rs. The tests use another name.
!ifndef AUTOSTART_NAME
  !define AUTOSTART_NAME "display-control"
!endif

; Tauri removes only the start at login named after the product, which is not our name.
!macro NSIS_HOOK_POSTUNINSTALL
  ; Kept while the app is being replaced. An update from the app passes `/UPDATE`. A newer setup
  ; opened by hand does not, but it runs the uninstaller in its own folder, where an ordinary
  ; uninstall runs from a copy in the temporary folder.
  ${If} $UpdateMode <> 1
  ${AndIf} $EXEDIR != $INSTDIR
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${AUTOSTART_NAME}"
    ; Whether the owner turned it off in Windows.
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" "${AUTOSTART_NAME}"

    ; The app turns the start at login on only once. This file (`AUTOSTART_REMOVED` in
    ; src/worker.rs) tells it to do so again if it is installed again with the settings left here.
    ${If} ${FileExists} "$APPDATA\${BUNDLEID}\settings.json"
      ClearErrors
      FileOpen $0 "$APPDATA\${BUNDLEID}\autostart-removed" w
      ${IfNot} ${Errors}
        FileClose $0
      ${EndIf}
    ${EndIf}
  ${EndIf}
!macroend
