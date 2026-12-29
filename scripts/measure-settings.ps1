#requires -Version 5.1
<#
.SYNOPSIS
    Measures the settings window: start time, memory and size of the program.

.DESCRIPTION
    One start that is not counted, then five that are. A start is measured from the start of the
    process until its window is visible. egui shows the window only after it has painted the first
    frame, so that is the moment the user sees it. Memory is read three seconds later.

    The window library also creates a helper window that counts as visible but shows nothing. It is
    recognized by its class name and left out.

    These are starts with a warm disk cache, not starts after a reboot. The script ends only the
    processes it started itself. The table goes to standard output as Markdown.

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File .\measure-settings.ps1 -Program .\gesto-settings.exe
#>
param(
    [Parameter(Mandatory = $true)] [string] $Program
)

$ErrorActionPreference = 'Stop'
$Runs = 5
$TimeoutSeconds = 30
$SettleSeconds = 3
$MaximumStartMilliseconds = 500
$MaximumProgramBytes = 10MB

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;

public static class GestoWindows
{
    private delegate bool Callback(IntPtr window, IntPtr parameter);

    [StructLayout(LayoutKind.Sequential)]
    private struct Rectangle { public int Left; public int Top; public int Right; public int Bottom; }

    [DllImport("user32.dll")]
    private static extern bool EnumWindows(Callback callback, IntPtr parameter);
    [DllImport("user32.dll")]
    private static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
    [DllImport("user32.dll")]
    private static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern int GetClassName(IntPtr window, StringBuilder name, int length);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern int GetWindowTextLength(IntPtr window);
    [DllImport("user32.dll")]
    private static extern bool GetWindowRect(IntPtr window, out Rectangle rectangle);

    public static bool HasWindow(int process)
    {
        bool found = false;
        EnumWindows(delegate(IntPtr window, IntPtr parameter)
        {
            uint owner;
            GetWindowThreadProcessId(window, out owner);
            if (owner != (uint)process || !IsWindowVisible(window)) return true;
            StringBuilder name = new StringBuilder(256);
            GetClassName(window, name, name.Capacity);
            if (name.ToString() == "Winit Thread Event Target") return true;
            Rectangle rectangle;
            if (GetWindowTextLength(window) == 0 || !GetWindowRect(window, out rectangle)) return true;
            if (rectangle.Right - rectangle.Left <= 200) return true;
            found = true;
            return false;
        }, IntPtr.Zero);
        return found;
    }
}
'@

function Get-Median([double[]] $Values) {
    $sorted = @($Values | Sort-Object)
    return $sorted[[int][Math]::Floor($sorted.Count / 2)]
}

function Measure-Start([string] $Path) {
    $process = Start-Process -FilePath $Path -PassThru
    try {
        $deadline = [DateTime]::Now.AddSeconds($TimeoutSeconds)
        $start = $null
        while ([DateTime]::Now -lt $deadline) {
            if ($process.HasExited) {
                throw "the program ended with code $($process.ExitCode) before it showed a window"
            }
            if ([GestoWindows]::HasWindow($process.Id)) {
                $start = ([DateTime]::Now - $process.StartTime).TotalMilliseconds
                break
            }
            Start-Sleep -Milliseconds 5
        }
        if ($null -eq $start) {
            throw "no window within $TimeoutSeconds seconds"
        }
        Start-Sleep -Seconds $SettleSeconds
        $process.Refresh()
        if ($process.HasExited) {
            throw "the program ended with code $($process.ExitCode) after it showed a window"
        }
        return [pscustomobject] @{
            Start = $start
            Private = [double] $process.PrivateMemorySize64
            WorkingSet = [double] $process.WorkingSet64
        }
    } finally {
        # Nothing is lost: the script changes no setting, and the window saves at once.
        if (-not $process.HasExited) {
            $process.Kill()
            [void] $process.WaitForExit(5000)
        }
    }
}

Write-Output '## Settings window'
Write-Output ''
try {
    $path = (Resolve-Path -LiteralPath $Program).Path
    $size = (Get-Item -LiteralPath $path).Length
    [void] (Measure-Start $path)
    $results = @()
    for ($run = 1; $run -le $Runs; $run++) {
        $results += Measure-Start $path
    }
    $start = Get-Median ($results | ForEach-Object { $_.Start })
    $private = Get-Median ($results | ForEach-Object { $_.Private })
    $workingSet = Get-Median ($results | ForEach-Object { $_.WorkingSet })
    $startResult = if ($start -le $MaximumStartMilliseconds) { 'ok' } else { 'OVER THE LIMIT' }
    $sizeResult = if ($size -le $MaximumProgramBytes) { 'ok' } else { 'OVER THE LIMIT' }

    Write-Output '| | Median | Limit | Result |'
    Write-Output '|---|---:|---:|---|'
    Write-Output ('| Start | {0:N0} ms | {1} ms | {2} |' -f $start, $MaximumStartMilliseconds, $startResult)
    Write-Output ('| Private bytes | {0:N1} MB | | |' -f ($private / 1MB))
    Write-Output ('| Working set | {0:N1} MB | | |' -f ($workingSet / 1MB))
    Write-Output ('| Program | {0:N2} MB | {1} MB | {2} |' -f ($size / 1MB), ($MaximumProgramBytes / 1MB), $sizeResult)
    Write-Output ''
    Write-Output "Warm disk cache, one start not counted, $Runs measured."
} catch {
    Write-Output "**FAILED:** $($_.Exception.Message)"
}
