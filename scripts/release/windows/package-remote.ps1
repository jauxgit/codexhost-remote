param(
  [Parameter(Mandatory = $true)][string]$BinaryPath,
  [Parameter(Mandatory = $true)][string]$OutputDirectory,
  [Parameter(Mandatory = $true)][string]$Version,
  [Parameter(Mandatory = $true)][ValidateSet("x64", "arm64")][string]$Architecture
)

$ErrorActionPreference = "Stop"
$InnoSource = Join-Path $PSScriptRoot "RemoteInstaller.iss"
if (-not (Test-Path -LiteralPath $BinaryPath -PathType Leaf)) {
  throw "Remote client binary was not found: $BinaryPath"
}
$ResolvedBinary = (Resolve-Path -LiteralPath $BinaryPath).Path
$ResolvedOutputDirectory = [System.IO.Path]::GetFullPath($OutputDirectory)
New-Item -ItemType Directory -Force $ResolvedOutputDirectory | Out-Null

$PortablePath = Join-Path $ResolvedOutputDirectory "CodexHost-Remote-$Version-windows-$Architecture-portable.zip"
Remove-Item -Force -ErrorAction SilentlyContinue $PortablePath
$PortableStage = Join-Path ([System.IO.Path]::GetTempPath()) ("codexhost-remote-" + [System.Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force $PortableStage | Out-Null
try {
  Copy-Item -Path $ResolvedBinary -Destination (Join-Path $PortableStage "codexhost-remote.exe")
  Compress-Archive -Path (Join-Path $PortableStage "codexhost-remote.exe") -DestinationPath $PortablePath -CompressionLevel Optimal
} finally {
  Remove-Item -Recurse -Force -ErrorAction SilentlyContinue $PortableStage
}
if (-not (Test-Path -PathType Leaf $PortablePath)) {
  throw "Portable remote client archive was not created: $PortablePath"
}

$InnoCompilerCandidates = @(
  $(if (${env:ProgramFiles(x86)}) { Join-Path ${env:ProgramFiles(x86)} "Inno Setup 6\ISCC.exe" }),
  $(if ($env:ProgramFiles) { Join-Path $env:ProgramFiles "Inno Setup 6\ISCC.exe" }),
  $(if ($env:LOCALAPPDATA) { Join-Path $env:LOCALAPPDATA "Programs\Inno Setup 6\ISCC.exe" })
)
$InnoCompiler = $InnoCompilerCandidates | Where-Object { $_ -and (Test-Path -LiteralPath $_ -PathType Leaf) } | Select-Object -First 1
if ($null -eq $InnoCompiler) {
  $InnoCommand = Get-Command ISCC.exe -ErrorAction SilentlyContinue
  if ($null -ne $InnoCommand) {
    $InnoCompiler = $InnoCommand.Source
  }
}
if ($null -eq $InnoCompiler) {
  Write-Warning "Inno Setup 6 was not found; skipped the CodexHost Remote installer."
  return
}

$SetupPath = Join-Path $ResolvedOutputDirectory "CodexHost-Remote-Setup-$Version-$Architecture.exe"
Remove-Item -Force -ErrorAction SilentlyContinue $SetupPath
$OutputBaseName = [System.IO.Path]::GetFileNameWithoutExtension($SetupPath)
Push-Location $PSScriptRoot
try {
  & $InnoCompiler $InnoSource `
    "/DBinaryPath=$ResolvedBinary" `
    "/DOutputDir=$ResolvedOutputDirectory" `
    "/DOutputBaseFilename=$OutputBaseName" `
    "/DProductVersion=$Version" `
    "/DArchitecture=$Architecture"
  if ($LASTEXITCODE -ne 0) { throw "Inno Setup build failed with status $LASTEXITCODE" }
} finally {
  Pop-Location
}
if (-not (Test-Path -PathType Leaf $SetupPath)) {
  throw "Inno Setup did not create the installer: $SetupPath"
}
