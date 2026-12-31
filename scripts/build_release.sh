#!/usr/bin/env bash
# Gera os artefatos do release em dist/:
#   nexoplay-<versão>.tar.gz  código + instalador
#   nexoplay.pyz              executável único (zipapp, só Python)
#   SHA256SUMS                somas de verificação
set -euo pipefail

cd "$(dirname "$0")/.."
VERSION="$(cat VERSION)"
DIST="dist"
STAGE="${DIST}/nexoplay-${VERSION}"
rm -rf "${DIST}"
mkdir -p "${STAGE}"

python3 -m unittest discover -s tests

cp -r src tests packaging scripts README.md LICENSE CHANGELOG.md \
      CONTRIBUTING.md pyproject.toml install.sh VERSION "${STAGE}/"
find "${STAGE}" -name __pycache__ -type d -prune -exec rm -rf {} +

# zipapp: um único arquivo executável, sem dependências
python3 -m zipapp src -m "nexoplay.app:main" -p "/usr/bin/env python3" \
  -o "${DIST}/nexoplay.pyz"
chmod +x "${DIST}/nexoplay.pyz"
cp "${DIST}/nexoplay.pyz" "${STAGE}/nexoplay.pyz"

tar -czf "${DIST}/nexoplay-${VERSION}.tar.gz" -C "${DIST}" "nexoplay-${VERSION}"
rm -rf "${STAGE}"
(cd "${DIST}" && sha256sum "nexoplay-${VERSION}.tar.gz" nexoplay.pyz > SHA256SUMS)

echo "Release ${VERSION} em ${DIST}/:"
ls -lh "${DIST}"
