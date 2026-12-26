#define AppName "Volume Tools"
#define AppVersion "1.3.18"
#define AppPublisher "All Tools"
#define AppExeName "VolumeTools.exe"

[Setup]
AppId={{2BDC1CBC-D708-41E9-8E20-E12E7FAA5A91}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher={#AppPublisher}
DefaultDirName={autopf}\Volume Tools
DefaultGroupName=Volume Tools
DisableProgramGroupPage=yes
OutputDir=..\..\dist
OutputBaseFilename=VolumeTools-Setup
MinVersion=10.0.19041
Compression=lzma2/ultra
SolidCompression=yes
WizardStyle=modern
VersionInfoVersion={#AppVersion}.0
VersionInfoCompany=All Tools
VersionInfoDescription=Volume Tools Audio Controller Installer
VersionInfoTextVersion={#AppVersion}
VersionInfoCopyright=All Tools
VersionInfoProductName=Volume Tools
VersionInfoProductVersion={#AppVersion}.0
PrivilegesRequired=admin
ArchitecturesAllowed=x64os
ArchitecturesInstallIn64BitMode=x64os
UninstallDisplayName=Volume Tools
UninstallDisplayIcon={app}\{#AppExeName}
LicenseFile=..\LICENSE
SetupIconFile=..\assets\icons\windows\VolumeTools.ico
CloseApplications=force
RestartApplications=no
UsedUserAreasWarning=no

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Shortcuts:"; Flags: unchecked

[Files]
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "..\licenses\*.txt"; DestDir: "{app}\licenses"; Flags: ignoreversion
Source: "..\target\release\volume-tools.exe"; DestDir: "{app}"; DestName: "{#AppExeName}"; Flags: ignoreversion restartreplace uninsrestartdelete

Source: "..\target\release\volume-tools-asr.exe"; DestDir: "{app}"; Flags: ignoreversion restartreplace uninsrestartdelete
Source: "..\target\release\sherpa-onnx-c-api.dll"; DestDir: "{app}"; Flags: ignoreversion restartreplace uninsrestartdelete
Source: "..\target\inference\*.dll"; DestDir: "{app}"; Flags: ignoreversion restartreplace uninsrestartdelete
Source: "..\target\inference\ONNXRuntime-*.txt"; DestDir: "{app}\licenses"; Flags: ignoreversion

[InstallDelete]
Type: files; Name: "{app}\VolumeToolsRouter.exe"
Type: files; Name: "{app}\volume-tools-router.exe"
Type: files; Name: "{app}\VolumeToolsService.exe"
Type: files; Name: "{app}\volume-tools-service.exe"
Type: files; Name: "{app}\VolumeBoss.exe"
Type: files; Name: "{app}\VolumeBossConfigurator.exe"
Type: files; Name: "{app}\VolumeToolsConfigurator.exe"
Type: files; Name: "{app}\dubbing_service.py"

[Dirs]
Name: "{commonappdata}\Volume Tools"; Permissions: authusers-modify

[Icons]
Name: "{group}\Volume Tools"; Filename: "{app}\{#AppExeName}"
Name: "{autodesktop}\Volume Tools"; Filename: "{app}\{#AppExeName}"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "Volume Tools"; ValueData: """{app}\{#AppExeName}"""; Flags: uninsdeletevalue; Check: IsFreshInstall
Root: HKCU; Subkey: "Software\Volume Tools"; ValueType: dword; ValueName: "EngineEnabled"; ValueData: "1"; Flags: createvalueifdoesntexist
Root: HKCU; Subkey: "Software\Volume Tools"; ValueType: dword; ValueName: "VolumeFeatureEnabled"; ValueData: "1"; Flags: createvalueifdoesntexist
Root: HKCU; Subkey: "Software\Volume Tools"; ValueType: dword; ValueName: "AutomaticUpdates"; ValueData: "1"; Flags: createvalueifdoesntexist
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "Volume Tools Router"; Flags: deletevalue
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "Volume Boss"; Flags: deletevalue
Root: HKCU; Subkey: "Software\Volume Tools"; Flags: uninsdeletekey

[Run]
Filename: "{app}\{#AppExeName}"; Description: "Launch Volume Tools"; Flags: nowait postinstall skipifsilent runasoriginaluser
Filename: "{app}\{#AppExeName}"; Flags: nowait runasoriginaluser; Check: IsAutoUpdateRelaunch

[UninstallRun]
Filename: "{app}\{#AppExeName}"; Parameters: "--exit"; Flags: runhidden waituntilterminated; RunOnceId: "ExitVolumeTools"
Filename: "{app}\VolumeToolsRouter.exe"; Parameters: "--shutdown"; Flags: runhidden waituntilterminated skipifdoesntexist; RunOnceId: "StopRouter"
Filename: "{app}\VolumeToolsRouter.exe"; Parameters: "--restore-default"; Flags: runhidden waituntilterminated skipifdoesntexist; RunOnceId: "RestorePhysicalAudio"

[UninstallDelete]
Type: filesandordirs; Name: "{commonappdata}\Volume Tools"

[Code]
const
  WM_CLOSE_MSG = $0010;

var
  FirstInstall: Boolean;

function InitializeSetup(): Boolean;
var
  UninstallKey: String;
begin
  UninstallKey := 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{2BDC1CBC-D708-41E9-8E20-E12E7FAA5A91}_is1';
  FirstInstall := not RegKeyExists(HKLM64, UninstallKey) and
    not RegKeyExists(HKLM32, UninstallKey) and not RegKeyExists(HKCU, UninstallKey);
  Result := True;
end;

function IsFreshInstall(): Boolean;
begin
  Result := FirstInstall;
end;

// Leave unknown or modified files alone. Cleanup follows a verified user copy.
procedure MigrateModel(Name, Digest: String);
var
  SourcePath, TargetPath: String;
begin
  SourcePath := ExpandConstant('{app}\models\') + Name;
  TargetPath := ExpandConstant('{localappdata}\Volume Tools\models\') + Name;
  try
    if not FileExists(SourcePath) then Exit;
    if CompareText(GetSHA256OfFile(SourcePath), Digest) <> 0 then Exit;
    if not FileExists(TargetPath) then begin
      if not ForceDirectories(ExtractFileDir(TargetPath)) then Exit;
      if not FileCopy(SourcePath, TargetPath, True) then Exit;
    end;
    if CompareText(GetSHA256OfFile(TargetPath), Digest) = 0 then DeleteFile(SourcePath);
  except
    Log('Keeping existing model ' + Name);
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep <> ssPostInstall then Exit;
  MigrateModel('ggml-base.bin', '60ed5bc3dd14eea856493d334349b405782ddcaf0028d4b5df4088345fba2efe');
  MigrateModel('ggml-silero-v6.2.0.bin', '2aa269b785eeb53a82983a20501ddf7c1d9c48e33ab63a41391ac6c9f7fb6987');
  RemoveDir(ExpandConstant('{app}\models'));
end;

procedure PostCloseAllByClass(const ClassName: String);
var
  Wnd: HWND;
  PrevWnd: HWND;
  Attempts: Integer;
begin
  PrevWnd := 0;
  for Attempts := 1 to 8 do
  begin
    Wnd := FindWindowByClassName(ClassName);
    if (Wnd = 0) or (Wnd = PrevWnd) then
      Break;
    PostMessage(Wnd, WM_CLOSE_MSG, 0, 0);
    PrevWnd := Wnd;
    Sleep(50);
  end;
end;

procedure CloseRunningApps();
var
  Retries: Integer;
  HadTrayOrMutex: Boolean;
  ResultCode: Integer;
begin
  HadTrayOrMutex :=
    CheckForMutexes('Local\VolumeTools.SingleInstance.v1') or
    CheckForMutexes('Local\VolumeBoss.SingleInstance.v1') or
    (FindWindowByClassName('VolumeToolsTrayClass') <> 0) or
    (FindWindowByClassName('VolumeBossTrayClass') <> 0);

  PostCloseAllByClass('VolumeToolsTrayClass');
  PostCloseAllByClass('VolumeBossTrayClass');

  if HadTrayOrMutex then
  begin
    for Retries := 1 to 40 do
    begin
      if (not CheckForMutexes('Local\VolumeTools.SingleInstance.v1')) and
         (not CheckForMutexes('Local\VolumeBoss.SingleInstance.v1')) and
         (FindWindowByClassName('VolumeToolsTrayClass') = 0) and
         (FindWindowByClassName('VolumeBossTrayClass') = 0) then
        Break;
      Sleep(100);
    end;
  end;

  Sleep(250);
  if FileExists(ExpandConstant('{app}\VolumeToolsRouter.exe')) then
  begin
    Exec(ExpandConstant('{app}\VolumeToolsRouter.exe'), '--shutdown', '',
      SW_HIDE, ewWaitUntilTerminated, ResultCode);
    Sleep(300);
    Exec(ExpandConstant('{app}\VolumeToolsRouter.exe'), '--restore-default', '',
      SW_HIDE, ewWaitUntilTerminated, ResultCode);
  end;
end;

function IsAutoUpdateRelaunch(): Boolean;
begin
  Result := ExpandConstant('{param:AUTOUPDATE|0}') = '1';
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  CloseRunningApps();
  Result := '';
end;

function InitializeUninstall(): Boolean;
begin
  CloseRunningApps();
  Result := True;
end;

