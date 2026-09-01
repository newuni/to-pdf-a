param(
    [Parameter(Mandatory = $true)][string]$WorkDirectory,
    [Parameter(Mandatory = $true)][string]$OutputZip
)

$ErrorActionPreference = 'Stop'
$GhostscriptVersion = '10.07.1'
$GhostscriptTag = 'gs10071'
$GhostscriptSha256 = '3a4c28d0aac47aa7cccd35a5932c55110376e9dbd966898dde388b7faba444a4'
$ScriptDirectory = Split-Path -Parent $MyInvocation.MyCommand.Path
$Installer = Join-Path $WorkDirectory 'gs10071w64.exe'
$InstallRoot = Join-Path $WorkDirectory 'install'
$Staging = Join-Path $WorkDirectory ("runtime-" + [guid]::NewGuid().ToString('N'))

New-Item -ItemType Directory -Force -Path $WorkDirectory | Out-Null
if (-not (Test-Path $Installer)) {
    $Url = "https://github.com/ArtifexSoftware/ghostpdl-downloads/releases/download/$GhostscriptTag/gs10071w64.exe"
    Invoke-WebRequest -Uri $Url -OutFile $Installer
}

$ActualSha256 = (Get-FileHash -Algorithm SHA256 $Installer).Hash.ToLowerInvariant()
if ($ActualSha256 -ne $GhostscriptSha256) {
    throw 'Ghostscript installer checksum mismatch'
}

$Program = Get-ChildItem -Path $InstallRoot -Filter 'gswin64c.exe' -Recurse -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $Program) {
    New-Item -ItemType Directory -Force -Path $InstallRoot | Out-Null
    $Arguments = @('/S', "/D=$InstallRoot")
    $Process = Start-Process -FilePath $Installer -ArgumentList $Arguments -Wait -PassThru
    if ($Process.ExitCode -ne 0) {
        throw "Ghostscript installer failed with exit code $($Process.ExitCode)"
    }
    $Program = Get-ChildItem -Path $InstallRoot -Filter 'gswin64c.exe' -Recurse | Select-Object -First 1
}
if (-not $Program) {
    throw 'Ghostscript command was not found after extraction'
}

$RuntimeRoot = Split-Path -Parent (Split-Path -Parent $Program.FullName)
New-Item -ItemType Directory -Force -Path $Staging | Out-Null
foreach ($Name in @('bin', 'lib', 'Resource', 'fonts')) {
    $Source = Join-Path $RuntimeRoot $Name
    if (Test-Path $Source) {
        Copy-Item -Path $Source -Destination $Staging -Recurse -Force
    }
}
Copy-Item -Path (Join-Path $RuntimeRoot 'LICENSE') -Destination (Join-Path $Staging 'LICENSE.ghostscript') -ErrorAction SilentlyContinue

python (Join-Path $ScriptDirectory 'make_runtime_bundle.py') $Staging $OutputZip
