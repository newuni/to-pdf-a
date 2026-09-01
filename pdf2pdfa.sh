#!/bin/sh
# Convierte un PDF a PDF/A usando Ghostscript.
# Uso: pdf2pdfa.sh <archivo.pdf> [salida.pdf] [flavor 1|2|3]
set -e

[ $# -lt 1 ] && { echo "uso: $0 <archivo.pdf> [salida.pdf] [flavor 1|2|3]"; exit 1; }

IN="$1"
OUT="${2:-${IN%.pdf}.pdfa.pdf}"
FLAVOR="${3:-2}"

command -v gs >/dev/null 2>&1 || {
  echo "error: no se encontro Ghostscript. Instalalo con:" >&2
  echo "  brew install ghostscript   (macOS)" >&2
  echo "  sudo apt install ghostscript (Linux)" >&2
  echo "  winget install ghostscript   (Windows)" >&2
  exit 1
}

case "$FLAVOR" in
  1|2|3) ;;
  *) echo "error: flavor invalido '$FLAVOR' (usa 1, 2 o 3)" >&2; exit 1 ;;
esac

# Nota: con Ghostscript >= 10, -dColorConversionStrategy/-dPDFSETTINGS
# son incompatibles con -dPDFA (rangecheck); no se usan.
gs -o "$OUT" -sDEVICE=pdfwrite -dPDFA="$FLAVOR" -dCompatibilityLevel=1.4 "$IN"

echo "OK: $OUT (PDF/A-${FLAVOR}b)"
