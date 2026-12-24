[CustomMessages]
english.StartLink=Create a Start menu shortcut
zhHans.StartLink=创建开始菜单快捷方式
zhHant.StartLink=建立開始功能表捷徑
japanese.StartLink=スタートメニューにショートカットを作成する
english.ExitFailed=Please close Yaesu Server and RadioService, then try again.
zhHans.ExitFailed=请关闭 Yaesu Server 和 RadioService 后重试。
zhHant.ExitFailed=請關閉 Yaesu Server 和 RadioService 後再試一次。
japanese.ExitFailed=Yaesu Server と RadioService を終了してから再試行してください。

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked
Name: "startmenu"; Description: "{cm:StartLink}"

[InstallDelete]
Type: files; Name: "{userdesktop}\Yaesu Server.lnk"; Tasks: not desktopicon; Check: ExistingInstall
Type: files; Name: "{userprograms}\Yaesu Server.lnk"; Tasks: not startmenu; Check: ExistingInstall

[Code]
function ExistingInstall: Boolean;
begin
  Result := FileExists(ExpandConstant('{app}\installed.flag'));
end;

function OpenExitEvent(Access: Cardinal; Inherit: Boolean; Name: String): THandle;
  external 'OpenEventW@kernel32.dll stdcall';
function SignalExit(Event: THandle): Boolean;
  external 'SetEvent@kernel32.dll stdcall';
function OpenAppProcess(Access: Cardinal; Inherit: Boolean; PID: Cardinal): THandle;
  external 'OpenProcess@kernel32.dll stdcall';
function ProcessImage(H: THandle; Flags: Cardinal; Path: String; var Size: Cardinal): Boolean;
  external 'QueryFullProcessImageNameW@kernel32.dll stdcall';
function WaitApp(H: THandle; Millis: Cardinal): Cardinal;
  external 'WaitForSingleObject@kernel32.dll stdcall';
function EndLegacyApp(H: THandle; Code: Cardinal): Boolean;
  external 'TerminateProcess@kernel32.dll stdcall';
procedure ReleaseHandle(H: THandle);
  external 'CloseHandle@kernel32.dll stdcall';

function StopInstalledProcess(PID: Cardinal; const Expected: String): Boolean;
var
  H, Event: THandle;
  Path: String;
  Size: Cardinal;
  Notified: Boolean;
begin
  Result := True;
  H := OpenAppProcess($101001, False, PID);
  if H = 0 then exit;
  try
    Size := 32768;
    SetLength(Path, Size);
    if not ProcessImage(H, 0, Path, Size) then exit;
    SetLength(Path, Size);
    if CompareText(Path, Expected) <> 0 then exit;
    Notified := False;
    Event := OpenExitEvent(2, False, 'Local\YaesuServer.Exit.' + IntToStr(PID));
    if Event <> 0 then begin
      Notified := SignalExit(Event);
      ReleaseHandle(Event);
    end;
    if Notified then begin
      Result := WaitApp(H, 12000) = 0;
    end else if WaitApp(H, 1500) <> 0 then begin
      { Older builds lack the exit event. Stop the GUI first so the
        managed service can observe EOF and release the radio itself. }
      Log('Closing legacy process ' + Expected);
      EndLegacyApp(H, 0);
      Result := WaitApp(H, 5000) = 0;
    end;
  finally
    ReleaseHandle(H);
  end;
end;

function StopInstalledApps: Boolean;
var
  Locator, Services, Matches, Proc: Variant;
  I, N: Integer;
  Name, Expected: String;
begin
  Result := True;
  if not ExistingInstall then exit;
  try
    Locator := CreateOleObject('WbemScripting.SWbemLocator');
    Services := Locator.ConnectServer('.', 'root\cimv2');
    for N := 0 to 1 do begin
      if N = 0 then Name := 'YaesuServer.exe' else Name := 'RadioService.exe';
      Expected := ExpandConstant('{app}\') + Name;
      Matches := Services.ExecQuery('SELECT ProcessId, ExecutablePath FROM Win32_Process WHERE Name=''' + Name + '''');
      for I := 0 to Matches.Count - 1 do begin
        Proc := Matches.ItemIndex(I);
        if not VarIsNull(Proc.ExecutablePath) then
          if CompareText(Proc.ExecutablePath, Expected) = 0 then
            if not StopInstalledProcess(Proc.ProcessId, Expected) then begin
              Result := False;
              exit;
            end;
      end;
    end;
  except
    Log(GetExceptionMessage);
    Result := False;
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  if not StopInstalledApps then Result := CustomMessage('ExitFailed');
end;

