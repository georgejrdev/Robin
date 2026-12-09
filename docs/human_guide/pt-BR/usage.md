[README](../../../README.md) | Português | [English](../en/usage.md)

# Uso

## Início

```sh
robin [PATH] [OPTIONS]
```

`PATH` é o diretório inicial e assume o diretório atual. Ele precisa existir e ser um diretório, senão o Robin sai com status 1. Dentro de um repositório, esse diretório é a raiz observada por padrão; fora dele, a árvore continua listando arquivos e os painéis do git informam que não há repositório.

`--watch <DIR>` aponta a raiz observada para outro lugar, `--config <FILE>` lê outro arquivo de configuração e `--diagnostics` imprime o ambiente e sai. O [README](../../../README.md#usage) do projeto tabula todas as opções.

## Como se mover

Sete blocos dividem a tela: `[1]` a árvore de arquivos, `[2]` os arquivos observados, `[3]` ferramentas, o monitor do sistema sem tecla, `[4]` status do git, `[5]` log do git, e o guia de atalhos abaixo de `[5]`.

- `1`–`5` focam um bloco numerado; `Tab` e `Shift-Tab` circulam entre eles.
- `j` / `k` ou `Up` / `Down` movem a seleção; `Home` / `End` e `PageUp` / `PageDown` saltam.
- `a` executa a ação do bloco focado: re-aponta o `[2]` ou abre o tradutor a partir do `[3]`.
- `d` ou `Enter` abre o diff do arquivo selecionado.
- `q` sai com status 0; `Ctrl-C` sai com status 130.
- `Ctrl-Z` suspende o Robin; `SIGCONT` o retoma.

O guia abaixo de `[5]` sempre descreve a superfície que detém o teclado, então ele muda assim que um modal abre.

## A árvore de arquivos

`[1]` lista o repositório, respeitando o `.gitignore`, ocultando o `.git` e não seguindo symlinks. `Left` / `Right` recolhem e expandem um diretório, e `d` ou `Enter` abre o diff do arquivo selecionado.

A árvore se atualiza quando os arquivos mudam, e uma consulta de 5 s cobre o que o observador de arquivos não vê. Uma atualização mantém as pastas recolhidas, o caminho selecionado e a posição da rolagem, então uma compilação rodando em outro terminal não move o cursor.

## Os arquivos observados

`[2]` lista todos os arquivos sob a raiz observada — dentro ou fora de um repositório, sem filtro de extensão. Linhas aparecem e desaparecem conforme os arquivos são criados, alterados ou removidos.

Um arquivo alterado desde a última vez em que a linha foi selecionada carrega `● M` (modificado, amarelo) ou `● N` (criado, verde); a marca some quando você seleciona ou abre a linha. O caminho é mostrado relativo à raiz observada, quebrado em no máximo três linhas, e o título do diff mostra o caminho completo.

Uma pasta com mais de 50.000 arquivos é recusada com uma mensagem em vez de ser listada. Aponte o `[2]` para uma pasta menor.

## Observar outra pasta

Há quatro formas de mover a raiz observada:

| Onde | Como |
| --- | --- |
| Inicialização | `robin . --watch ../sibling` |
| `[2]` | Pressione `a`, digite um caminho, `Enter` para confirmar, `Esc` para cancelar |
| Arquivo de configuração | `watch_root = "../sibling"` |
| Ambiente | `ROBIN_WATCH_ROOT=../sibling` |

O caminho é absoluto, começa com `~/` (ou é `~` sozinho para o seu diretório home), ou é relativo à raiz do repositório — o diretório inicial quando não há repositório. `robin --diagnostics` imprime o caminho absoluto resolvido.

Um diff é sempre resolvido contra o repositório que contém o arquivo selecionado, então observar outro repositório ainda mostra o diff desse repositório, em vez da mensagem de "fora do repositório".

## Ferramentas e o monitor do sistema

`[3]` lista as ferramentas externas que o Robin usa e se cada uma foi encontrada; `a` ou `Enter` abre o tradutor.

O bloco sem tecla ao lado mostra CPU, GPU e RAM. Uma máquina sem driver de GPU suportado mostra `n/a` na GPU, e o resto do monitor continua funcionando. O bloco não tem teclas porque não tem ações.

## Painéis do git

`[4]` mostra o status da árvore de trabalho e `[5]` o log. Os dois são somente leitura e nunca escrevem no repositório.

Eles se atualizam em eventos de arquivo, com uma consulta de 2 s como reserva, e mantêm o último dado bom quando uma chamada ao git falha. Sem um repositório, os dois painéis explicam o estado em vez de falhar.

O Robin roda o `git` somente leitura, mas o git pode executar um filtro de limpeza configurado no repositório durante `git diff`. Observe apenas repositórios em que você confia.

## Diff

`d` ou `Enter` no `[1]` ou no `[2]` abre o diff da árvore de trabalho do arquivo selecionado.

| Tecla | Ação |
| --- | --- |
| `j` / `k`, `Up` / `Down` | Rolam uma linha |
| `PageUp` / `PageDown` | Rolam dez linhas |
| `Home` / `End` | Primeira ou última linha |
| `Esc` ou `q` | Fecham |

Linhas adicionadas e removidas mantêm o glifo e recebem fundos distintos. Um diff acima de 2 MiB ou de 20.000 linhas, ou um arquivo binário, recebe um estado explícito em vez de um truncamento silencioso.

## Traduzir

`a` ou `Enter` no `[3]` abre o tradutor. O modal tem um painel de entrada e um de saída — `Original` e `Result` —, cada um com o próprio idioma.

| Tecla | Ação |
| --- | --- |
| Caracteres imprimíveis | Escrevem na entrada |
| `Enter` | Traduz |
| `Alt+V` / `Ctrl+V` | Colam a área de transferência e traduzem |
| `Alt+Y` / `Ctrl+Y` | Copiam o resultado |
| `Alt+S` | Escolhe o idioma de origem |
| `Alt+T` | Escolhe o idioma de destino |
| `Ctrl+U` | Limpa a entrada |
| `Esc` | Fecha o modal |

Toda ação é uma combinação: `v`, `y`, `s` e `t` simples sempre escrevem, porque uma frase pode começar com qualquer uma delas. O modal repete essas teclas nas duas últimas linhas.

A lista de idiomas contém os 159 idiomas que o `trans` reporta, mostrados como `English name (code)`. Digite para filtrar por código, nome em inglês ou nome nativo; `Ctrl+J` / `Ctrl+K` e `Ctrl+N` / `Ctrl+P` movem; `Enter` seleciona; `Esc` cancela e mantém o valor anterior. A lista abre no idioma atual e desenha uma barra de rolagem sempre que o conjunto filtrado não cabe.

A tradução roda o `trans -b` localmente, com o texto na entrada padrão e um timeout de 10 s. Se o `trans` estiver ausente, o modal avisa e o resto do Robin continua funcionando.

## Configuração

O arquivo é `$XDG_CONFIG_HOME/robin/config.toml`, com fallback para `$HOME/.config/robin/config.toml`, e é opcional. A precedência é CLI > ambiente > arquivo > padrão.

Chaves desconhecidas, códigos de idioma desconhecidos e valores inválidos avisam e caem no padrão em vez de impedir a inicialização. O [README](../../../README.md#configuration) do projeto tabula as chaves de configuração e as variáveis de ambiente.

## Logs e diagnóstico

Os logs vão para `$XDG_STATE_HOME/robin/robin.log`, com fallback para `$HOME/.local/state/robin/robin.log`. O nível é `warn` por padrão e o `ROBIN_LOG` o eleva. O arquivo rotaciona em 1 MiB, mantém três arquivos, é criado com modo `0600` e nunca contém conteúdo de arquivos nem texto traduzido.

```sh
robin --diagnostics
```

Ele imprime os fatos que um relato de bug precisa — versão, caminho da configuração, motor, par de idiomas, raiz observada, caminhos das ferramentas, contagens de idiomas, capacidades do terminal e backend da área de transferência — e nunca conteúdo de arquivos.

## Solução de problemas

| Sintoma | Causa | Correção |
| --- | --- | --- |
| O tradutor reporta um motor ausente | `trans` não está no `PATH` | Instale `translate-shell` e rode `robin --diagnostics` de novo |
| Copiar não faz nada | O compositor não oferece backend de área de transferência | Leia a mensagem no modal; no Wayland, use um compositor com suporte a data-control |
| A GPU mostra `n/a` | Nenhum driver de GPU suportado | Esperado; CPU e RAM continuam funcionando |
| O `[2]` recusa uma pasta | Mais de 50.000 arquivos | Observe uma pasta menor |
| O diff reporta grande demais ou não texto | Acima de 2 MiB ou 20.000 linhas, ou arquivo binário | Use `git diff` em um terminal |
| O shell fica quebrado após um crash | O terminal não foi restaurado | Rode `reset` e reporte com `robin --diagnostics` |
