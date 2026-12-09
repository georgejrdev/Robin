[README](../../../README.md) | Português | [English](../en/README.md)

# Robin — guia do usuário

Robin é uma bancada de terminal operada por teclado para um repositório Linux. Ela mostra a árvore do repositório, os arquivos de uma pasta observada, o status e o log do git e a carga da máquina em uma só tela, e abre por cima deles um diff e um tradutor sem sair do teclado.

Este guia explica como instalar o Robin, o que cada bloco faz e como se mover por ele. O [README](../../../README.md) do projeto reúne as tabelas de referência: o mapa completo de teclas, as chaves de configuração, as variáveis de ambiente e os códigos de saída.

## Recursos

- Sete blocos: `[1]` a árvore do repositório, `[2]` os arquivos observados, `[3]` ferramentas, um monitor do sistema sem tecla, `[4]` status do git, `[5]` log do git, e um guia de atalhos abaixo de `[5]`.
- `[2]` acompanha uma raiz observada em tempo real e marca a linha alterada com `● M` ou `● N` até você selecioná-la ou abri-la.
- `[1]`, `[4]` e `[5]` se atualizam em menos de um segundo, com uma consulta de 5 s para a árvore e de 2 s para o git como reserva; a árvore mantém as pastas recolhidas e a seleção.
- A sobreposição de diff renderiza o diff da árvore de trabalho contra o repositório que contém o arquivo.
- O tradutor tem seletores independentes de origem e destino sobre 159 idiomas, colar, traduzir e copiar, e repete as próprias teclas nas duas últimas linhas.
- O git é opcional: sem um repositório, os painéis do git explicam o estado em vez de falhar.

O [README](../../../README.md) do projeto lista cada bloco e o mapa completo de teclas.

## O que você precisa

- Linux com X11 ou Wayland, e um terminal truecolor; tmux funciona.
- `git` é opcional: sem um repositório, os painéis do git mostram uma mensagem em vez de falhar.
- A tradução precisa de `translate-shell` (`trans`) e `gawk` no `PATH`, e o próprio `trans` precisa de `bash` ou `zsh`. Todos os outros blocos funcionam sem eles.

## Instalação

```sh
cargo install --path crates/robin
```

Veja [instalação](installation.md) para o pacote de uma release, a toolchain fixada e os passos de verificação.

## Primeira execução

```sh
cd ~/project
robin .
```

Sete blocos aparecem: `[1]` a árvore de arquivos, `[2]` os arquivos observados, `[3]` ferramentas, o monitor do sistema sem tecla, `[4]` status do git, `[5]` log do git, e um guia de atalhos abaixo de `[5]`. Pressione `1`–`5` para focar um bloco, `Tab` para circular e `q` para sair. [uso](usage.md) percorre cada bloco.

## Migrando de 0.1.0

A versão 0.2.0 muda três coisas que um usuário de retorno vai notar.

1. **Copiar é `Alt+Y` ou `Ctrl+Y`.** `Alt+C` não existe mais: ficava ao lado de `Ctrl+C`, que encerra.
2. **Letras simples escrevem.** No tradutor, `S`, `T`, `V` e `Y` inserem a letra agora, porque uma frase pode começar com qualquer uma delas. As ações passaram para combinações: `Alt+S` origem, `Alt+T` destino, `Alt+V` colar, `Alt+Y` copiar. `Ctrl+S` e `Ctrl+T` também não abrem mais a lista de idiomas.
3. **Caminhos relativos de observação seguem o repositório.** `--watch`, `watch_root`, `ROBIN_WATCH_ROOT` e o prompt `[A]` resolvem um caminho relativo contra a raiz do repositório, não contra o diretório de onde você iniciou. `--watch ../sibling` significa "a pasta ao lado deste repositório", e `~/logs` continua sendo a pasta de logs da sua home.

Os painéis do tradutor também perderam os prefixos `[1]`/`[2]`, que pareciam uma forma de alternar entre eles; os dois painéis são uma entrada e uma saída. Nada mais no mapa de teclas mudou.

## Onde ficam as teclas

O mapa completo de teclas está no [README](../../../README.md#keys) do projeto. Dentro do aplicativo, o painel abaixo de `[5]` lista as teclas da superfície que detém o teclado, e o tradutor repete as próprias teclas nas duas últimas linhas do modal.

## Configuração

O arquivo é `$XDG_CONFIG_HOME/robin/config.toml`, com fallback para `$HOME/.config/robin/config.toml`, e é opcional. A precedência é CLI > ambiente > arquivo > padrão, e chaves desconhecidas ou valores inválidos avisam e caem no padrão em vez de impedir a inicialização. O [README](../../../README.md#configuration) do projeto tabula as chaves de configuração e as variáveis de ambiente.

## Códigos de saída

| Código | Causa |
| --- | --- |
| `0` | `q`, `--help`, `--version`, `--diagnostics` |
| `1` | Erro de inicialização ou de terminal sem recuperação |
| `2` | Erro de uso |
| `101` | Panic |
| `129` | `SIGHUP` |
| `130` | `Ctrl-C` / `SIGINT` |
| `143` | `SIGTERM` |

O terminal é restaurado em todos os caminhos, inclusive panics e sinais.

## Privacidade

A tradução envia o texto que você submete para o motor configurado no `trans` (Google por padrão). O Robin não armazena chaves e não grava texto traduzido em disco nem em logs.

## Limitações

- Somente Linux na v1, sem suporte a mouse.
- A leitura da GPU é `n/a` quando não há driver suportado.
- Uma pasta com mais de 50.000 arquivos é recusada; observe uma pasta menor.
- O Robin nunca escreve no repositório e não guarda estado de sessão.
- O git roda somente leitura, mas um filtro de limpeza configurado no repositório pode rodar durante `git diff`, então observe apenas repositórios em que você confia.

## Licença

GNU Affero General Public License v3.0 ou posterior. Veja [LICENSE](../../../LICENSE).
