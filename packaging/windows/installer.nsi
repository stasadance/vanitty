; Vanitty's per-user setup.exe, filled in by cargo-packager (double-brace
; values). Versions of Vanitty built on Tauri update by running it, so the
; registry keys, install folder and these switches must stay as they are:
;   /S       no window        /P       only a progress bar
;   /UPDATE  don't bring back shortcuts the user deleted
;   /NS      no shortcuts     /R       start Vanitty when done (with /S or /P)
;   /ARGS …  arguments for that start, always last

Unicode true
ManifestDPIAware true
SetCompressor /SOLID lzma
RequestExecutionLevel user

!define NAME "{{product_name}}"
!define EXE "{{main_binary_name}}.exe"
!define VERSION "{{version}}"
!define APPID "{{identifier}}"
!define PUBLISHER "{{manufacturer}}"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${NAME}"
!define APP_KEY "Software\${PUBLISHER}\${NAME}"

!if "{{additional_plugins_path}}" != ""
  !addplugindir "{{additional_plugins_path}}"
!endif

!include MUI2.nsh
!include FileFunc.nsh
!include LogicLib.nsh
!include WinMessages.nsh
!include WordFunc.nsh

Name "${NAME}"
BrandingText "${NAME} ${VERSION}"
OutFile "{{out_file}}"
VIProductVersion "{{version_with_build}}"
VIAddVersionKey "ProductName" "${NAME}"
VIAddVersionKey "FileDescription" "${NAME} setup"
VIAddVersionKey "LegalCopyright" "{{copyright}}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"

Var Passive
Var Updating
Var NoShortcuts

!define MUI_ICON "{{installer_icon}}"
!define MUI_UNICON "{{installer_icon}}"

!define MUI_PAGE_CUSTOMFUNCTION_PRE SkipIfPassive
!insertmacro MUI_PAGE_WELCOME
!define MUI_PAGE_CUSTOMFUNCTION_PRE SkipIfPassive
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\${EXE}"
!define MUI_FINISHPAGE_SHOWREADME
!define MUI_FINISHPAGE_SHOWREADME_TEXT "Create a desktop shortcut"
!define MUI_FINISHPAGE_SHOWREADME_FUNCTION CreateDesktopShortcut
!define MUI_PAGE_CUSTOMFUNCTION_PRE SkipIfPassive
!insertmacro MUI_PAGE_FINISH

!define MUI_PAGE_CUSTOMFUNCTION_PRE un.SkipIfPassive
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

Function SkipIfPassive
  ${If} $Passive = 1
    Abort
  ${EndIf}
FunctionEnd

Function un.SkipIfPassive
  ${If} $Passive = 1
    Abort
  ${EndIf}
FunctionEnd

; Sets `var` to 1 when the command line has `switch`.
!macro ReadSwitch var switch
  ${GetParameters} $R0
  ClearErrors
  ${GetOptions} $R0 "${switch}" $R1
  ${If} ${Errors}
    StrCpy ${var} 0
  ${Else}
    StrCpy ${var} 1
  ${EndIf}
!macroend

; Closes a running Vanitty, asking first unless it's an update or silent.
!macro CloseApp un
  Function ${un}CloseApp
    ; An updating Vanitty is quitting by itself; give it a moment.
    ${For} $R1 1 20
      nsis_tauri_utils::FindProcess "${EXE}"
      Pop $R0
      ${If} $R0 <> 0
        Return
      ${EndIf}
      ${If} $Passive <> 1
      ${AndIfNot} ${Silent}
        ${Break}
      ${EndIf}
      Sleep 100
    ${Next}
    ${If} $Passive <> 1
    ${AndIfNot} ${Silent}
      MessageBox MB_OKCANCEL "${NAME} is running. Close it and continue?" IDOK +2
      Abort
    ${EndIf}
    nsis_tauri_utils::KillProcess "${EXE}"
    Pop $R0
    Sleep 500
    ${If} $R0 <> 0
      Abort "Couldn't close ${NAME}. Close it and try again."
    ${EndIf}
  FunctionEnd
!macroend
!insertmacro CloseApp ""
!insertmacro CloseApp "un."

; Puts the install folder on the user's PATH, or takes it off, so `vanitty`
; works in a shell. NSIS strings stop at 1024 characters, so a PATH near that
; is left alone rather than cut short.
!macro ChangePath edit
  ClearErrors
  ReadRegStr $R0 HKCU "Environment" "Path"
  StrLen $R1 "$R0;$INSTDIR"
  ${IfNot} ${Errors}
  ${AndIf} $R1 < 1000
    ${WordAdd} "$R0" ";" "${edit}$INSTDIR" $R0
    WriteRegExpandStr HKCU "Environment" "Path" "$R0"
    SendMessage ${HWND_BROADCAST} ${WM_SETTINGCHANGE} 0 "STR:Environment" /TIMEOUT=500
  ${EndIf}
