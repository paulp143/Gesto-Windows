#requires -Version 5.1
<#
.SYNOPSIS
    Measures the two settings prototypes: start time, memory and executable size.

.DESCRIPTION
    Each prototype gets one discarded warm-up start, then five measured starts. A start records
    the time from the process start until its main window is visible, then the private bytes and
    the working set three seconds later, and the size of the executable. The script closes only
    the processes it started. A process that exits, or shows no window within 30 seconds, is
    reported as FAILED.

    These are warm-disk starts: the executables stay in the disk cache between the runs. They are
    not starts after a reboot, which take longer.

    Limits: start up to 500 ms, private bytes up to 100 MB, executable up to 10 MB, where
    1 MB is 1024 * 1024 bytes. Medians are shown.

    The Markdown table goes to standard output. The script exits with 0 even when a prototype
    fails, so that the table with the FAILED row still reaches the step summary.
#>
param(
    [Parameter(Mandatory = $true)] [string] $Egui,
    [Parameter(Mandatory = $true)] [string] $Win32,
    [string] $ScreenshotDirectory = ''
)

$ErrorActionPreference = 'Stop'
$Runs = 5
$TimeoutSeconds = 30
$SettleSeconds = 3
$MaximumStartMilliseconds = 500
$MaximumPrivateBytes = 100MB
$MaximumExecutableBytes = 10MB

Add-Type -AssemblyName System.Drawing
Add-Type -Namespace Gesto -Name Native -MemberDefinition @'
[System.Runtime.InteropServices.StructLayout(System.Runtime.InteropServices.LayoutKind.Sequential)]
public struct RECT { public int Left; public int Top; public int Right; public int Bottom; }

[System.Runtime.InteropServices.DllImport("user32.dll")]
public static extern bool GetWindowRect(System.IntPtr hWnd, out RECT rect);
'@

function Get-Median([double[]] $Values) {
    $sorted = @($Values | Sort-Object)
    $middle = [int][Math]::Floor($sorted.Count / 2)
    if ($sorted.Count % 2 -eq 1) {
        return $sorted[$middle]
    }
    return ($sorted[$middle - 1] + $sorted[$middle]) / 2
}

function Save-Screenshot($Process, [string] $Path) {
    $rect = New-Object Gesto.Native+RECT
    if (-not [Gesto.Native]::GetWindowRect($Process.MainWindowHandle, [ref] $rect)) {
        throw 'the window rectangle is not available'
    }
    $width = $rect.Right - $rect.Left
    $height = $rect.Bottom - $rect.Top
    $bitmap = New-Object System.Drawing.Bitmap $width, $height
    try {
        $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
        try {
            $graphics.CopyFromScreen($rect.Left, $rect.Top, 0, 0, $bitmap.Size)
        } finally {
            $graphics.Dispose()
        }
        $bitmap.Save($Path, [System.Drawing.Imaging.ImageFormat]::Png)
    } finally {
        $bitmap.Dispose()
    }
}

# Starts one copy, waits for its window, and closes only that copy.
function Measure-Start([string] $Path, [string] $Screenshot) {
    $process = Start-Process -FilePath $Path -PassThru
    try {
        $deadline = [DateTime]::UtcNow.AddSeconds($TimeoutSeconds)
        $startMilliseconds = $null
        while ([DateTime]::UtcNow -lt $deadline) {
            if ($process.HasExited) {
                throw "exited with code $($process.ExitCode) before it showed a window"
            }
            $process.Refresh()
            if ($process.MainWindowHandle -ne [IntPtr]::Zero) {
                $startMilliseconds = ((Get-Date) - $process.StartTime).TotalMilliseconds
                break
            }
            Start-Sleep -Milliseconds 10
        }
        if ($null -eq $startMilliseconds) {
            throw "showed no window within $TimeoutSeconds seconds"
        }

        Start-Sleep -Seconds $SettleSeconds
        $process.Refresh()
        if ($process.HasExited) {
            throw "exited with code $($process.ExitCode) after it showed a window"
        }
        if ($Screenshot) {
            Save-Screenshot $process $Screenshot
        }
        return [pscustomobject] @{
            StartMilliseconds = $startMilliseconds
            PrivateBytes = $process.PrivateMemorySize64
            WorkingSetBytes = $process.WorkingSet64
        }
    } finally {
        if (-not $process.HasExited) {
            [void] $process.CloseMainWindow()
            if (-not $process.WaitForExit(3000)) {
                $process.Kill()
            }
        }
    }
}

function Measure-Prototype([string] $Name, [string] $Path) {
    try {
        $size = (Get-Item -LiteralPath $Path).Length
        # One start that is not counted, so that the executable is in the disk cache.
        [void] (Measure-Start $Path '')
        $results = @()
        for ($run = 1; $run -le $Runs; $run++) {
            $screenshot = ''
            if ($ScreenshotDirectory -and $run -eq 1) {
                $screenshot = Join-Path $ScreenshotDirectory "$Name.png"
            }
            $results += Measure-Start $Path $screenshot
        }
        return [pscustomobject] @{
            Name = $Name
            Size = $size
            Start = Get-Median ($results | ForEach-Object { $_.StartMilliseconds })
            Private = Get-Median ($results | ForEach-Object { [double] $_.PrivateBytes })
            WorkingSet = Get-Median ($results | ForEach-Object { [double] $_.WorkingSetBytes })
            Failure = $null
        }
    } catch {
        return [pscustomobject] @{ Name = $Name; Failure = $_.Exception.Message }
    }
}

function Format-Row($Result) {
    if ($Result.Failure) {
        return "| $($Result.Name) | FAILED | | | | FAILED: $($Result.Failure) |"
    }
    $problems = @()
    if ($Result.Start -gt $MaximumStartMilliseconds) { $problems += 'start' }
    if ($Result.Private -gt $MaximumPrivateBytes) { $problems += 'RAM' }
    if ($Result.Size -gt $MaximumExecutableBytes) { $problems += 'exe size' }
    $verdict = if ($problems.Count -eq 0) { 'within limits' } else { 'over limit: ' + ($problems -join ', ') }
    $start = '{0:N0}' -f $Result.Start
    $private = '{0:N1}' -f ($Result.Private / 1MB)
    $working = '{0:N1}' -f ($Result.WorkingSet / 1MB)
    $exe = '{0:N2}' -f ($Result.Size / 1MB)
    return "| $($Result.Name) | $start | $private | $working | $exe | $verdict |"
}

if ($ScreenshotDirectory) {
    New-Item -ItemType Directory -Force -Path $ScreenshotDirectory | Out-Null
}

$results = @(
    (Measure-Prototype 'egui' $Egui),
    (Measure-Prototype 'win32' $Win32)
)

Write-Output '## UI prototypes: measurements'
Write-Output ''
Write-Output "Warm-disk starts, one discarded warm-up and $Runs runs, medians. Not starts after a reboot."
Write-Output ''
Write-Output '| Prototype | Start (ms) | Private bytes (MB) | Working set (MB) | Exe (MB) | Result |'
Write-Output '|---|---:|---:|---:|---:|---|'
foreach ($result in $results) {
    Write-Output (Format-Row $result)
}
Write-Output ''
Write-Output "Limits: start up to $MaximumStartMilliseconds ms, private bytes up to 100 MB, executable up to 10 MB."
exit 0
