; Place the branded header logo on the right so page titles remain left-aligned.
!define MUI_HEADERIMAGE_RIGHT

!macro NSIS_HOOK_POSTINSTALL
  ; Automatically install or upgrade the privileged daemon service, bundled sing-box binary,
  ; and built-in GeoIP/Geosite rule-sets without prompting the user after installation completes.
  IfFileExists "$INSTDIR\service\singland-service.exe" 0 +5
    IfFileExists "$INSTDIR\sing-box\sing-box.exe" 0 +4
      DetailPrint "Installing Singland privileged service..."
      nsExec::ExecToLog '"$INSTDIR\service\singland-service.exe" install --singbox-src "$INSTDIR\sing-box\sing-box.exe" --geoip-src "$INSTDIR\geoip" --geosite-src "$INSTDIR\geosite" --default-config "$INSTDIR\config\default.json"'
      Pop $0
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ; Uninstall the privileged daemon only on real removal; during in-place upgrades ($UpdateMode=1),
  ; the new installer's POSTINSTALL hook stops, updates, and restarts the service cleanly.
  ${If} $UpdateMode != 1
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Singland"
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" "Singland"
    IfFileExists "$INSTDIR\service\singland-service.exe" 0 +4
      DetailPrint "Removing Singland privileged service..."
      nsExec::ExecToLog '"$INSTDIR\service\singland-service.exe" uninstall'
      Pop $0
  ${EndIf}
!macroend
