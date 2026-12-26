# Checks that Hüter always lands in Program Files, where its service runs: when
# setup is given another folder, and over an install that was made in one. The
# second is set up by hand, as setup no longer makes such an install. Meant for a
# throwaway machine such as a CI runner. It removes Hüter again.
param([Parameter(Mandatory)] [string] $Setup)

$ErrorActionPreference = 'Stop'
$wanted = Join-Path $env:ProgramW6432 'Hueter Home'
$uninstall = 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Hueter Home'
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$shortcut = "$env:ProgramData\Microsoft\Windows\Start Menu\Programs\Hueter Home.lnk"
$outside = 'C:\hueter outside'
$programs = 'huter-home.exe', 'hueterd.exe', 'hu-scan-worker.exe', 'huter-unlock.exe', 'uninstall.exe'
$files = 'Microsoft.Management.Deployment.winmd', 'threat-data\rules.yar.z', 'threat-data\hashes.txt.z',
  'threat-data\NOTICE.txt', 'threat-data\version.txt', 'router\hueter.pem', 'router\hueter-agent-0.1.0.apk'

function Assert-That($Condition, [string] $What) {
  if (-not $Condition) { throw "Not true: $What" }
  Write-Host "  ok  $What"
}

function Install([string[]] $Arguments) {
  $install = Start-Process $Setup -ArgumentList $Arguments -PassThru
  $null = $install.Handle # Or the exit code is lost.
  if (-not $install.WaitForExit(600000)) { throw 'The installer did not finish' }
  Assert-That ($install.ExitCode -eq 0) "setup $Arguments ended well ($($install.ExitCode))"
}

function Assert-InProgramFiles {
  $location = (Get-ItemProperty $uninstall).InstallLocation.Trim('"')
  Assert-That ($location -eq $wanted) "it is installed in $wanted ($location)"
  $service = Get-CimInstance Win32_Service -Filter "Name = 'hueterd'"
  Assert-That ($service -and $service.State -eq 'Running') 'its service is running'
  Assert-That ($service.PathName.Trim('"').StartsWith("$wanted\")) "the service runs from there ($($service.PathName))"
}

Write-Host 'Given another folder:'
Install '/S', "/D=$outside"
Assert-InProgramFiles
Assert-That (-not (Test-Path (Join-Path $outside 'huter-home.exe'))) 'nothing was put in the other folder'

# A silent install, and an update as the app starts one.
foreach ($arguments in @('/S'), @('/P', '/UPDATE')) {
  Write-Host "Over an install outside Program Files, with ${arguments}:"
  # As such an install left things: the programs, the person's own file beside
  # them, and everything pointing there.
  $null = New-Item -ItemType Directory $outside -Force
  foreach ($folder in 'threat-data', 'router') { $null = New-Item -ItemType Directory (Join-Path $outside $folder) -Force }
  foreach ($file in $programs + $files) { Set-Content (Join-Path $outside $file) 'a stand-in' }
  Set-Content (Join-Path $outside 'router\mine.txt') 'keep me'
  # The old app is still open: a harmless program of Windows under its name.
  Copy-Item "$env:SystemRoot\System32\PING.EXE" (Join-Path $outside 'huter-home.exe') -Force
  $old = Start-Process (Join-Path $outside 'huter-home.exe') -ArgumentList '-n', '900', '127.0.0.1' -PassThru -WindowStyle Hidden
  Set-Content (Join-Path $outside 'mine.txt') 'keep me'
  Set-ItemProperty $uninstall UninstallString "`"$outside\uninstall.exe`""
  Set-ItemProperty $uninstall InstallLocation "`"$outside`""
  Set-ItemProperty $run HueterHome "`"$outside\huter-home.exe`" --quiet"
  $link = (New-Object -ComObject WScript.Shell).CreateShortcut($shortcut)
  $link.TargetPath = "$outside\huter-home.exe"
  $link.Save()
  & sc.exe stop hueterd | Out-Null
  & sc.exe delete hueterd | Out-Null

  Install $arguments
  Assert-InProgramFiles
  Assert-That $old.HasExited 'the old app that was open is closed'
  foreach ($file in $programs + $files) {
    Assert-That (-not (Test-Path (Join-Path $outside $file))) "the old $file is gone"
  }
  Assert-That (-not (Test-Path (Join-Path $outside 'threat-data'))) 'the folder that emptied is gone'
  Assert-That ((Get-Content (Join-Path $outside 'router\mine.txt')) -eq 'keep me') "a file of the person's in a folder of ours stays"
  Assert-That ((Get-Content (Join-Path $outside 'mine.txt')) -eq 'keep me') "the person's own file is still there"
  $target = (New-Object -ComObject WScript.Shell).CreateShortcut($shortcut).TargetPath
  Assert-That ($target -eq "$wanted\huter-home.exe") "the Start menu opens the new one ($target)"
  $command = (Get-ItemProperty $run).HueterHome
  Assert-That ($command -eq "`"$wanted\huter-home.exe`" --quiet") "Windows starts the new one ($command)"
}

# The uninstaller copies itself to a temporary folder and returns at once.
Start-Process (Join-Path $wanted 'uninstall.exe') -ArgumentList '/S' -Wait
$deadline = (Get-Date).AddSeconds(60)
while ((Test-Path (Join-Path $wanted 'huter-home.exe')) -or (Test-Path $uninstall)) {
  if ((Get-Date) -gt $deadline) { throw 'The uninstaller left the app behind' }
  Start-Sleep -Milliseconds 500
}
Assert-That (-not (Get-Service hueterd -ErrorAction SilentlyContinue)) 'the service is gone'
Remove-Item $outside -Recurse -Force
