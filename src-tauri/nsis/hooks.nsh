; Tauri's installer template includes this file near its top (#793).
; Without this define, NSIS skips the language choice when an earlier version
; left its language in the registry.
!define MUI_LANGDLL_ALWAYSSHOW
