# Convierte un PDF a PDF/A usando Ghostscript.
# Uso: .\pdf2pdfa.ps1 -In archivo.pdf [-Out salida.pdf] [-Flavor 1|2|3]
param(
  [Parameter(Mandatory)][string]$In,
  [string]$Out,
  [ValidateSet('1', '2', '3')][string]$Flavor = '2'
)

if (-not (Get-Command gs -ErrorAction SilentlyContinue)) {
  Write-Error "No se encontro Ghostscript. Instalarlo con: winget install ghostscript"
}

if (-not $Out) {
  $Out = [IO.Path]::ChangeExtension($In, '.pdfa.pdf')
}

# Nota: con Ghostscript >= 10, -dColorConversionStrategy/-dPDFSETTINGS
# son incompatibles con -dPDFA (rangecheck); no se usan.
& gs -o $Out -sDEVICE=pdfwrite "-dPDFA=$Flavor" -dCompatibilityLevel=1.4 $In

Write-Host "OK: $Out (PDF/A-${Flavor}b)"
