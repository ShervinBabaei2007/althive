; Runs after the uninstaller removes the app files and shortcuts.
; Deletes all user data so a new install starts at the vault setup screen.
!macro NSIS_HOOK_POSTUNINSTALL
  SetShellVarContext current
  RMDir /r "$APPDATA\AltHive"
  RMDir /r "$LOCALAPPDATA\AltHive"
  RMDir /r "$APPDATA\io.althive.desktop"
  RMDir /r "$LOCALAPPDATA\io.althive.desktop"
!macroend
