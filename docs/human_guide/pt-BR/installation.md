[README](../../../README.md) | Português | [English](../en/installation.md)

# Instalação

## Requisitos

- Linux com X11 ou Wayland.
- Um terminal truecolor moderno. O layout fica correto em 120×40 e utilizável em 80×24; tmux é suportado.
- `git` é opcional.
- `translate-shell` (`trans`) e `gawk` no `PATH` para tradução; o próprio `trans` precisa de `bash` ou `zsh`. O Robin reporta uma ferramenta ausente na inicialização e mantém todos os outros blocos funcionando.

## Compilar do código-fonte

```sh
cargo build --release
cargo install --path crates/robin
```

O binário é `robin`, e a versão vem do `Cargo.toml`. A toolchain é fixada em `rust-toolchain.toml`, então o `rustup` instala a correta na primeira compilação.

## A partir de uma release

Cada tag `v*` publica `robin-<tag>-x86_64-unknown-linux-gnu.tar.gz` e o respectivo `.sha256` na página de releases do GitHub. O arquivo contém o binário, o `README.md` e a `LICENSE`.

```sh
VERSION=v0.2.0
curl -LO "https://github.com/georgejrdev/Robin/releases/download/${VERSION}/robin-${VERSION}-x86_64-unknown-linux-gnu.tar.gz"
curl -LO "https://github.com/georgejrdev/Robin/releases/download/${VERSION}/robin-${VERSION}-x86_64-unknown-linux-gnu.tar.gz.sha256"
sha256sum -c "robin-${VERSION}-x86_64-unknown-linux-gnu.tar.gz.sha256"
tar -xzf "robin-${VERSION}-x86_64-unknown-linux-gnu.tar.gz"
install -Dm755 "robin-${VERSION}-x86_64-unknown-linux-gnu/robin" ~/.local/bin/robin
```

O binário da release é compilado no Ubuntu 22.04 (glibc 2.35), então roda no Ubuntu 22.04+ e no Debian 12+. Uma compilação em uma distribuição mais nova pode exigir uma glibc mais nova.

## Verificar a instalação

```sh
robin --version
robin --diagnostics
```

O `--diagnostics` imprime a versão, o caminho da configuração e se ela foi encontrada, o motor, o par de idiomas, o estado da raiz observada, os caminhos de `trans`, `gawk` e `git`, a contagem de idiomas embutida ao lado da contagem do `trans` instalado, as capacidades do terminal e o backend da área de transferência. Ele nunca imprime conteúdo de arquivos.

## Solução de problemas

| Sintoma | Causa | Correção |
| --- | --- | --- |
| O tradutor diz que o motor está ausente | `trans` não está no `PATH` | Instale `translate-shell`; rode `robin --diagnostics` de novo |
| Copiar não faz nada | O compositor não tem backend de área de transferência | Leia a mensagem no modal; no Wayland, use um compositor com suporte a data-control |
| O binário da release não inicia | glibc anterior a 2.35 | Compile do código-fonte nessa distribuição |
| O monitor mostra `n/a` | Nenhum driver de GPU suportado | Esperado; o resto do monitor continua funcionando |

Se o aplicativo sair sem restaurar o seu shell, rode `reset`. Isso é um bug que vale reportar com a saída de `robin --diagnostics`.
