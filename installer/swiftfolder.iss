; ISCC /DSourceExe=<absolute exe path> /O<output directory> installer\swiftfolder.iss
#ifndef SourceExe
  #error Pass /DSourceExe=<path to SwiftFolder.exe>
#endif
#ifndef AppVersion
  #define AppVersion "0.12.6"
#endif

[Setup]
AppId={{74A47CE4-6133-4DF0-BDBB-B4A0C106835C}
AppName=SwiftFolder
AppVersion={#AppVersion}
AppPublisher=SwiftFolder contributors
AppPublisherURL=https://github.com/sbvxcdeqw1/SwiftFolder
AppSupportURL=https://github.com/sbvxcdeqw1/SwiftFolder/issues
AppUpdatesURL=https://github.com/sbvxcdeqw1/SwiftFolder/releases
DefaultDirName={localappdata}\Programs\SwiftFolder
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
OutputBaseFilename=SwiftFolder-setup
SetupIconFile=..\crates\app\assets\brand\arke.ico
UninstallDisplayIcon={app}\SwiftFolder.exe
VersionInfoVersion={#AppVersion}
VersionInfoProductName=SwiftFolder
VersionInfoDescription=SwiftFolder Setup
WizardStyle=modern dynamic
Compression=lzma2/max
SolidCompression=yes
CloseApplications=yes
CloseApplicationsFilter=SwiftFolder.exe
RestartApplications=no

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "ru"; MessagesFile: "compiler:Languages\Russian.isl"

[Files]
Source: "{#SourceExe}"; DestDir: "{app}"; DestName: "SwiftFolder.exe"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"

[Icons]
Name: "{userprograms}\SwiftFolder"; Filename: "{app}\SwiftFolder.exe"; WorkingDir: "{app}"; AppUserModelID: "SwiftFolder.App"
Name: "{userdesktop}\SwiftFolder"; Filename: "{app}\SwiftFolder.exe"; WorkingDir: "{app}"; AppUserModelID: "SwiftFolder.App"

[Run]
Filename: "{app}\SwiftFolder.exe"; Parameters: "--from-setup"; Description: "{cm:LaunchProgram,SwiftFolder}"; Flags: nowait postinstall skipifsilent runasoriginaluser
Filename: "{app}\SwiftFolder.exe"; Parameters: "--after-update 0"; Check: RelaunchAfterUpdate; Flags: nowait runasoriginaluser
Filename: "{app}\SwiftFolder.exe"; Parameters: "--from-setup --background"; Check: ResumeInBackground; Flags: nowait runasoriginaluser

[Code]
function LaunchRequested: Boolean;
begin
  Result := WizardSilent and (Pos('/LAUNCH', Uppercase(GetCmdTail)) > 0);
end;

function ResumeInBackground: Boolean;
begin
  Result := LaunchRequested and (Pos('/BACKGROUND', Uppercase(GetCmdTail)) > 0);
end;

function RelaunchAfterUpdate: Boolean;
begin
  Result := LaunchRequested and not ResumeInBackground;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Exe: String;
  Code: Integer;
begin
  Result := '';
  Exe := ExpandConstant('{app}\SwiftFolder.exe');
  if FileExists(Exe) then
    Exec(Exe, '--quit', ExpandConstant('{app}'), SW_HIDE, ewWaitUntilTerminated, Code);
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
var
  Exe, Params: String;
  Code: Integer;
begin
  if Step = usUninstall then
  begin
    Exe := ExpandConstant('{app}\SwiftFolder.exe');
    Params := '--uninstall --quiet';
    if Pos('/REMOVESETTINGS', Uppercase(GetCmdTail)) = 0 then
      Params := Params + ' --keep-settings';
    if FileExists(Exe) then
      Exec(Exe, Params, ExpandConstant('{app}'), SW_HIDE, ewWaitUntilTerminated, Code);
  end;
end;
