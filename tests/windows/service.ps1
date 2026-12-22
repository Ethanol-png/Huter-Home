# Checks the installed service from the outside: where it runs, who can touch its
# files, and that another user's program gets nowhere. Meant for a throwaway
# machine such as a CI runner. smoke.ps1 calls it while Hüter is installed.
$ErrorActionPreference = 'Stop'

function Assert-That($Condition, [string] $What) {
  if (-not $Condition) { throw "Not true: $What" }
  Write-Host "  ok  $What"
}

function Encode([string] $Text) { [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($Text)) }

function Send-Request([string] $Request) {
  powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$PSScriptRoot/ask.ps1" -Encoded (Encode $Request)
}

Write-Host 'The service:'
$service = Get-CimInstance Win32_Service -Filter "Name = 'hueterd'"
Assert-That $service 'it is installed'
if ($service.State -ne 'Running') {
  Write-Host "Exit code $($service.ExitCode), of its own $($service.ServiceSpecificExitCode)"
  Get-WinEvent -FilterHashtable @{ LogName = 'System'; ProviderName = 'Service Control Manager' } -MaxEvents 20 |
    Where-Object Message -Match 'hueterd|Hueter' | ForEach-Object { Write-Host "  $($_.TimeCreated) $($_.Message)" }
}
Assert-That ($service.State -eq 'Running') "it is running ($($service.State))"
Assert-That ($service.StartName -eq 'LocalSystem') 'it runs as the system'
Assert-That ($service.PathName -match '^"?C:\\Program Files\\.+\\hueterd\.exe"? run$') "its path is quoted and safe ($($service.PathName))"

$folder = Join-Path $env:ProgramData 'Hueter Home'
$acl = Get-Acl $folder
$allowed = $acl.Access.IdentityReference.Value | Sort-Object -Unique
Assert-That $acl.AreAccessRulesProtected 'its folder takes no rights from the folder above'
Assert-That (($allowed -join ', ') -eq 'BUILTIN\Administrators, NT AUTHORITY\SYSTEM') "only the system and administrators can open its folder ($($allowed -join ', '))"

$status = Send-Request '"status"'
Assert-That ($status -match '"protocol":1') "it answers ($status)"
foreach ($bad in '"stop"', '{"run":{"command":"cmd.exe"}}', '{"apply":{"action":"cmd.exe","params":null,"finding":""}}') {
  $answer = Send-Request $bad
  Assert-That ($answer -match 'bad-request') "it refuses $bad"
}

# A second account, whose programs run on the same screen but which isn't signed
# in to it.
$name = 'huter-test'
$password = [Guid]::NewGuid().ToString() + 'aA1!'
$secret = ConvertTo-SecureString $password -AsPlainText -Force
$null = New-LocalUser -Name $name -Password $secret -AccountNeverExpires
try {
  Add-LocalGroupMember -SID 'S-1-5-32-545' -Member $name -ErrorAction SilentlyContinue
  $shared = Join-Path $env:PUBLIC 'huter-test'
  $null = New-Item -ItemType Directory $shared -Force
  $null = icacls $shared /grant "${name}:(OI)(CI)M"
  Copy-Item "$PSScriptRoot/ask.ps1" $shared
  $credential = [pscredential]::new($name, $secret)
  foreach ($request in '"status"', '"history"') {
    $out = Join-Path $shared 'answer.txt'
    Remove-Item $out -ErrorAction SilentlyContinue
    $process = Start-Process powershell.exe -Credential $credential -WorkingDirectory $shared -PassThru -WindowStyle Hidden -ArgumentList `
      "-NoProfile -ExecutionPolicy Bypass -File `"$shared\ask.ps1`" -Encoded $(Encode $request) -Out `"$out`""
    $null = $process.WaitForExit(60000)
    $answer = if (Test-Path $out) { (Get-Content $out -Raw).Trim() } else { 'it did not run' }
    Assert-That ($answer -match '"problem":"not-allowed"') "another user's program is refused for $request ($answer)"
  }
} finally {
  Remove-LocalUser $name
  Remove-Item $shared -Recurse -Force -ErrorAction SilentlyContinue
}
Assert-That ((Get-Service hueterd).Status -eq 'Running') 'it is still running'
