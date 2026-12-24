[Setup]
AppId={{0C32247C-9B20-4DB4-8CDA-CA2F75845BDE}
AppName=Yaesu Server
AppVersion={#AppVersion}
DefaultDirName={localappdata}\Programs\Yaesu Server
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
DisableProgramGroupPage=yes
UsePreviousTasks=yes
UsePreviousAppDir=yes
RestartApplications=no
UninstallDisplayIcon={app}\YaesuServer.exe
SetupIconFile=..\desktop\assets\yaesu.ico
OutputDir=..\dist
OutputBaseFilename=YaesuServer-Windows-x64-Setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
LanguageDetectionMethod=uilanguage
ShowLanguageDialog=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "japanese"; MessagesFile: "compiler:Languages\Japanese.isl"
Name: "zhHans"; MessagesFile: "languages\zh-Hans.isl"
Name: "zhHant"; MessagesFile: "languages\zh-Hant.isl"

[Files]
Source: "{#Payload}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs

#include "maintenance.iss"

[Icons]
Name: "{userprograms}\Yaesu Server"; Filename: "{app}\YaesuServer.exe"; Parameters: "--tray"; Tasks: startmenu
Name: "{userdesktop}\Yaesu Server"; Filename: "{app}\YaesuServer.exe"; Parameters: "--tray"; Tasks: desktopicon

[Run]
Filename: "{app}\YaesuServer.exe"; Parameters: "--tray"; Flags: postinstall nowait skipifsilent; Description: "{cm:LaunchProgram,Yaesu Server}"

#include "ft4222.iss"
[Code]
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Key, Command: String;
begin
  if CurUninstallStep = usUninstall then begin
    if not StopInstalledApps then begin
      SuppressibleMsgBox(CustomMessage('ExitFailed'), mbError, MB_OK, IDOK);
      Abort;
    end;
    Key := 'Software\Microsoft\Windows\CurrentVersion\Run';
    if RegQueryStringValue(HKCU, Key, 'YaesuServer', Command) and
       (CompareText(Command, ExpandConstant('"{app}\YaesuServer.exe" --tray')) = 0) then
      RegDeleteValue(HKCU, Key, 'YaesuServer');
  end;
end;

