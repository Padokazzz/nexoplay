#!/usr/bin/env bash
# Instalador do NexoPlay para o usuário atual (sem sudo).
# Uso: ./install.sh   (a partir da pasta extraída do release ou do clone)
set -euo pipefail

cd "$(dirname "$0")"
BIN_DIR="${HOME}/.local/bin"
APP_DIR="${HOME}/.local/share/applications"
mkdir -p "${BIN_DIR}" "${APP_DIR}"

if [ -f "nexoplay.pyz" ]; then
  install -m 0755 "nexoplay.pyz" "${BIN_DIR}/nexoplay"
elif command -v python3 >/dev/null 2>&1; then
  python3 -m pip install --user --upgrade . >/dev/null
  echo "Instalado via pip (usuário)."
else
  echo "Python 3.10+ não encontrado. Instale o Python e tente de novo." >&2
  exit 1
fi

sed "s|__BIN__|${BIN_DIR}/nexoplay|" packaging/nexoplay.desktop \
  > "${APP_DIR}/nexoplay.desktop"

echo "NexoPlay instalado."
echo "Abra pelo menu de aplicativos ou rode: nexoplay --kiosk"
echo "Para adicionar à Steam: Jogos > Adicionar jogo não-Steam > ${BIN_DIR}/nexoplay"
