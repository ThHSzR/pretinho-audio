Unicode true
!include "MUI2.nsh"
!include "nsDialogs.nsh"
!include "LogicLib.nsh"
Name "Pretinho Audio"
OutFile "${OUTPUT_FILE}"
InstallDir "$LOCALAPPDATA\Programs\Pretinho Audio"
RequestExecutionLevel user
SetCompressor /SOLID lzma
SetCompressorDictSize 32
Icon "${PROJECT_DIR}\assets\icon.ico"
UninstallIcon "${PROJECT_DIR}\assets\icon.ico"
BrandingText "Pretinho Audio • aplicativo nativo"
Var DesktopCheckbox
Var DesktopChoice
!insertmacro MUI_PAGE_WELCOME
Page custom ShortcutsPage ShortcutsLeave
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\Pretinho Audio.exe"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "PortugueseBR"

Function .onInit
  FindWindow $0 "" "Pretinho Audio"
  ${If} $0 != 0
    MessageBox MB_OK|MB_ICONINFORMATION "Feche o Pretinho Audio, inclusive pela bandeja, antes de instalar a atualização." /SD IDOK
    SetErrorLevel 23
    Abort
  ${EndIf}
FunctionEnd

Function ShortcutsPage
  !insertmacro MUI_HEADER_TEXT "Seus atalhos" "Acesse o Pretinho Audio do jeito que preferir."
  nsDialogs::Create 1018
  Pop $0
  ${NSD_CreateLabel} 0 0 100% 35u "O programa ficará no menu Iniciar e na pesquisa do Windows.$\r$\nA instalação não exige escolher uma pasta para o programa."
  Pop $0
  ${NSD_CreateCheckbox} 0 48u 100% 18u "Criar ícone na área de trabalho"
  Pop $DesktopCheckbox
  ${NSD_SetState} $DesktopCheckbox ${BST_CHECKED}
  ${NSD_CreateLabel} 0 82u 100% 45u "Na primeira abertura, você escolherá onde salvar as músicas.$\r$\nO destino dos áudios fica sempre visível na tela inicial."
  Pop $0
  nsDialogs::Show
FunctionEnd
Function ShortcutsLeave
  ${NSD_GetState} $DesktopCheckbox $DesktopChoice
FunctionEnd

Section "Instalar"
  SetShellVarContext current
  SetOutPath "$INSTDIR"
  File /r "${BUNDLE_DIR}\*.*"
  WriteUninstaller "$INSTDIR\Desinstalar.exe"
  CreateShortCut "$SMPROGRAMS\Pretinho Audio.lnk" "$INSTDIR\Pretinho Audio.exe" "" "$INSTDIR\icon.ico"
  ${If} $DesktopChoice == ${BST_CHECKED}
    CreateShortCut "$DESKTOP\Pretinho Audio.lnk" "$INSTDIR\Pretinho Audio.exe" "" "$INSTDIR\icon.ico"
  ${EndIf}
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\PretinhoAudio" "DisplayName" "Pretinho Audio"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\PretinhoAudio" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\PretinhoAudio" "Publisher" "Pretinho Audio contributors"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\PretinhoAudio" "UninstallString" '$\"$INSTDIR\Desinstalar.exe$\"'
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\PretinhoAudio" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\PretinhoAudio" "DisplayIcon" "$INSTDIR\icon.ico"
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\PretinhoAudio" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\PretinhoAudio" "NoRepair" 1
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  Delete "$SMPROGRAMS\Pretinho Audio.lnk"
  Delete "$DESKTOP\Pretinho Audio.lnk"
  Delete "$INSTDIR\Pretinho Audio.exe"
  Delete "$INSTDIR\icon.ico"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\THIRD-PARTY-NOTICES.md"
  Delete "$INSTDIR\licenses.zip"
  Delete "$INSTDIR\Rust-LICENSE-MIT.txt"
  Delete "$INSTDIR\bin\yt-dlp.exe"
  Delete "$INSTDIR\bin\ffmpeg.exe"
  Delete "$INSTDIR\bin\ffprobe.exe"
  Delete "$INSTDIR\bin\qjs.exe"
  Delete "$INSTDIR\bin\versions.json"
  Delete "$INSTDIR\bin\yt-dlp-THIRD-PARTY-LICENSES.txt"
  Delete "$INSTDIR\bin\QuickJS-LICENSE.txt"
  Delete "$INSTDIR\bin\FFmpeg-BINARY.LICENSE"
  Delete "$INSTDIR\bin\FFmpeg-BINARY.README"
  RMDir "$INSTDIR\bin"
  Delete "$INSTDIR\Desinstalar.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\PretinhoAudio"
SectionEnd
