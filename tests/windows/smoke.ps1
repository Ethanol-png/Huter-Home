# Installs Hüter silently, checks its service, starts it, removes it, and checks
# that Microsoft Defender is exactly as it was. Meant for a throwaway machine such as a CI
# runner.
param([Parameter(Mandatory)] [string] $Setup)

$ErrorActionPreference = 'Stop'

function Get-DefenderState {
  try {
    $status = Get-MpComputerStatus
    $preference = Get-MpPreference
    [ordered]@{
      Mode       = $status.AMRunningMode
      Service    = $status.AMServiceEnabled
      Antivirus  = $status.AntivirusEnabled
      RealTime   = $status.RealTimeProtectionEnabled
      Exclusions = @($preference.ExclusionPath) + @($preference.ExclusionProcess) + @($preference.ExclusionExtension) -join ';'
    } | ConvertTo-Json -Compress
  } catch {
    "Defender can't be read here: $($_.Exception.Message)"
  }
}

# A machine that has only just started can still be bringing Defender up, and
# that would then look like the app's doing. Where it isn't running yet, or
# doesn't answer yet, wait until it does and has stopped changing. After five minutes, compare with what
# there is.
function Get-SettledDefenderState {
  $state = Get-DefenderState
  $deadline = (Get-Date).AddMinutes(5)
  while (($state -like '*"Mode":"Not running"*' -or $state -like "Defender can't be read*") -and (Get-Date) -lt $deadline) {
    Write-Host 'Waiting for Windows to start Defender.'
    do {
      $last = $state
      Start-Sleep -Seconds 15
      $state = Get-DefenderState
    } until ($state -eq $last -or (Get-Date) -ge $deadline)
  }
  $state
}

function Get-UninstallEntry {
  Get-ChildItem 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall' -ErrorAction SilentlyContinue |
    Get-ItemProperty |
    Where-Object { $_.PSObject.Properties['DisplayName'] -and $_.DisplayName -eq 'Hueter Home' }
}

# A program without an icon of its own gets Windows' blank one. Ours has the
# yellow foot of its U three quarters of the way down the middle.
Add-Type -AssemblyName System.Drawing
function Assert-HueterIcon([string] $path) {
  $icon = [System.Drawing.Icon]::ExtractAssociatedIcon((Resolve-Path $path).Path)
  $bitmap = $icon.ToBitmap()
  $pixel = $bitmap.GetPixel([int]($bitmap.Width / 2), [int]($bitmap.Height * 3 / 4))
  if ($pixel.R -lt 200 -or $pixel.G -lt 150 -or $pixel.B -gt 80) {
    throw "$path doesn't show the Hueter icon"
  }
  Write-Host "Has the icon: $(Split-Path $path -Leaf)"
}

$windows = Get-CimInstance Win32_OperatingSystem
Write-Host "$($windows.Caption), build $($windows.BuildNumber)"
$before = Get-SettledDefenderState
Write-Host "Defender before: $before"

$install = Start-Process $Setup -ArgumentList '/S' -Wait -PassThru
if ($install.ExitCode -ne 0) { throw "The installer ended with $($install.ExitCode)" }
$entry = Get-UninstallEntry
if (-not $entry) { throw 'The app is not in the list of installed apps' }
$folder = $entry.InstallLocation.Trim('"')
$exe = Join-Path $folder 'huter-home.exe'

Assert-HueterIcon $Setup
foreach ($program in 'huter-home.exe', 'hueterd.exe', 'hu-scan-worker.exe', 'huter-unlock.exe', 'uninstall.exe') {
  Assert-HueterIcon (Join-Path $folder $program)
}
# The list of installed apps, the Start menu and the desktop all take the icon
# from the program they point to.
if ($entry.DisplayIcon.Trim('"') -ne $exe) { throw "The list of installed apps takes its icon from $($entry.DisplayIcon)" }
$shell = New-Object -ComObject WScript.Shell
foreach ($shortcut in "$env:ProgramData\Microsoft\Windows\Start Menu\Programs\Hueter Home.lnk", "$env:PUBLIC\Desktop\Hueter Home.lnk") {
  if (-not (Test-Path $shortcut)) { throw "There is no shortcut at $shortcut" }
  $target = $shell.CreateShortcut($shortcut).TargetPath
  if ($target -ne $exe) { throw "$shortcut opens $target" }
}
if (-not (Test-Path (Join-Path $folder 'huter-unlock.exe'))) { throw 'The app for USB drives is missing' }

& "$PSScriptRoot/service.ps1"

$app = Start-Process $exe -PassThru
$deadline = (Get-Date).AddSeconds(60)
do {
  Start-Sleep -Milliseconds 500
  $app.Refresh()
  if ($app.HasExited) { throw "The app closed by itself with $($app.ExitCode)" }
} until ($app.MainWindowHandle -ne 0 -or (Get-Date) -gt $deadline)
if ($app.MainWindowHandle -eq 0) { throw 'No window appeared within a minute' }
Start-Sleep -Seconds 5
$app.Refresh()
if ($app.HasExited) { throw "The app closed by itself with $($app.ExitCode)" }
if (-not $app.Responding) { throw 'The window is not responding' }
Write-Host "Started: $($app.MainWindowTitle)"

# Defender would have taken them away by now if it mistook them for malware.
foreach ($part in 'hu-scan-worker.exe', 'threat-data\rules.yar.z', 'threat-data\hashes.txt.z',
    'router\hueter.pem', 'router\hueter-agent-*.apk', 'router\hueter-webui-*.apk') {
  if (-not (Test-Path (Join-Path $folder $part))) { throw "$part is missing" }
}

$during = Get-DefenderState
if ($during -ne $before) { throw "Defender changed while the app ran: $during" }

$null = $app.CloseMainWindow()
if (-not $app.WaitForExit(15000)) { throw 'The app did not close' }

# The uninstaller copies itself to a temporary folder and returns at once.
Start-Process (Join-Path $folder 'uninstall.exe') -ArgumentList '/S' -Wait
$deadline = (Get-Date).AddSeconds(60)
while ((Test-Path $exe) -or (Get-UninstallEntry)) {
  if ((Get-Date) -gt $deadline) { throw 'The uninstaller left the app behind' }
  Start-Sleep -Milliseconds 500
}
if (Get-Service hueterd -ErrorAction SilentlyContinue) { throw 'The uninstaller left the service behind' }
Write-Host 'Removed.'

$after = Get-DefenderState
if ($after -ne $before) { throw "Defender changed: $after" }
Write-Host 'Defender is as it was.'
