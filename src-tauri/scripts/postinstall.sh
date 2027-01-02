#!/bin/sh
# Aplica a regra udev do controle sem esperar reconectar:
# recarrega as regras e redispara os dispositivos de entrada
# já existentes, para o gamepad atual ganhar a ACL da sessão.
# Falha aqui nunca quebra a instalação.
if command -v udevadm >/dev/null 2>&1; then
  udevadm control --reload-rules 2>/dev/null || true
  udevadm trigger --subsystem-match=input --action=change 2>/dev/null || true
fi
exit 0
