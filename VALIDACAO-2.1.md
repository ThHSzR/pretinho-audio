# Validação da atualização 2.1

Registro de 13/12/2026. O [registro da versão 2.0](VALIDACAO.md) permanece como histórico; suas medições de RAM e tamanho não representam uma medição da versão 2.1.

## Verificações locais — PASSOU

Windows x64, Rust 1.100.1, GNU-LLVM/MinGW. Perfis de teste separados da instalação 2.0 em uso.

| Comando/verificação | Evidência |
| --- | --- |
| `cargo fmt --all --check` | Formatação verificada |
| `cargo clippy --all-targets -- -D warnings` | Sem avisos |
| `cargo test --locked` | 25 testes passaram: 2 da biblioteca, 6 da interface, 5 de descoberta/pesquisa e 12 de integração/modelos |
| Busca por nome | Texto comum vai para a pesquisa; URLs vão para análise. Entradas inválidas e lotes mistos recebem erro |
| Seleção nos widgets reais | Pesquisa começa sem seleção; clicar no título marca a opção; adicionar inclui somente a escolhida e seleciona o novo trabalho na fila, sem reaproveitar a seleção anterior |
| Enter | Digitar nome e pressionar Enter aciona pesquisa do YouTube |
| Área de transferência | Falhas e texto sem link preservam a pesquisa digitada. Link válido preenche o campo e inicia análise, sem baixar automaticamente antes da confirmação |
| Cancelamento | Uma resposta de busca antiga não substitui resultados de uma busca nova |
| Resolução mínima | A seleção e inclusão de resultados foram exercitadas em 950 × 650 |
| Funções avançadas | Importação, exportação e inclusão de vários links permanecem acessíveis no menu Mais opções |
| WebP | Imagem WebP é decodificada; imagens pequenas não são ampliadas pelo carregador de miniaturas |
| Regressões | Oito formatos de saída, tags/capa, pausa e retomada HTTP Range, deduplicação, preservação de mídia e recuperação do estado continuam passando |

Os testes de clipboard usam um leitor substituível; não sobrescrevem a área de transferência global. Os testes da interface usam `egui_kittest` sobre os widgets reais. Isso não é um registro de operação humana da interface.

## Pesquisa e miniaturas reais — PASSOU

A janela nativa foi aberta com perfil de teste e a pesquisa **Daft Punk Get Lucky**. O aplicativo retornou **10 resultados e carregou as 10 miniaturas**, confirmados pelo diagnóstico do modo de captura. A captura OpenGL foi inspecionada visualmente e está em [pesquisa-youtube.png](assets/pesquisa-youtube.png). São resultados da fonte na data do teste; não são dados simulados.

Também foram renderizados e inspecionados a tela inicial, o tema claro e a primeira abertura. O caminho `C:\Músicas\Pretinho Audio` nas imagens é um destino de exemplo.

## Pesquisa → arquivo real — PASSOU

O executável nativo pesquisou **Big Buck Bunny 60fps 4K official Blender Foundation**, retornou 10 opções e encontrou o identificador público `aqz-KE-bpKQ`. O link canônico dessa opção foi usado no fluxo de download/conversão. O perfil terminou com um trabalho concluído e MP3 de **25.457.477 bytes**, duração **634,656 s**, verificados pelo FFprobe.

O teste de seleção na interface e o teste de rede são verificações complementares; não se afirma que um operador humano clicou nessa busca até o download. Conteúdo e disponibilidade do YouTube podem mudar.

## Atualização e compatibilidade

O aplicativo continua usando o schema 2. Os novos campos de título exibido e canal possuem valores padrão para ler entradas antigas. Nenhuma rotina nova move músicas ou apaga a fila. O instalador Windows possui uma guarda para pedir o fechamento do aplicativo antes de atualizar arquivos em uso.

O workflow compila e testa Windows x64/MSVC, macOS Intel/Apple Silicon e Linux x64/ARM64. A publicação por tag continua condicionada ao sucesso dos cinco alvos. Execuções em runners não substituem validação em toda versão de sistema e hardware.

## Compilações e pacote — PASSOU

Na [execução de CI da implementação](https://github.com/ThHSzR/pretinho-audio/actions/runs/49194228921), commit `87e1123`, os cinco alvos concluíram testes e empacotamento com sucesso. Foram 25 testes por alvo; Linux e macOS também abriram/renderizaram a janela nativa, e Windows verificou instalação silenciosa, atalho do menu Iniciar e diagnóstico do executável instalado.

O pacote Windows GNU-LLVM gerado localmente passou pelo diagnóstico dos quatro auxiliares com `PRETINHO_TOOL_DIR` removido do ambiente. O executável empacotado retornou 10 resultados na busca real e decodificou uma miniatura da fonte em 320 × 180. O teste não substituiu a instalação 2.0 aberta no computador do usuário.

O instalador local foi compilado com NSIS. O pacote publicado utiliza a compilação MSVC do CI; os hashes definitivos ficam na release.

## Pacote Windows MSVC final — PASSOU

O commit final `7ecdb1a` passou novamente nos cinco alvos na [execução da branch principal](https://github.com/ThHSzR/pretinho-audio/actions/runs/49195298769). Os mesmos 25 testes foram executados em cada alvo, além do empacotamento e das verificações específicas de cada sistema.

O artefato Windows da tag `v2.1.0` foi baixado do CI e extraído integralmente. Com perfil separado e sem `PRETINHO_TOOL_DIR`, `Pretinho Audio.exe --diagnostics` confirmou os quatro auxiliares incluídos. `--test-search "Daft Punk Get Lucky"` retornou 10 resultados, e `--test-thumbnail` decodificou uma das miniaturas reais em 320 × 180. O executável MSVC possui **8.800.256 bytes**; o instalador NSIS, **70.547.985 bytes**. Tamanho de arquivo não é uma medição de RAM.

A instalação 2.0 em uso não foi substituída. A instalação silenciosa, o atalho do menu Iniciar e o diagnóstico do executável instalado foram verificados no runner Windows isolado do CI.

## Publicação e downloads — PASSOU

A [execução da tag v2.1.0](https://github.com/ThHSzR/pretinho-audio/actions/runs/49195298771), no commit `7ecdb1a`, terminou com sucesso nos cinco alvos e no job de publicação. A primeira tentativa **falhou no envio do artefato macOS Intel**, com erro de conexão `EPIPE` e timeout do serviço de artefatos, após os testes passarem. Esse job foi reexecutado; testes, abertura da interface, empacotamento e envio passaram na segunda tentativa. Os outros quatro alvos não precisaram ser repetidos.

A [release pública 2.1.0](https://github.com/ThHSzR/pretinho-audio/releases/tag/v2.1.0) contém os 12 pacotes referenciados no README e `SHA256SUMS.txt`. Todos os 12 links responderam HTTP 200 com o tamanho esperado. Os hashes do manifesto coincidem com os digests da API do GitHub. Os arquivos Windows armazenados localmente foram também verificados pelo conteúdo, confirmando que o artefato MSVC testado é o pacote publicado.

SHA-256 do instalador Windows:

```text
c5491fffbd7fac3ebd44d5029ca861f61eb04d8468bf2c9fae62e9d455dcafef
```
