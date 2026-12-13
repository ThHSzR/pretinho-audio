!include nsDialogs.nsh
!include LogicLib.nsh
!ifndef BUILD_UNINSTALLER
Var DesktopCheckbox
Var DesktopChoice
!endif
!macro customPageAfterChangeDir
  Page custom PretinhoShortcuts PretinhoShortcutsLeave
!macroend
!macro customHeader
!ifndef BUILD_UNINSTALLER
Function PretinhoShortcuts
  ${If} ${Silent}
    Abort
  ${EndIf}
  !insertmacro MUI_HEADER_TEXT "Seus atalhos" "Acesse o Pretinho Audio do jeito que preferir."
  nsDialogs::Create 1018
  Pop $0
  ${If} $0 == error
    Abort
  ${EndIf}
  ${NSD_CreateLabel} 0 0 100% 35u "O programa ficará disponível no menu Iniciar e na pesquisa do Windows.$\r$\nVocê também pode criar um atalho na área de trabalho."
  Pop $0
  ${NSD_CreateCheckbox} 0 48u 100% 18u "Criar ícone na área de trabalho"
  Pop $DesktopCheckbox
  ${NSD_SetState} $DesktopCheckbox ${BST_CHECKED}
  ${NSD_CreateLabel} 0 82u 100% 45u "Na primeira abertura, você escolherá onde salvar as músicas.$\r$\nA pasta dos áudios é independente da instalação do programa."
  Pop $0
  nsDialogs::Show
FunctionEnd
Function PretinhoShortcutsLeave
  ${NSD_GetState} $DesktopCheckbox $DesktopChoice
FunctionEnd
!endif
!macroend
!macro customInstall
  ${If} $DesktopChoice == ${BST_CHECKED}
    CreateShortCut "$DESKTOP\Pretinho Audio.lnk" "$INSTDIR\Pretinho Audio.exe"
  ${EndIf}
!macroend
!macro customUnInstall
  Delete "$DESKTOP\Pretinho Audio.lnk"
!macroend
