; Builds the setup file for x64 and Arm64. Called by ci.yml:
;   ISCC /DAppVersion=X.Y.Z /DPrograms=<folder with x64 and arm64> /O<output folder> gesto.iss
#ifndef AppVersion
  #error AppVersion is missing
#endif
#ifndef Programs
  #error Programs is missing
#endif
#define RunKey "Software\Microsoft\Windows\CurrentVersion\Run"

[Setup]
; Never change the ID: Windows and later versions find the installation by it.
AppId={{5D9F3A73-9210-4A69-95AA-DEEAFCEF4F92}
AppName=Gesto
AppVersion={#AppVersion}
AppPublisher=paulp143
AppPublisherURL=https://github.com/paulp143/Gesto-Windows
AppUpdatesURL=https://github.com/paulp143/Gesto-Windows/releases
VersionInfoVersion={#AppVersion}
OutputBaseFilename=Gesto-Setup-{#AppVersion}
SetupIconFile=..\crates\gesto\icons\gesto.ico
WizardStyle=modern dynamic
UninstallDisplayName=Gesto
UninstallDisplayIcon={app}\gesto.exe
PrivilegesRequired=lowest
ArchitecturesAllowed=x64os arm64
ArchitecturesInstallIn64BitMode=x64os arm64
; Windows 11
MinVersion=10.0.22000
DefaultDirName={autopf}\Gesto
DisableDirPage=yes
DisableProgramGroupPage=yes
; The language follows Windows every time. English comes first: it is the fallback.
ShowLanguageDialog=no
UsePreviousLanguage=no
; The only task belongs to the first installation, see [Tasks].
UsePreviousTasks=no
; The code below closes both programs itself.
CloseApplications=no
RestartApplications=no

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "de"; MessagesFile: "compiler:Languages\German.isl"

[CustomMessages]
en.SettingsName=Gesto Settings
de.SettingsName=Gesto-Einstellungen
en.Autostart=Launch at login
de.Autostart=Bei Anmeldung starten
en.Elevated=Please start the setup normally, not as administrator. Gesto is installed only for you and should not run with administrator rights.
de.Elevated=Bitte das Setup normal starten, nicht als Administrator. Gesto wird nur für dich installiert und soll nicht mit Administratorrechten laufen.
en.CannotClose=Gesto could not be closed. It may be running as administrator, or a message from Gesto may still be open. Quit Gesto from its icon in the notification area, close the settings window and try again.
de.CannotClose=Gesto konnte nicht geschlossen werden. Vielleicht läuft es als Administrator, oder eine Meldung von Gesto ist noch offen. Bitte Gesto über das Symbol im Infobereich beenden, das Einstellungsfenster schließen und es noch einmal versuchen.
en.DeleteSettings=Delete the settings as well?%n%nThe folder %1 with all gestures, shortcuts and profiles would be lost. “No” keeps it for a later installation.
de.DeleteSettings=Auch die Einstellungen löschen?%n%nDer Ordner %1 mit allen Gesten, Kürzeln und Profilen geht dann verloren. „Nein“ behält ihn für eine spätere Installation.
en.SettingsNotDeleted=The folder %1 could not be deleted completely.
de.SettingsNotDeleted=Der Ordner %1 konnte nicht vollständig gelöscht werden.

[Tasks]
; An update leaves the entry as it is, on or off.
Name: "autostart"; Description: "{cm:Autostart}"; Flags: unchecked; Check: IsFirstInstallation

[InstallDelete]
; The name depends on the language, which may have changed since the last installation.
Type: files; Name: "{autoprograms}\Gesto Settings.lnk"
Type: files; Name: "{autoprograms}\Gesto-Einstellungen.lnk"

[Files]
; ignoreversion: otherwise a file of the same version would not be replaced.
Source: "{#Programs}\x64\gesto.exe"; DestDir: "{app}"; Flags: ignoreversion; Check: IsX64OS
Source: "{#Programs}\x64\gesto-settings.exe"; DestDir: "{app}"; Flags: ignoreversion; Check: IsX64OS
Source: "{#Programs}\x64\gesto-update.exe"; DestDir: "{app}"; Flags: ignoreversion; Check: IsX64OS
Source: "{#Programs}\arm64\gesto.exe"; DestDir: "{app}"; Flags: ignoreversion; Check: IsArm64
Source: "{#Programs}\arm64\gesto-settings.exe"; DestDir: "{app}"; Flags: ignoreversion; Check: IsArm64
Source: "{#Programs}\arm64\gesto-update.exe"; DestDir: "{app}"; Flags: ignoreversion; Check: IsArm64
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "{#Programs}\THIRD-PARTY-LICENSES.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Programs}\RUST-LIBRARY-LICENSES.html"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Gesto"; Filename: "{app}\gesto.exe"
Name: "{autoprograms}\{cm:SettingsName}"; Filename: "{app}\gesto-settings.exe"

[Registry]
; Exactly what crates/gesto/src/autostart.rs writes. The uninstaller removes it in RemoveAutostart.
Root: HKCU; Subkey: "{#RunKey}"; ValueType: string; ValueName: "Gesto"; ValueData: """{app}\gesto.exe"""; Tasks: autostart

[Run]
Filename: "{app}\gesto.exe"; Description: "{cm:LaunchProgram,Gesto}"; Flags: nowait postinstall skipifsilent; Check: not WasRunning

[Code]
const
  // The names in crates/gesto/src/daemon.rs and settings_process.rs.
  GestoMutex = 'Local\Gesto.SingleInstance';
  SettingsMutex = 'Local\Gesto.Settings.SingleInstance';
  // The name in crates/gesto-update/src/main.rs.
  UpdateMutex = 'Local\Gesto.Update.Running';
  UninstallKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{5D9F3A73-9210-4A69-95AA-DEEAFCEF4F92}_is1';
  SYNCHRONIZE = $00100000;
  ERROR_ACCESS_DENIED = 5;
  WM_CLOSE = $0010;
  TOKEN_QUERY = $0008;
  TokenElevationType = 18;
  TokenElevationTypeFull = 2;

var
  FirstInstallation: Boolean;
  GestoWasRunning: Boolean;
  GestoPath: String;
  // Started by gesto-update.exe, see crates/gesto-update/src/setup.rs.
  IsUpdate: Boolean;
  Installed: Boolean;
  InstallStarted: Boolean;
  UpdateHelper: String;

function OpenMutex(Access: LongWord; Inherit: BOOL; Name: String): LongWord;
external 'OpenMutexW@kernel32.dll stdcall';
function CloseHandle(Handle: LongWord): BOOL;
external 'CloseHandle@kernel32.dll stdcall';
function FindWindow(ClassName, Title: String): HWND;
external 'FindWindowW@user32.dll stdcall';
function GetCurrentProcess: LongWord;
external 'GetCurrentProcess@kernel32.dll stdcall';
function OpenProcessToken(Process, Access: LongWord; var Token: LongWord): BOOL;
external 'OpenProcessToken@advapi32.dll stdcall';
function GetTokenInformation(Token: LongWord; InfoClass: Integer; var Info: Integer;
  Length: LongWord; var Needed: LongWord): BOOL;
external 'GetTokenInformation@advapi32.dll stdcall';

// Whether the user chose "Run as administrator". Without UAC, as on the CI runners, there is no such
// choice, and all programs have the same rights.
function IsElevatedByUser: Boolean;
var
  Token, Needed: LongWord;
  Kind: Integer;
begin
  Result := False;
  if not OpenProcessToken(GetCurrentProcess, TOKEN_QUERY, Token) then
    Exit;
  if GetTokenInformation(Token, TokenElevationType, Kind, 4, Needed) then
    Result := Kind = TokenElevationTypeFull;
  CloseHandle(Token);
end;

function WasRunning: Boolean;
begin
  Result := GestoWasRunning;
end;

// CheckForMutexes would miss a program that runs as administrator: its mutex may refuse access.
function IsRunning(const Mutex: String): Boolean;
var
  Handle: LongWord;
begin
  Handle := OpenMutex(SYNCHRONIZE, False, Mutex);
  if Handle <> 0 then begin
    CloseHandle(Handle);
    Result := True;
  end else
    Result := DLLGetLastError() = ERROR_ACCESS_DENIED;
end;

// Remembers a running Gesto, for StartGestoAgain. Only the installed Gesto is started again.
// Not reset: after a failed attempt the user may try again with Gesto already closed.
procedure RememberGesto;
begin
  if IsRunning(GestoMutex) then begin
    GestoWasRunning := True;
    GestoPath := ExpandConstant('{app}\gesto.exe');
  end;
end;

// If Gesto still runs, the second instance ends at once. An uninstaller started as administrator
// would pass its rights on to Gesto, so it leaves Gesto closed. After an update that the user
// started in the settings window, Gesto runs in any case.
procedure StartGestoAgain;
var
  ResultCode: Integer;
begin
  if (GestoWasRunning or (IsUpdate and Installed)) and not IsElevatedByUser and FileExists(GestoPath) then
    Exec(GestoPath, '', '', SW_SHOWNORMAL, ewNoWait, ResultCode);
end;

// Lets gesto-update.exe delete the setup file and report a failure. It waits until this setup has
// ended. After a failure it is the program that is installed at the time, which knows the same call.
procedure FinishUpdate;
var
  Parameters: String;
  ResultCode: Integer;
begin
  if not IsUpdate or IsElevatedByUser or not FileExists(UpdateHelper) then
    Exit;
  if Installed then
    Parameters := 'finish ok'
  else if InstallStarted then
    Parameters := 'finish incomplete'
  else
    Parameters := 'finish failed';
  Exec(UpdateHelper, Parameters, '', SW_SHOWNORMAL, ewNoWait, ResultCode);
end;

function AnyRuns: Boolean;
begin
  Result := IsRunning(GestoMutex) or IsRunning(SettingsMutex) or IsRunning(UpdateMutex);
end;

procedure AskToClose(const Window: HWND);
begin
  if Window <> 0 then
    PostMessage(Window, WM_CLOSE, 0, 0);
end;

// Asks both programs to close and waits up to ten seconds. Nothing is forced. gesto-update.exe ends
// by itself when the program that started it does.
function ClosePrograms: Boolean;
var
  Attempt: Integer;
begin
  Result := not AnyRuns;
  Attempt := 0;
  while not Result and (Attempt < 20) do begin
    AskToClose(FindWindowByClassName('GestoTray'));
    // The titles in crates/gesto-settings/src/texts.rs. The class is that of every winit window.
    AskToClose(FindWindow('Window Class', 'Gesto-Einstellungen'));
    AskToClose(FindWindow('Window Class', 'Gesto Settings'));
    Sleep(500);
    Attempt := Attempt + 1;
    Result := not AnyRuns;
    // A process ends a moment after it has released its mutex.
    if Result then
      Sleep(500);
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  RememberGesto;
  if not ClosePrograms then
    Result := CustomMessage('CannotClose');
end;

// Also called after a failure, so that Gesto is not left closed.
procedure DeinitializeSetup;
begin
  StartGestoAgain;
  FinishUpdate;
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  // The new files are written from ssInstall on. Only ssPostInstall says that all of them are in place.
  if CurStep = ssInstall then
    InstallStarted := True;
  if CurStep = ssPostInstall then
    Installed := True;
end;


function IsFirstInstallation: Boolean;
begin
  Result := FirstInstallation;
end;

function InitializeSetup: Boolean;
begin
  // Setup would start Gesto with administrator rights, from a folder that every program of the user
  // can write to.
  if IsElevatedByUser then begin
    SuppressibleMsgBox(CustomMessage('Elevated'), mbError, MB_OK, IDOK);
    Result := False;
    Exit;
  end;
  FirstInstallation := not RegKeyExists(HKCU, UninstallKey);
  // {app} is not known before the files are prepared, but a failure may come earlier.
  IsUpdate := (ExpandConstant('{param:GestoUpdate|0}') = '1')
    and RegQueryStringValue(HKCU, UninstallKey, 'InstallLocation', UpdateHelper);
  if IsUpdate then begin
    GestoPath := AddBackslash(UpdateHelper) + 'gesto.exe';
    UpdateHelper := AddBackslash(UpdateHelper) + 'gesto-update.exe';
  end;
  Result := True;
end;

// An entry that starts something else is not ours and stays.
procedure RemoveAutostart;
var
  Command: String;
begin
  if RegQueryStringValue(HKCU, '{#RunKey}', 'Gesto', Command)
    and SameText(Command, '"' + ExpandConstant('{app}\gesto.exe') + '"') then
    RegDeleteValue(HKCU, '{#RunKey}', 'Gesto');
end;

procedure OfferToDeleteSettings;
var
  Folder: String;
begin
  Folder := ExpandConstant('{userappdata}\Gesto');
  if UninstallSilent or not DirExists(Folder) then
    Exit;
  if MsgBox(FmtMessage(CustomMessage('DeleteSettings'), [Folder]), mbConfirmation,
    MB_YESNO or MB_DEFBUTTON2) <> IDYES then
    Exit;
  if not DelTree(Folder, True, True, True) then
    MsgBox(FmtMessage(CustomMessage('SettingsNotDeleted'), [Folder]), mbError, MB_OK);
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  case CurUninstallStep of
    // The user has confirmed, and nothing has been removed yet.
    usAppMutexCheck:
      begin
        RememberGesto;
        if not ClosePrograms then begin
          SuppressibleMsgBox(CustomMessage('CannotClose'), mbError, MB_OK, IDOK);
          StartGestoAgain;
          Abort;
        end;
      end;
    usUninstall:
      RemoveAutostart;
    usPostUninstall:
      OfferToDeleteSettings;
  end;
end;
