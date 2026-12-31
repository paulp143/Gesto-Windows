#requires -Version 7.0
<#
.SYNOPSIS
    Installs, updates and removes Gesto with the finished setup file and checks what holds then.
.DESCRIPTION
    Meant for a fresh CI runner. It refuses to run where Gesto or its settings already exist.
#>
param(
    [Parameter(Mandatory)] [string] $Setup,
    [Parameter(Mandatory)] [ValidateSet('x64', 'arm64')] [string] $Architecture
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$Setup = (Resolve-Path $Setup).Path
$App = Join-Path $env:LOCALAPPDATA 'Programs\Gesto'
$Gesto = Join-Path $App 'gesto.exe'
# Where gesto-update.exe puts the setup file, see crates/gesto-update/src/setup.rs.
$UpdateFolder = Join-Path ([IO.Path]::GetTempPath()) 'Gesto-Update'
$SettingsProgram = Join-Path $App 'gesto-settings.exe'
$UpdateProgram = Join-Path $App 'gesto-update.exe'
$Data = Join-Path $env:APPDATA 'Gesto'
$settings = Join-Path $Data 'settings.json'
$Menu = [Environment]::GetFolderPath('Programs')
$RunKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$UninstallKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{5D9F3A73-9210-4A69-95AA-DEEAFCEF4F92}_is1'
$Log = ''
$Runs = 0
$Command = '"{0}"' -f $Gesto

Add-Type -Namespace Gesto -Name Native -MemberDefinition @'
[DllImport("user32.dll", CharSet = CharSet.Unicode)]
public static extern IntPtr FindWindow(string className, string title);
[DllImport("user32.dll", CharSet = CharSet.Unicode)]
public static extern bool PostMessage(IntPtr window, uint message, IntPtr wParam, IntPtr lParam);
'@

function Assert([bool] $Condition, [string] $Text) {
    if (-not $Condition) { throw "FAILED: $Text" }
    Write-Host "ok: $Text"
}
function Wait-Until([scriptblock] $Condition, [string] $Text) {
    $deadline = [DateTime]::Now.AddSeconds(30)
    while (-not (& $Condition)) {
        if ([DateTime]::Now -gt $deadline) { throw "FAILED within 30 s: $Text" }
        Start-Sleep -Milliseconds 200
    }
    Write-Host "ok: $Text"
}
# Not Start-Process -Wait: it would also wait for the Gesto that setup starts.
function Invoke-Program([string] $Path, [string[]] $Extra = @()) {
    # A log of its own: the uninstaller may still hold the last one for a moment.
    $script:Runs++
    $script:Log = Join-Path ([IO.Path]::GetTempPath()) "gesto-setup-$Runs.log"
    $arguments = @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/LOG=`"$Log`"") + $Extra
    $process = Start-Process -FilePath $Path -ArgumentList $arguments -PassThru
    $null = $process.Handle # keeps the exit code readable
    if (-not $process.WaitForExit(120000)) { $process.Kill(); throw "FAILED: $Path did not end" }
    return $process.ExitCode
}
# The tray window exists only once Gesto has started completely.
function Test-GestoWindow { [Gesto.Native]::FindWindow('GestoTray', [NullString]::Value) -ne [IntPtr]::Zero }
function Test-SettingsWindow { [Gesto.Native]::FindWindow('Window Class', 'Gesto Settings') -ne [IntPtr]::Zero }
function Start-Gesto {
    Start-Process $Gesto
    Wait-Until { Test-GestoWindow } 'Gesto runs'
}
function Close-Window([IntPtr] $Window) {
    # WM_CLOSE
    $null = [Gesto.Native]::PostMessage($Window, 0x10, [IntPtr]::Zero, [IntPtr]::Zero)
}
function Stop-Gesto {
    Close-Window ([Gesto.Native]::FindWindow('GestoTray', [NullString]::Value))
    Wait-Until { -not (Get-Process gesto -ErrorAction Ignore) } 'Gesto has ended'
}
# Empty as long as the file or the field is missing, or the file is just being replaced.
function Get-Setting([string] $Name) {
    try { $file = Get-Content -Raw -LiteralPath $settings | ConvertFrom-Json } catch { return }
    $field = $file.PSObject.Properties[$Name]
    if ($field) { $field.Value }
}

# Runs setup the way gesto-update.exe does, only without any window.
function Invoke-Update {
    $null = New-Item -ItemType Directory -Force $UpdateFolder
    $copy = Join-Path $UpdateFolder (Split-Path $Setup -Leaf)
    Copy-Item $Setup $copy
    Invoke-Program $copy '/SP-', '/NOCANCEL', '/GestoUpdate=1'
}

