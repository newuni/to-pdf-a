param(
    [Parameter(Mandatory = $true)][string]$WorkDirectory,
    [Parameter(Mandatory = $true)][string]$OutputZip
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$GhostscriptVersion = '10.07.1'
$GhostscriptTag = 'gs10071'
$GhostscriptSha256 = '1cdb766de8db8f1e589c817f09c5855ea5f65dfc8540e465a69ac14c18416025'
$ScriptDirectory = Split-Path -Parent $MyInvocation.MyCommand.Path
$Archive = Join-Path $WorkDirectory "ghostscript-$GhostscriptVersion.tar.xz"
$SourceDirectory = Join-Path $WorkDirectory "ghostscript-$GhostscriptVersion"
$Program = Join-Path $SourceDirectory 'bin\gswin64c.exe'
$DependencyReport = Join-Path $WorkDirectory 'ghostscript-dependencies.txt'
$CommandFile = Join-Path $WorkDirectory 'build-ghostscript.cmd'
$Staging = Join-Path $WorkDirectory ("runtime-" + [guid]::NewGuid().ToString('N'))

New-Item -ItemType Directory -Force -Path $WorkDirectory | Out-Null
if (-not (Test-Path $Archive)) {
    $Url = "https://github.com/ArtifexSoftware/ghostpdl-downloads/releases/download/$GhostscriptTag/ghostscript-$GhostscriptVersion.tar.xz"
    Invoke-WebRequest -Uri $Url -OutFile $Archive
}

$ActualSha256 = (Get-FileHash -Algorithm SHA256 $Archive).Hash.ToLowerInvariant()
if ($ActualSha256 -ne $GhostscriptSha256) {
    throw 'Ghostscript source checksum mismatch'
}

if (-not (Test-Path $SourceDirectory)) {
    & tar -xJf $Archive -C $WorkDirectory
    if ($LASTEXITCODE -ne 0) {
        throw "Ghostscript source extraction failed with exit code $LASTEXITCODE"
    }
}

$VsWhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
if (-not (Test-Path $VsWhere)) {
    throw 'vswhere.exe was not found; install Visual Studio Build Tools with the C++ workload'
}
$VisualStudio = & $VsWhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if (-not $VisualStudio) {
    throw 'Visual Studio C++ Build Tools were not found'
}
$DeveloperCommand = Join-Path $VisualStudio 'Common7\Tools\VsDevCmd.bat'
if (-not (Test-Path $DeveloperCommand)) {
    throw "Visual Studio developer command was not found: $DeveloperCommand"
}

$BuildCommands = @(
    '@echo off',
    "call `"$DeveloperCommand`" -arch=x64 -host_arch=x64",
    'if errorlevel 1 exit /b %errorlevel%',
    "cd /d `"$SourceDirectory`"",
    'nmake -f psi\msvc.mak WIN64= MAKEDLL=0 DEVSTUDIO= WITH_CONTRIB=0 WITH_CUPS=0 WITH_URF=0 WITH_TESSERACT=0 DEVICE_DEVS= DEVICE_DEVS2= DEVICE_DEVS3= DEVICE_DEVS4= DEVICE_DEVS5= DEVICE_DEVS6= DEVICE_DEVS7= DEVICE_DEVS8= DEVICE_DEVS9= DEVICE_DEVS10= DEVICE_DEVS11= DEVICE_DEVS12= DEVICE_DEVS13= DEVICE_DEVS14= "DEVICE_DEVS15=$(DD)pdfwrite.dev" DEVICE_DEVS16= DEVICE_DEVS17= DEVICE_DEVS18= DEVICE_DEVS19= DEVICE_DEVS20= DEVICE_DEVS21= DEVICE_DEVS_EXTRA= gs',
    'if errorlevel 1 exit /b %errorlevel%',
    "dumpbin /dependents bin\gswin64c.exe > `"$DependencyReport`"",
    'if errorlevel 1 exit /b %errorlevel%'
)
Set-Content -Path $CommandFile -Value $BuildCommands -Encoding ascii
$Process = Start-Process -FilePath $env:ComSpec -ArgumentList @('/d', '/c', "`"$CommandFile`"") -Wait -PassThru -NoNewWindow
if ($Process.ExitCode -ne 0) {
    throw "Ghostscript build failed with exit code $($Process.ExitCode)"
}
if (-not (Test-Path $Program)) {
    throw 'Ghostscript command was not created by the source build'
}

$Dependencies = Get-Content -Raw $DependencyReport
if ($Dependencies -match '(?i)(VCRUNTIME|MSVCP|UCRTBASE|api-ms-win-crt)') {
    throw "Ghostscript unexpectedly depends on a redistributable C/C++ runtime:`n$Dependencies"
}

try {
    New-Item -ItemType Directory -Force -Path (Join-Path $Staging 'bin') | Out-Null
    Copy-Item $Program (Join-Path $Staging 'bin\gswin64c.exe')
    Copy-Item -Path (Join-Path $SourceDirectory 'iccprofiles') -Destination $Staging -Recurse
    Copy-Item -Path (Join-Path $SourceDirectory 'LICENSE') -Destination (Join-Path $Staging 'LICENSE.ghostscript')
    Copy-Item -Path (Join-Path $SourceDirectory 'doc\COPYING') -Destination (Join-Path $Staging 'COPYING.ghostscript')

    python (Join-Path $ScriptDirectory 'make_runtime_bundle.py') $Staging $OutputZip
    if ($LASTEXITCODE -ne 0) {
        throw "runtime bundle creation failed with exit code $LASTEXITCODE"
    }
} finally {
    if (Test-Path $Staging) {
        Remove-Item -LiteralPath $Staging -Recurse -Force
    }
}
