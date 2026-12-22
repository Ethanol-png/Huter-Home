# Sends one request to the hueterd service, the way any program could, and writes
# down what comes back. It shares no code with the app.
param(
  # The request as base64 of its UTF-8 bytes, so that no shell can change it.
  [Parameter(Mandatory)] [string] $Encoded,
  [string] $Out,
  [int] $Wait = 10000
)
$ErrorActionPreference = 'Stop'

function Invoke-Ask {
  # Reading and writing, without the right to make a pipe of the same name.
  $rights = [IO.Pipes.PipeAccessRights] 0x12019b
  $pipe = [IO.Pipes.NamedPipeClientStream]::new(
    '.', 'hueterd', $rights, [IO.Pipes.PipeOptions]::None,
    [Security.Principal.TokenImpersonationLevel]::Identification, [IO.HandleInheritability]::None)
  try {
    $pipe.Connect($Wait)
    $bytes = [Convert]::FromBase64String($Encoded)
    $pipe.Write([BitConverter]::GetBytes([uint32] $bytes.Length), 0, 4)
    $pipe.Write($bytes, 0, $bytes.Length)
    $reader = [IO.BinaryReader]::new($pipe)
    [Text.Encoding]::UTF8.GetString($reader.ReadBytes($reader.ReadUInt32()))
  } finally {
    $pipe.Dispose()
  }
}

try { $answer = Invoke-Ask } catch { $answer = "no answer: $($_.Exception.Message)" }
if ($Out) { Set-Content -Path $Out -Value $answer -Encoding utf8 } else { $answer }