function Get-Autostart {
    if (Test-Path $RunKey) { (Get-Item $RunKey).GetValue('Gesto') }
}
function Get-Machine([string] $Path) {
    $bytes = [IO.File]::ReadAllBytes($Path)
    [BitConverter]::ToUInt16($bytes, [BitConverter]::ToInt32($bytes, 0x3C) + 4)
}
function Remove-Gesto {
    Assert ((Invoke-Program (Join-Path $App 'unins000.exe')) -eq 0) 'the uninstaller succeeds'
    # It deletes itself shortly after its exit code is known.
    Wait-Until { -not (Test-Path $App) } 'the program folder is gone'
    Assert (-not (Test-Path $UninstallKey)) 'Windows no longer lists Gesto'
    Assert (@(Get-ChildItem $Menu -Filter 'Gesto*.lnk').Count -eq 0) 'the start menu is clean'
}

foreach ($path in $App, $Data, $UninstallKey) {
    if (Test-Path $path) { throw "Gesto is already here: $path" }
}
if ((Get-Autostart) -or (Get-Process gesto, gesto-settings, gesto-update -ErrorAction Ignore)) {
    throw 'Gesto already runs or starts at login'
}

try {
    Write-Host '--- first installation'
    # Setup pads its version texts with spaces.
    $version = (Get-Item $Setup).VersionInfo.ProductVersion.Trim()
    # Settings hold the version with three numbers, Windows may show four.
    $release = ([Version] $version).ToString(3)
    Assert ((Invoke-Program $Setup) -eq 0) 'the installation succeeds'
    $machine = @{ x64 = 0x8664; arm64 = 0xAA64 }[$Architecture]
    foreach ($program in $Gesto, $SettingsProgram, $UpdateProgram) {
        Assert ((Get-Machine $program) -eq $machine) "$program is built for $Architecture"
        Assert ((Get-Item $program).VersionInfo.ProductVersion -eq $version) "$program has version $version"
    }
    foreach ($name in 'LICENSE.txt', 'THIRD-PARTY-LICENSES.txt', 'RUST-LIBRARY-LICENSES.html') {
        Assert (Test-Path (Join-Path $App $name)) "$name is there"
    }
    Assert ($null -eq (Get-Autostart)) 'autostart is off'
    $shell = New-Object -ComObject WScript.Shell
    $links = @{ 'Gesto.lnk' = $Gesto; 'Gesto Settings.lnk' = $SettingsProgram }
    foreach ($name in $links.Keys) {
        $link = Join-Path $Menu $name
        # CreateShortcut would also accept a missing file.
        Assert ((Test-Path $link) -and $shell.CreateShortcut($link).TargetPath -eq $links[$name]) "the start menu has $name"
    }
    Write-Host '--- the first start shows the tutorial once'
    Start-Gesto
    Wait-Until { Test-SettingsWindow } 'the tutorial opens'
    Wait-Until { (Get-Setting 'releaseNotesSeen') -eq $release } 'the notes of this version count as seen'
    Assert (-not (Get-Setting 'tutorialFinished')) 'the tutorial is not finished'
    # Closing the window skips the tutorial.
    Close-Window ([Gesto.Native]::FindWindow('Window Class', 'Gesto Settings'))
    Wait-Until { -not (Get-Process gesto-settings -ErrorAction Ignore) } 'the settings window is closed'
    Assert (Get-Setting 'tutorialFinished') 'the tutorial is finished'
    Stop-Gesto
    Start-Gesto
    Start-Sleep -Seconds 3
    Assert (-not (Test-SettingsWindow)) 'nothing opens at the second start'
    Stop-Gesto

    Write-Host '--- update while both programs run, autostart off'
    $null = New-Item -ItemType Directory -Force $Data
    $text = '{"gesturesEnabled": true, "releaseNotesSeen": "' + $release + '"}'
    Set-Content -LiteralPath $settings -Value $text -NoNewline
    $old = [DateTime]::new(2001, 1, 1)
    foreach ($program in $Gesto, $SettingsProgram, $UpdateProgram) { (Get-Item $program).LastWriteTime = $old }
    Start-Gesto
    $before = (Get-Process gesto).Id
    Start-Process $SettingsProgram
    Wait-Until { Test-SettingsWindow } 'the settings window is open'
    Assert ((Invoke-Program $Setup) -eq 0) 'the update succeeds'
    Wait-Until { Test-GestoWindow } 'Gesto runs again'
    Assert ((Get-Process gesto).Id -ne $before) 'it is a new process'
    Assert (-not (Get-Process gesto-settings -ErrorAction Ignore)) 'the settings window is closed'
    Assert (-not (Get-Process gesto-update -ErrorAction Ignore)) 'no update check runs while it is switched off'
    foreach ($program in $Gesto, $SettingsProgram, $UpdateProgram) {
        Assert ((Get-Item $program).LastWriteTime -ne $old) "$program was replaced"
    }
    Assert ($null -eq (Get-Autostart)) 'autostart is still off'
    Assert ((Get-Content -Raw $settings) -eq $text) 'the settings are unchanged'

    Assert ((Get-ItemProperty $UninstallKey).InstallLocation.TrimEnd('\') -eq $App) 'Windows knows the folder'
    Assert (-not (Get-Process gesto-update -ErrorAction Ignore)) 'an update by hand does not start the helper'

    Write-Host '--- update as gesto-update.exe starts it'
    $before = (Get-Process gesto).Id
    Assert ((Invoke-Update) -eq 0) 'the update succeeds'
    Wait-Until { Test-GestoWindow } 'Gesto runs again'
    Assert ((Get-Process gesto).Id -ne $before) 'it is a new process'
    Wait-Until { -not (Test-Path $UpdateFolder) } 'the setup file is gone'
    Wait-Until { -not (Get-Process gesto-update -ErrorAction Ignore) } 'the helper has ended'
    Assert ((Get-Content -Raw $settings) -eq $text) 'the settings are unchanged'
    Assert ($null -eq (Get-Autostart)) 'autostart is still off'

    Write-Host '--- the same without a running Gesto'
    Stop-Process -Name gesto
    Wait-Until { -not (Get-Process gesto -ErrorAction Ignore) } 'Gesto has ended'
    Assert ((Invoke-Update) -eq 0) 'the update succeeds'
    Wait-Until { Test-GestoWindow } 'Gesto runs'
    Wait-Until { -not (Test-Path $UpdateFolder) } 'the setup file is gone'

    Write-Host '--- removal while Gesto runs, with an entry of somebody else'
    if (-not (Test-Path $RunKey)) { $null = New-Item $RunKey }
    $foreign = '"C:\Other\other.exe"'
    Set-ItemProperty $RunKey -Name Gesto -Value $foreign
    Remove-Gesto
    Assert ((Get-Autostart) -eq $foreign) 'the entry of somebody else stays'
    Assert (Test-Path $settings) 'the settings stay'
    Remove-ItemProperty $RunKey -Name Gesto

    Write-Host '--- installation in German with autostart, update in English'
    Assert ((Invoke-Program $Setup '/TASKS=autostart', '/LANG=de') -eq 0) 'the installation succeeds'
    Assert (Test-Path (Join-Path $Menu 'Gesto-Einstellungen.lnk')) 'the start menu is German'
    Assert ((Get-Autostart) -ceq $Command) 'the entry is the one Gesto writes'
    Assert ((Get-Item $RunKey).GetValueKind('Gesto') -eq 'String') 'it is a plain string'
    Assert ((Invoke-Program $Setup) -eq 0) 'the update succeeds'
    Assert ((Get-Autostart) -ceq $Command) 'the update keeps the entry'
    Assert (-not (Test-Path (Join-Path $Menu 'Gesto-Einstellungen.lnk'))) 'the German entry is gone'
    Assert (Test-Path (Join-Path $Menu 'Gesto Settings.lnk')) 'the English entry is there'
    # What turning it off in Gesto does.
    Remove-ItemProperty $RunKey -Name Gesto
    Assert ((Invoke-Program $Setup) -eq 0) 'the next update succeeds'
    Assert ($null -eq (Get-Autostart)) 'the update does not turn autostart on again'
    Set-ItemProperty $RunKey -Name Gesto -Value $Command

    Write-Host '--- the settings window cannot be closed'
    Start-Gesto
    # A mutex without a window stands for a settings window that does not react.
    $mutex = [Threading.Mutex]::new($false, 'Local\Gesto.Settings.SingleInstance')
    $before = (Get-Process gesto).Id
    Assert ((Invoke-Program $Setup) -eq 7) 'the update stops'
    Wait-Until { Test-GestoWindow } 'Gesto runs again after the failed update'
    Assert ((Get-Process gesto).Id -ne $before) 'it is a new process'
    Assert ((Invoke-Update) -eq 7) 'the update of the helper stops as well'
    Wait-Until { Test-GestoWindow } 'Gesto runs again after the failed update of the helper'
    Wait-Until { -not (Test-Path $UpdateFolder) } 'the setup file is gone after the failure'
    Wait-Until { [Gesto.Native]::FindWindow('#32770', 'Gesto') -ne [IntPtr]::Zero } 'the user is told'
    # Nobody can answer the question here.
    Stop-Process -Name gesto-update
    Wait-Until { -not (Get-Process gesto-update -ErrorAction Ignore) } 'the helper has ended'
    $before = (Get-Process gesto).Id
    Assert ((Invoke-Program (Join-Path $App 'unins000.exe')) -ne 0) 'the removal stops'
    Wait-Until { Test-GestoWindow } 'Gesto runs again after the failed removal'
    Assert ((Get-Process gesto).Id -ne $before) 'it is a new process'
    Assert ((Test-Path $Gesto) -and (Test-Path $SettingsProgram) -and (Test-Path $UpdateProgram) -and (Test-Path $UninstallKey)) 'nothing was removed'
    Assert ((Get-Autostart) -ceq $Command) 'autostart is still on'
    $mutex.Dispose()

    Write-Host '--- removal with autostart'
    Remove-Gesto
    Assert ($null -eq (Get-Autostart)) 'autostart is gone'
} catch {
    if ($Log -and (Test-Path $Log)) { Get-Content $Log -Tail 60 | Write-Host }
    throw
}
