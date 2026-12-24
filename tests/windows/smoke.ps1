# Installs Hüter silently, checks its service, starts it, removes it, and checks
# that Microsoft Defender is exactly as it was. Meant for a throwaway machine such as a CI
# runner. -WithoutWebView2 first removes WebView2, so that the installer has to
# put it there, as on a PC that never had it. -AppTest is the app's test program,
# which makes a change and undoes it against the installed service.
param([Parameter(Mandatory)] [string] $Setup, [switch] $WithoutWebView2, [string] $AppTest, [int] $IdleMinutes)

$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/imports.ps1"

# The version of WebView2 that is installed for the whole PC, or nothing.
function Get-WebView2 {
  $key = 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'
  $version = (Get-ItemProperty $key -ErrorAction SilentlyContinue).pv
  if ($version -ne '0.0.0.0') { $version }
}

# Whether some text in a window has these words.
function Test-WindowText($window, [string] $words) {
  Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
  $everything = [System.Windows.Automation.Condition]::TrueCondition
  $found = [System.Windows.Automation.AutomationElement]::FromHandle($window).FindAll('Descendants', $everything) |
    Where-Object { $_.Current.Name -match $words } | Select-Object -First 1
  if ($found) { Write-Host "Setup shows: $($found.Current.Name)" }
  [bool] $found
}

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

# What Windows says happened to Defender since this test began, for the log: a
# restart or an update of Defender shows here, and so does anything that changed
# or stopped it.
function Show-DefenderEvidence {
  $ErrorActionPreference = 'Continue'
  Write-Host "WinDefend: $((Get-Service WinDefend -ErrorAction SilentlyContinue).Status)"
  Get-CimInstance Win32_Process -Filter "Name = 'MsMpEng.exe'" -ErrorAction SilentlyContinue |
    ForEach-Object { Write-Host "MsMpEng $($_.ProcessId), running since $($_.CreationDate.ToString('HH:mm:ss'))" }
  Get-WinEvent -FilterHashtable @{ LogName = 'Microsoft-Windows-Windows Defender/Operational'; StartTime = $started } -ErrorAction SilentlyContinue |
    Select-Object -First 40 |
    ForEach-Object { Write-Host "$($_.TimeCreated.ToString('HH:mm:ss')) event $($_.Id): $($_.Message)" }
}

