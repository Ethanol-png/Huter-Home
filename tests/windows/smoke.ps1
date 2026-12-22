# Installs Hüter silently, starts it, removes it, and checks that Microsoft
# Defender is exactly as it was. Meant for a throwaway machine such as a CI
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

function Get-UninstallEntry {
  Get-ChildItem 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall' -ErrorAction SilentlyContinue |
    Get-ItemProperty |
    Where-Object { $_.PSObject.Properties['DisplayName'] -and $_.DisplayName -eq 'Hueter Home' }
}

$windows = Get-CimInstance Win32_OperatingSystem
Write-Host "$($windows.Caption), build $($windows.BuildNumber)"
# Right after a runner starts, Defender's service may not answer yet. A "before"
# that couldn't be read would make every later reading look like a change.
$deadline = (Get-Date).AddMinutes(3)
do {
  $before = Get-DefenderState
  if ($before -notlike "Defender can't be read*") { break }
  Start-Sleep -Seconds 5
} until ((Get-Date) -gt $deadline)
Write-Host "Defender before: $before"

$install = Start-Process $Setup -ArgumentList '/S' -Wait -PassThru
if ($install.ExitCode -ne 0) { throw "The installer ended with $($install.ExitCode)" }
$entry = Get-UninstallEntry
if (-not $entry) { throw 'The app is not in the list of installed apps' }
$folder = $entry.InstallLocation.Trim('"')
$exe = Join-Path $folder 'huter-home.exe'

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
Write-Host 'Removed.'

$after = Get-DefenderState
if ($after -ne $before) { throw "Defender changed: $after" }
Write-Host 'Defender is as it was.'
