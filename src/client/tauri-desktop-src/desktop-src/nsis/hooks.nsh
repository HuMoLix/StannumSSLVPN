!macro NSIS_HOOK_POSTINSTALL
  CreateDirectory "$INSTDIR\data"
  CreateDirectory "$INSTDIR\logs"
  CreateDirectory "$INSTDIR\langs"
  CreateDirectory "$INSTDIR\certs"
  nsExec::ExecToLog 'icacls "$INSTDIR\data" /grant *S-1-5-32-545:(OI)(CI)M /T /C'
  nsExec::ExecToLog 'icacls "$INSTDIR\logs" /grant *S-1-5-32-545:(OI)(CI)M /T /C'
  nsExec::ExecToLog 'icacls "$INSTDIR\langs" /grant *S-1-5-32-545:(OI)(CI)M /T /C'
  nsExec::ExecToLog 'icacls "$INSTDIR\certs" /grant *S-1-5-32-545:(OI)(CI)M /T /C'
!macroend