# Fails unless Defender is as it was. Defender has stopped answering on a runner
# before Hüter was even installed, so a silence is also watched for a while, to
# say in the log whether it was a short one. It fails either way.
function Assert-DefenderAsBefore([string] $complaint) {
  $state = Get-DefenderState
  if ($state -eq $before) { return }
  Show-DefenderEvidence
  if ($state -like "Defender can't be read*") {
    $silent = [System.Diagnostics.Stopwatch]::StartNew()
    do {
      Start-Sleep -Seconds 15
      $later = Get-DefenderState
    } while ($later -like "Defender can't be read*" -and $silent.Elapsed.TotalMinutes -lt 5)
    Write-Host ('After {0:N0} s more: {1}' -f $silent.Elapsed.TotalSeconds, $later)
    Show-DefenderEvidence
  }
  throw "$complaint $state"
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

$started = Get-Date
$windows = Get-CimInstance Win32_OperatingSystem
Write-Host "$($windows.Caption), build $($windows.BuildNumber)"
$before = Get-SettledDefenderState
Write-Host "Defender before: $before"

if ($WithoutWebView2) {
  $version = Get-WebView2
  if ($version) {
    $remover = "${env:ProgramFiles(x86)}\Microsoft\EdgeWebView\Application\$version\Installer\setup.exe"
    Start-Process $remover -ArgumentList '--uninstall', '--msedgewebview', '--system-level', '--force-uninstall' -Wait
  }
  if (Get-WebView2) { throw 'WebView2 could not be removed, so installing it was not tested' }
  Write-Host 'Removed WebView2.'
}

# Without WebView2, setup is run with its progress window, as a person sees it.
# Windows calls a window that answers nothing for five seconds hung.
$mode = if ($WithoutWebView2) { '/P' } else { '/S' }
$install = Start-Process $Setup -ArgumentList $mode -PassThru
$null = $install.Handle # Or the exit code is lost.
$said = $false
$deadline = (Get-Date).AddMinutes(15)
while (-not $install.HasExited) {
  if ((Get-Date) -gt $deadline) { throw 'The installer did not finish' }
  Start-Sleep -Seconds 1
  $install.Refresh()
  if ($install.HasExited -or $install.MainWindowHandle -eq 0) { continue }
  if (-not $install.Responding) { throw 'Setup stopped responding' }
  if ($WithoutWebView2 -and -not $said) { $said = Test-WindowText $install.MainWindowHandle 'WebView2' }
}
if ($WithoutWebView2 -and -not $said) { throw 'Setup never said that it was installing WebView2' }
if ($install.ExitCode -ne 0) { throw "The installer ended with $($install.ExitCode)" }
$entry = Get-UninstallEntry
if (-not $entry) { throw 'The app is not in the list of installed apps' }
$folder = $entry.InstallLocation.Trim('"')
$exe = Join-Path $folder 'huter-home.exe'

if (-not (Get-WebView2)) { throw 'WebView2 is not there after installing' }
Write-Host "WebView2 $(Get-WebView2)"

# A new PC has no Visual C++ runtime, and GitHub's machines do, so a program that
# needs it would start here and fail there. Look at what each one asks for.
foreach ($program in @(Get-Item $Setup) + @(Get-ChildItem $folder -Recurse -Include *.exe, *.dll)) {
  Assert-NeedsNoRuntime $program.FullName
}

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

# The right-click menu starts the installed app. `*` is a real key name here.
# The scanner's worker has no network.
$offline = 'Hueter Home: no network for the scanner'
$rule = Get-NetFirewallRule -DisplayName $offline -ErrorAction SilentlyContinue
if (-not $rule -or $rule.Action -ne 'Block' -or $rule.Direction -ne 'Outbound') { throw "There is no firewall rule '$offline'" }
$program = ($rule | Get-NetFirewallApplicationFilter).Program
if ($program -ne (Join-Path $folder 'hu-scan-worker.exe')) { throw "The firewall rule is for $program" }

$menus = 'HKLM:\SOFTWARE\Classes\*\shell\HueterScan', 'HKLM:\SOFTWARE\Classes\Directory\shell\HueterScan'
foreach ($menu in $menus) {
  $command = (Get-ItemProperty -LiteralPath "$menu\command" -ErrorAction SilentlyContinue).'(default)'
  if ($command -ne "`"$exe`" --scan `"%1`"") { throw "$menu runs $command" }
}

& "$PSScriptRoot/service.ps1"

if ($AppTest) {
  $result = & $AppTest --ignored installed_service | Out-String
  Write-Host $result
  if ($LASTEXITCODE -or $result -notmatch ' 1 passed') { throw 'The app could not make a change and undo it' }
}

Add-Type -Namespace Hueter -Name Window -MemberDefinition @'
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string kind, string title);
[DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
[DllImport("user32.dll")] public static extern bool IsWindow(IntPtr window);
[DllImport("user32.dll")] public static extern bool IsWindowEnabled(IntPtr window);
[DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr window);
[DllImport("user32.dll")] public static extern bool IsHungAppWindow(IntPtr window);
[DllImport("user32.dll")] public static extern bool PostMessage(IntPtr window, uint message, IntPtr w, IntPtr l);
'@

# What an app that didn't close is doing, for the log: whether its window went,
# what its threads wait for and, where the machine has a debugger, where each is.
function Show-StillRunning($app, $window) {
  $ErrorActionPreference = 'Continue'
  Write-Host ('Window: there {0}, visible {1}, enabled {2}, hung {3}' -f
    [Hueter.Window]::IsWindow($window), [Hueter.Window]::IsWindowVisible($window),
    [Hueter.Window]::IsWindowEnabled($window), [Hueter.Window]::IsHungAppWindow($window))
  $app.Refresh()
  Write-Host "Processor time so far: $($app.TotalProcessorTime)"
  foreach ($thread in $app.Threads) {
    Write-Host "Thread $($thread.Id): $($thread.ThreadState) $($thread.WaitReason), used $($thread.TotalProcessorTime)"
  }
  Get-CimInstance Win32_Process -Filter "ParentProcessId = $($app.Id)" |
    ForEach-Object { Write-Host "Started by it: $($_.Name) $($_.ProcessId)" }
  $debugger = "${env:ProgramFiles(x86)}\Windows Kits\10\Debuggers\x64\cdb.exe"
  if (Test-Path $debugger) { & $debugger -pv -p $app.Id -c '~* k 40; qd' | Out-Host }
  else { Write-Host 'There is no debugger here to say where the threads are.' }
}

# The window is found by its title: the app also has a helper window, through
# which a second start reaches it, and Windows may call that one the main window.
$title = "H$([char]0x00FC)ter Home"
$app = Start-Process $exe -PassThru
$deadline = (Get-Date).AddSeconds(60)
do {
  Start-Sleep -Milliseconds 500
  $app.Refresh()
  if ($app.HasExited) { throw "The app closed by itself with $($app.ExitCode)" }
  $window = [Hueter.Window]::FindWindow([NullString]::Value, $title)
  $owner = [uint32] 0
  $null = [Hueter.Window]::GetWindowThreadProcessId($window, [ref] $owner)
  $shown = $owner -eq $app.Id -and [Hueter.Window]::IsWindowVisible($window)
} until ($shown -or (Get-Date) -gt $deadline)
if (-not $shown) { throw 'No window appeared within a minute' }
Start-Sleep -Seconds 5
$app.Refresh()
if ($app.HasExited) { throw "The app closed by itself with $($app.ExitCode)" }
if ([Hueter.Window]::IsHungAppWindow($window)) { throw 'The window is not responding' }
Write-Host "Started: $title"

# How much of the processor Hüter takes while nobody touches it: the app, the
# processes it started, such as WebView2's, and the service.
if ($IdleMinutes) {
  Start-Sleep -Seconds 120
  function Get-OurTimes {
    $all = Get-CimInstance Win32_Process
    $ours = @($app.Id) + @($all | Where-Object Name -eq 'hueterd.exe' | ForEach-Object ProcessId)
    for ($at = 0; $at -lt $ours.Count; $at++) {
      $ours += @($all | Where-Object ParentProcessId -eq $ours[$at] | ForEach-Object ProcessId)
    }
    $times = @{}
    foreach ($process in $all | Where-Object ProcessId -in $ours) {
      $times["$($process.ProcessId) $($process.Name)"] = ($process.KernelModeTime + $process.UserModeTime) / 1e7
    }
    $times
  }
  $first = Get-OurTimes
  $start = Get-Date
  Start-Sleep -Seconds ($IdleMinutes * 60)
  $last = Get-OurTimes
  $elapsed = ((Get-Date) - $start).TotalSeconds
  $used = 0
  foreach ($key in $last.Keys) {
    $spent = $last[$key] - $first[$key]
    $used += $spent
    Write-Host ('{0}: {1:N2} s' -f $key, $spent)
  }
  $cores = [Environment]::ProcessorCount
  Write-Host ('Idle: {0:N2} s of processor time in {1:N0} s on {2} cores, {3:P3} of the PC' -f $used, $elapsed, $cores, ($used / $elapsed / $cores))
}

# Defender would have taken them away by now if it mistook them for malware.
foreach ($part in 'hu-scan-worker.exe', 'threat-data\rules.yar.z', 'threat-data\hashes.txt.z',
    'router\hueter.pem', 'router\hueter-agent-*.apk') {
  if (-not (Test-Path (Join-Path $folder $part))) { throw "$part is missing" }
}

Assert-DefenderAsBefore 'Defender changed while the app ran:'

$closing = [System.Diagnostics.Stopwatch]::StartNew()
if (-not [Hueter.Window]::PostMessage($window, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero)) { # WM_CLOSE
  throw 'The window could not be asked to close'
}
if (-not $app.WaitForExit(15000)) {
  Show-StillRunning $app $window
  # Still a failure. This only tells a slow close from one that never happens.
  if ($app.WaitForExit(60000)) { Write-Host ('It ended after {0:N0} s.' -f $closing.Elapsed.TotalSeconds) }
  else { Write-Host 'It was still running a minute later.' }
  throw 'The app did not close'
}
Write-Host ('Closed in {0:N1} s.' -f $closing.Elapsed.TotalSeconds)

# The uninstaller copies itself to a temporary folder and returns at once.
Start-Process (Join-Path $folder 'uninstall.exe') -ArgumentList '/S' -Wait
$deadline = (Get-Date).AddSeconds(60)
while ((Test-Path $exe) -or (Get-UninstallEntry)) {
  if ((Get-Date) -gt $deadline) { throw 'The uninstaller left the app behind' }
  Start-Sleep -Milliseconds 500
}
if (Get-Service hueterd -ErrorAction SilentlyContinue) { throw 'The uninstaller left the service behind' }
if (Get-NetFirewallRule -DisplayName $offline -ErrorAction SilentlyContinue) { throw 'The uninstaller left the firewall rule behind' }
foreach ($menu in $menus) {
  if (Test-Path -LiteralPath $menu) { throw "The uninstaller left $menu behind" }
}
Write-Host 'Removed.'

Assert-DefenderAsBefore 'Defender changed:'
Write-Host 'Defender is as it was.'
