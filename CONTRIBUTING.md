# Contribuindo com o NexoPlay

Obrigado pelo interesse! O NexoPlay é um projeto pequeno e direto:
Python somente com biblioteca padrão, interface em HTML/CSS/JS puros e
uma fonte por lançador. Contribuições que mantêm essa simplicidade são
as mais bem-vindas.

## Como rodar

```bash
git clone https://github.com/Padokazzz/nexoplay.git
cd nexoplay
python3 -m unittest discover -s tests -v
PYTHONPATH=src python3 -m nexoplay --demo
```

## Fluxo de trabalho

1. Crie uma branch curta a partir de `main`:
   `feat/<assunto>`, `fix/<assunto>` ou `docs/<assunto>`.
2. Faça commits pequenos e bem descritos, no padrão
   [Conventional Commits](https://www.conventionalcommits.org/pt-br/):
   `feat(fontes): ...`, `fix(ui): ...`, `docs: ...`.
   A descrição do commit deve explicar o porquê, não só o quê.
3. Rode os testes antes de abrir o pull request.
4. Abra o PR para `main` explicando o que muda e como você testou.

## Adicionando uma fonte nova

Cada fonte é um módulo em `src/nexoplay/sources/` com uma função:

```python
def discover(config: Config) -> list[Game]:
    ...
```

Regras para fontes:

- Leia somente dados locais do lançador (ou API oficial com credencial
  do próprio usuário). Nunca peça senha de conta de loja.
- Tolere ausência e formato inesperado: retorne lista vazia em vez de
  levantar exceção. Uma fonte quebrada não pode derrubar a central.
- Monte o `launch_command` no servidor, delegando ao lançador de origem.
- Inclua um teste com dados de exemplo em `tests/`.

## O que não entra

- Dependências de runtime novas sem discussão prévia em issue.
- Coleta de telemetria, contas próprias ou qualquer envio de dados
  para fora da máquina do usuário.
- Download de jogos/ROMs ou qualquer facilitação de pirataria: o
  NexoPlay só organiza o que o usuário já tem.
