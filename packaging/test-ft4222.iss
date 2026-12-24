[Setup]
AppName=Yaesu Driver Check
AppVersion=1
CreateAppDir=no
Uninstallable=no
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\target\install
OutputBaseFilename=TestFT4222
[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "japanese"; MessagesFile: "compiler:Languages\Japanese.isl"
Name: "zhHans"; MessagesFile: "languages\zh-Hans.isl"
Name: "zhHant"; MessagesFile: "languages\zh-Hant.isl"
#include "ft4222.iss"
[Code]
function InitializeSetup: Boolean;
var
  Store, Folder: String;
begin
  Result := False;
  Store := ExpandConstant('{tmp}\Store');
  Folder := Store + '\ftdibus.inf_amd64_fixture\';
  ForceDirectories(Folder);
  if HasFT4222Driver(Store) then exit;
  SaveStringToFile(Folder + 'ftdibus.sys', 'fixture', False);
  SaveStringToFile(Folder + 'ftdibus.inf', 'Device=FTDIBUS,USB\VID_0403&PID_6001', False);
  if HasFT4222Driver(Store) then exit;
  ExtractTemporaryFiles('{tmp}\cdm\*');
  if not FileExists(ExpandConstant('{tmp}\cdm\ftdibus.inf')) then exit;
  if not FileExists(ExpandConstant('{tmp}\cdm\ftdibus.cat')) then exit;
  if not FileExists(ExpandConstant('{tmp}\cdm\amd64\ftdibus.sys')) then exit;
  if not FileExists(ExpandConstant('{tmp}\cdm\amd64\ftbusui.dll')) then exit;
  if not FileExists(ExpandConstant('{tmp}\cdm\amd64\FTD2XX64.dll')) then exit;
  if not FileExists(ExpandConstant('{tmp}\cdm\amd64\ftlang.dll')) then exit;
  if not FileExists(ExpandConstant('{tmp}\cdm\i386\ftd2xx.dll')) then exit;
  FileCopy(ExpandConstant('{tmp}\cdm\ftdibus.inf'), Folder + 'ftdibus.inf', False);
  if not HasFT4222Driver(Store) then exit;
  RenameFile(Folder + 'ftdibus.sys', Folder + 'hold.sys');
  if HasFT4222Driver(Store) then exit;
  ForceDirectories(Folder + 'amd64');
  RenameFile(Folder + 'hold.sys', Folder + 'amd64\ftdibus.sys');
  if not HasFT4222Driver(Store) then exit;
  Log('PASS driver fixtures');
  if HasFT4222Driver(ExpandConstant('{sysnative}\DriverStore\FileRepository')) then
    Log('Host has compatible driver');
end;
