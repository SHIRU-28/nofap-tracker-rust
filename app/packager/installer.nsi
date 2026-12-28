; NoFap Tracker — Windows NSIS installer (hand-written; cargo-packager's
; NSIS template kept failing to find the built exe in CI).
Name "NoFap Tracker"
OutFile "nofap-widget-setup.exe"
InstallDir "$PROGRAMFILES64\NoFap Tracker"
InstallDirRegKey HKLM "Software\NoFap Tracker" "InstallDir"
RequestExecutionLevel admin
Icon "..\icons\icon.ico"
UninstallIcon "..\icons\icon.ico"

Page directory
Page instfiles

Section "NoFap Tracker"
  ; Running-app guard: a running exe is locked and can't be overwritten.
  ; FileOpen in append mode fails on a locked (running) exe.
  IfFileExists "$INSTDIR\nofap-widget.exe" check_lock skip_guard
  check_lock:
  FileOpen $0 "$INSTDIR\nofap-widget.exe" a
  StrCmp $0 "" running not_running
  running:
  MessageBox MB_OKCANCEL "NoFap Tracker is currently running. Close it and continue?" IDOK do_kill IDCANCEL abort_install
  abort_install:
    Abort
  do_kill:
  nsExec::ExecToLog 'taskkill /F /IM nofap-widget.exe'
  Sleep 600
  not_running:
  FileClose $0
  skip_guard:
  SetOutPath "$INSTDIR"
  File "..\target\release\nofap-widget.exe"
  CreateDirectory "$SMPROGRAMS\NoFap Tracker"
  CreateShortcut "$DESKTOP\NoFap Tracker.lnk" "$INSTDIR\nofap-widget.exe"
  CreateShortcut "$SMPROGRAMS\NoFap Tracker\NoFap Tracker.lnk" "$INSTDIR\nofap-widget.exe"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\NoFapTracker" "DisplayName" "NoFap Tracker"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\NoFapTracker" "InstallLocation" "$INSTDIR"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\NoFapTracker" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\NoFapTracker" "DisplayIcon" "$INSTDIR\nofap-widget.exe"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\NoFapTracker" "DisplayVersion" "1.1.1"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\NoFapTracker" "Publisher" "SHIRU-28"
  ; EstimatedSize is in KB; keep roughly in sync with the built exe size.
  WriteRegDWORD HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\NoFapTracker" "EstimatedSize" 2500
  WriteRegStr HKLM "Software\NoFap Tracker" "InstallDir" "$INSTDIR"
SectionEnd

Section "Uninstall"
  nsExec::ExecToLog 'taskkill /F /IM nofap-widget.exe'
  Delete "$DESKTOP\NoFap Tracker.lnk"
  Delete "$SMPROGRAMS\NoFap Tracker\NoFap Tracker.lnk"
  RMDir "$SMPROGRAMS\NoFap Tracker"
  Delete "$INSTDIR\nofap-widget.exe"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\NoFapTracker"
  DeleteRegKey HKLM "Software\NoFap Tracker"
SectionEnd
