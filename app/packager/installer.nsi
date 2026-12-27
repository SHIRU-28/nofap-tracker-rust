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
  WriteRegStr HKLM "Software\NoFap Tracker" "InstallDir" "$INSTDIR"
SectionEnd

Section "Uninstall"
  Delete "$DESKTOP\NoFap Tracker.lnk"
  Delete "$SMPROGRAMS\NoFap Tracker\NoFap Tracker.lnk"
  RMDir "$SMPROGRAMS\NoFap Tracker"
  Delete "$INSTDIR\nofap-widget.exe"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\NoFapTracker"
  DeleteRegKey HKLM "Software\NoFap Tracker"
SectionEnd
