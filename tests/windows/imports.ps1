# What a Windows program or library asks Windows to load with it, and a check that
# it asks for nothing a new PC may not have.

# The DLLs named in the file's two lists: loaded at the start, and on first use.
function Get-ImportedDll([string] $path) {
  $bytes = [IO.File]::ReadAllBytes($path)
  $header = [BitConverter]::ToInt32($bytes, 0x3C)
  if ([BitConverter]::ToUInt32($bytes, $header) -ne 0x00004550) { throw "$path is not a Windows program" }
  $sectionCount = [BitConverter]::ToUInt16($bytes, $header + 6)
  $optional = $header + 24
  $sections = $optional + [BitConverter]::ToUInt16($bytes, $header + 20)
  # 64-bit programs keep their directories 16 bytes further on.
  $directories = $optional + $(if ([BitConverter]::ToUInt16($bytes, $optional) -eq 0x20b) { 112 } else { 96 })
  $directoryCount = [BitConverter]::ToUInt32($bytes, $directories - 4)

  # Where in the file an address of the loaded program is.
  function Find-Offset($address) {
    for ($i = 0; $i -lt $sectionCount; $i++) {
      $section = $sections + 40 * $i
      $start = [BitConverter]::ToUInt32($bytes, $section + 12)
      $size = [Math]::Max([BitConverter]::ToUInt32($bytes, $section + 8), [BitConverter]::ToUInt32($bytes, $section + 16))
      if ($address -ge $start -and $address -lt $start + $size) {
        return [int]($address - $start + [BitConverter]::ToUInt32($bytes, $section + 20))
      }
    }
    throw "$path points outside itself"
  }

  # Directory 1 lists the imports and directory 13 the delayed ones.
  foreach ($list in @{ Directory = 1; Entry = 20; Name = 12 }, @{ Directory = 13; Entry = 32; Name = 4 }) {
    if ($list.Directory -ge $directoryCount) { continue }
    $address = [BitConverter]::ToUInt32($bytes, $directories + 8 * $list.Directory)
    if ($address -eq 0) { continue }
    for ($entry = Find-Offset $address; ; $entry += $list.Entry) {
      $name = [BitConverter]::ToUInt32($bytes, $entry + $list.Name)
      if ($name -eq 0) { break }
      $from = Find-Offset $name
      $to = [Array]::IndexOf($bytes, [byte] 0, $from)
      [Text.Encoding]::ASCII.GetString($bytes, $from, $to - $from)
    }
  }
}

# Microsoft's Visual C++ libraries aren't part of Windows. msvcrt.dll is.
function Assert-NeedsNoRuntime([string] $path) {
  $name = Split-Path $path -Leaf
  $extra = @(Get-ImportedDll $path | Where-Object { $_ -match '^(vcruntime|msvcp\d|msvcr\d|concrt|vccorlib|vcamp|vcomp|mfc)' })
  if ($extra) { throw "$name needs $($extra -join ', '), which a new PC may not have" }
  Write-Host "Needs nothing extra: $name"
}
