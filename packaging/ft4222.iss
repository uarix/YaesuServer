[CustomMessages]
english.DriverAsk=Install the FT-710 FT4222 spectrum driver?%n%nWindows will ask for administrator permission. You can skip this if you do not use the built-in spectrum.
zhHans.DriverAsk=是否安装 FT-710 FT4222 频谱驱动？%n%n安装驱动需要管理员权限。不使用内置频谱可选择“否”。
zhHant.DriverAsk=是否安裝 FT-710 FT4222 頻譜驅動程式？%n%n安裝驅動程式需要系統管理員權限。若不使用內建頻譜，可選擇「否」。
japanese.DriverAsk=FT-710 FT4222 スペクトラムドライバーをインストールしますか？%n%n管理者権限が必要です。内蔵スペクトラムを使用しない場合は「いいえ」を選択してください。
english.DriverFailed=The FT4222 driver could not be installed. Run Setup again to retry. Yaesu Server is installed.
zhHans.DriverFailed=FT4222 驱动安装失败。可重新运行安装程序重试。Yaesu Server 已安装。
zhHant.DriverFailed=FT4222 驅動程式安裝失敗。可重新執行安裝程式再試一次。Yaesu Server 已安裝。
japanese.DriverFailed=FT4222 ドライバーをインストールできませんでした。再試行するにはセットアップを再実行してください。Yaesu Server はインストール済みです。
english.DriverRestart=Restart Windows to finish installing the FT4222 driver.
zhHans.DriverRestart=请重启 Windows 以完成 FT4222 驱动安装。
zhHant.DriverRestart=請重新啟動 Windows 以完成 FT4222 驅動程式安裝。
japanese.DriverRestart=FT4222 ドライバーのインストールを完了するには Windows を再起動してください。

[Files]
Source: "..\target\install\cdm-desktop\ftdibus.inf"; DestDir: "{tmp}\cdm"; Flags: dontcopy
Source: "..\target\install\cdm-desktop\ftdibus.cat"; DestDir: "{tmp}\cdm"; Flags: dontcopy
Source: "..\target\install\cdm-desktop\amd64\ftdibus.sys"; DestDir: "{tmp}\cdm\amd64"; Flags: dontcopy
Source: "..\target\install\cdm-desktop\amd64\ftbusui.dll"; DestDir: "{tmp}\cdm\amd64"; Flags: dontcopy
Source: "..\target\install\cdm-desktop\amd64\FTD2XX64.dll"; DestDir: "{tmp}\cdm\amd64"; Flags: dontcopy
Source: "..\target\install\cdm-desktop\amd64\ftlang.dll"; DestDir: "{tmp}\cdm\amd64"; Flags: dontcopy
Source: "..\target\install\cdm-desktop\i386\ftd2xx.dll"; DestDir: "{tmp}\cdm\i386"; Flags: dontcopy

[Code]
function SupportsFT4222(const Inf: String): Boolean;
var
  Lines: TArrayOfString;
  I: Integer;
  Line: String;
begin
  Result := False;
  if not LoadStringsFromFile(Inf, Lines) then exit;
  for I := 0 to GetArrayLength(Lines) - 1 do begin
    Line := Uppercase(Trim(Lines[I]));
    StringChangeEx(Line, ' ', '', True);
    if (Pos(';', Line) = 0) and
       (Pos(',USB\VID_0403&PID_601C&MI_00', Line) > 0) then begin
      Result := True;
      exit;
    end;
  end;
end;

function HasFT4222Driver(const Store: String): Boolean;
var
  Entry: TFindRec;
  Folder: String;
begin
  Result := False;
  if FindFirst(Store + '\ftdibus.inf_amd64_*', Entry) then
    try
      repeat
        Folder := Store + '\' + Entry.Name + '\';
        if (FileExists(Folder + 'ftdibus.sys') or FileExists(Folder + 'amd64\ftdibus.sys'))
           and SupportsFT4222(Folder + 'ftdibus.inf') then begin
          Log('FT4222 driver found in ' + Folder);
          Result := True;
          exit;
        end;
      until not FindNext(Entry);
    finally
      FindClose(Entry);
    end;
end;

procedure OfferSpectrumDriver;
var
  Code: Integer;
  Started: Boolean;
begin
  if HasFT4222Driver(ExpandConstant('{sysnative}\DriverStore\FileRepository')) then exit;
  if WizardSilent then exit;
  if MsgBox(CustomMessage('DriverAsk'), mbConfirmation, MB_YESNO or MB_DEFBUTTON2) <> IDYES then exit;
  try
    ExtractTemporaryFiles('{tmp}\cdm\*');
    Started := ShellExec('runas', ExpandConstant('{sysnative}\pnputil.exe'),
      ExpandConstant('/add-driver "{tmp}\cdm\ftdibus.inf" /install'),
      ExpandConstant('{sys}'), SW_HIDE, ewWaitUntilTerminated, Code);
    Log(Format('FT4222 PnPUtil result: %d', [Code]));
    if not Started then begin
      if Code = 1223 then exit;
    end else begin
      if Code = 0 then exit;
      if Code = 3010 then begin
        MsgBox(CustomMessage('DriverRestart'), mbInformation, MB_OK);
        exit;
      end;
    end;
  except
    Log(GetExceptionMessage);
  end;
  MsgBox(CustomMessage('DriverFailed'), mbError, MB_OK);
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then OfferSpectrumDriver;
end;