!macroend

!macro CreateAppShortcut path
  CreateShortcut "${path}" "$INSTDIR\${EXE}"
  ApplicationID::Set "${path}" "${APPID}"
  Pop $R0
!macroend

Function CreateDesktopShortcut
  !insertmacro CreateAppShortcut "$DESKTOP\${NAME}.lnk"
FunctionEnd

Function .onInit
  SetShellVarContext current
  SetRegView 64
  !insertmacro ReadSwitch $Passive "/P"
  !insertmacro ReadSwitch $Updating "/UPDATE"
  !insertmacro ReadSwitch $NoShortcuts "/NS"
  ; Not empty when /D= gave a folder.
  ${If} $INSTDIR == ""
    ReadRegStr $INSTDIR HKCU "${APP_KEY}" ""
  ${EndIf}
  ${If} $INSTDIR == ""
    StrCpy $INSTDIR "$LOCALAPPDATA\${NAME}"
  ${EndIf}
FunctionEnd

Section Install
  Call CloseApp
  SetOutPath $INSTDIR
  File "/oname=${EXE}" "{{main_binary_path}}"
  ; The console host, from next to the program. `cargo xtask` put it there.
  File "{{main_binary_path}}\..\conpty.dll"
  File "{{main_binary_path}}\..\LICENSE-OpenConsole.txt"
  SetOutPath "$INSTDIR\x64"
  ; One that's still running can't be replaced, but it can be moved.
  Delete "OpenConsole.old"
  Rename "OpenConsole.exe" "OpenConsole.old"
  File "{{main_binary_path}}\..\x64\OpenConsole.exe"
  Delete "OpenConsole.old"
  SetOutPath $INSTDIR
  WriteUninstaller "$INSTDIR\uninstall.exe"

  WriteRegStr HKCU "${APP_KEY}" "" $INSTDIR
  WriteRegStr HKCU "${UNINSTALL_KEY}" "MainBinaryName" "${EXE}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${NAME}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" '"$INSTDIR\${EXE}"'
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "${PUBLISHER}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" '"$INSTDIR"'
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "EstimatedSize" "{{estimated_size}}"

  !insertmacro ChangePath "+"

  ${If} $Updating <> 1
  ${AndIf} $NoShortcuts <> 1
    !insertmacro CreateAppShortcut "$SMPROGRAMS\${NAME}.lnk"
    ; The finish page offers this one otherwise.
    ${If} $Passive = 1
    ${OrIf} ${Silent}
      Call CreateDesktopShortcut
    ${EndIf}
  ${EndIf}
  ${If} $Passive = 1
    SetAutoClose true
  ${EndIf}
SectionEnd

Function .onInstSuccess
  ${If} $Passive = 1
  ${OrIf} ${Silent}
    ${GetParameters} $R0
    ClearErrors
    ${GetOptions} $R0 "/R" $R1
    ${IfNot} ${Errors}
      ${GetOptions} $R0 "/ARGS" $R1
      ${If} ${Errors}
        StrCpy $R1 ""
      ${EndIf}
      Exec '"$INSTDIR\${EXE}" $R1'
    ${EndIf}
  ${EndIf}
FunctionEnd

Function un.onInit
  SetShellVarContext current
  SetRegView 64
  !insertmacro ReadSwitch $Passive "/P"
  !insertmacro ReadSwitch $Updating "/UPDATE"
FunctionEnd

Section Uninstall
  Call un.CloseApp
  Delete "$INSTDIR\${EXE}"
  Delete "$INSTDIR\conpty.dll"
  Delete "$INSTDIR\LICENSE-OpenConsole.txt"
  Delete "$INSTDIR\x64\OpenConsole.exe"
  Delete "$INSTDIR\x64\OpenConsole.old"
  RMDir "$INSTDIR\x64"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  ${If} $Updating <> 1
    !insertmacro ChangePath "-"
    Delete "$SMPROGRAMS\${NAME}.lnk"
    Delete "$DESKTOP\${NAME}.lnk"
  ${EndIf}
  DeleteRegKey HKCU "${UNINSTALL_KEY}"
  ${If} $Passive = 1
    SetAutoClose true
  ${EndIf}
SectionEnd
