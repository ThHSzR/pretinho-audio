# Validação da versão nativa 2.0.0

Registro de 13/12/2026. Resultados observados; não são uma promessa de compatibilidade com todo hardware ou serviço de origem.

## Testes locais — PASSOU

Ambiente Windows x64, Rust 1.100.1, alvo `x86_64-pc-windows-gnullvm` com LLVM-MinGW. O CI usa MSVC para distribuir o Windows.

| Verificação | Resultado observado |
| --- | --- |
| `cargo fmt --all --check` | Sem divergências |
| `cargo clippy --all-targets -- -D warnings` | Sem avisos |
| `cargo test --locked` | 14 testes passaram: 1 do motor, 2 da interface e 11 de integração/modelos |
| `cargo build --release --locked` | Executável nativo gerado e iniciado no Windows |
| FFmpeg/FFprobe reais | MP3, M4A, AAC, Opus, OGG, FLAC, WAV e original; tags, capa incorporada e backup de edição verificados |
| Download HTTP real | Pausa após mais de 512 KiB, arquivo parcial não vazio, estado persistido pausado, retomada com requisição HTTP Range e MP3 final |
| Persistência e segurança de arquivos | Recuperação de estado, leitura do schema anterior, deduplicação, CSV com proteção de fórmulas e colisões sem sobrescrever mídia |
| Acompanhamentos | Desativar ou remover uma fonte impede que uma análise pendente inclua faixas posteriormente |
| Widgets reais via `egui_kittest` | Primeira abertura, confirmação do destino, preferências, tema claro, link inválido, início da fila, conversão e acesso à biblioteca |
| Renderização nativa | Capturas pelo framebuffer OpenGL do próprio aplicativo nos temas claro/escuro e na primeira abertura |

Os testes de interface usam os widgets reais em um harness automatizado. A tentativa adicional com Computer Use foi interrompida por Escape; não houve validação manual completa por essa ferramenta. Não se afirma que a pesquisa pela tecla Windows ou a caixa opcional de atalho foram acionadas manualmente.

## YouTube — PASSOU

Foi executado o comando interno `--test-download` com o vídeo público [Big Buck Bunny, Blender Foundation](https://www.youtube.com/watch?v=aqz-KE-bpKQ), em perfil e pasta de teste isolados. O aplicativo nativo concluiu a fila e produziu MP3 de **25.457.477 bytes**, com **634,656 s** e áudio **320.000 bit/s**, confirmados pelo FFprobe. O arquivo inclui tags e imagem MJPEG de capa. Não foram usados cookies, credenciais nem sessão do navegador.

Esse resultado comprova esse fluxo e essa fonte na data do teste. Os extratores e a disponibilidade das plataformas podem mudar.

## Medição local

A medição de RAM usou a compilação release GNU-LLVM, janela de 1280 × 830, primeira abertura, fila vazia e cerca de 10,19 s de amostragem. Não foi um teste durante conversão ou download.

| Medida | Valor |
| --- | --- |
| Executável do aplicativo na medição | 7.486.464 bytes — 7,14 MiB |
| Working set, mediana | 101.371.904 bytes — 96,68 MiB |
| Memória privada, mediana | 102.645.760 bytes — 97,89 MiB |
| CPU no intervalo ocioso | O contador não registrou aumento mensurável; isso não significa consumo sempre zero |
| Instalador nativo local após as correções | 70.070.152 bytes — 66,82 MiB |
| Instalador do protótipo Electron local | 189.524.673 bytes — 180,74 MiB |

A comparação de instaladores inclui diferenças de empacotamento e compressão. Não houve comparação de RAM com o protótipo nem benchmark contra o MediaHuman. FFmpeg/FFprobe representam boa parte da distribuição. O tamanho MSVC publicado pode diferir do pacote GNU-LLVM medido localmente.

## Instalação Windows — PASSOU

O instalador local foi executado silenciosamente em diretório isolado, após confirmar a ausência de uma instalação e de atalhos anteriores. Foram verificados o executável instalado, registro por usuário, existência do atalho do menu Iniciar e seu `TargetPath`. O executável instalado passou pelo diagnóstico dos quatro auxiliares e converteu um WAV real para MP3 sem depender da pasta de ferramentas do código-fonte.

A desinstalação silenciosa removeu o executável, registro e atalho. O MP3 e `state.json` permaneceram com os mesmos hashes SHA-256. A opção de ícone na área de trabalho está implementada no assistente NSIS; a interação visual com essa caixa não foi executada manualmente.

## Compilações multiplataforma — PASSOU

[Execução de CI da implementação nativa](https://github.com/ThHSzR/pretinho-audio/actions/runs/49063629362), commit `a51da7f`:

| Alvo | Testes | Verificações adicionais | Pacotes |
| --- | --- | --- | --- |
| Windows x64 / MSVC | 14 passaram | Diagnóstico, instalação silenciosa, atalho do menu Iniciar, diagnóstico do executável instalado | Setup e ZIP |
| macOS Intel | 14 passaram | Abertura/renderização nativa, bundle e assinatura ad hoc | DMG e ZIP |
| macOS Apple Silicon | 14 passaram | Abertura/renderização nativa, bundle e assinatura ad hoc | DMG e ZIP |
| Linux x64 | 14 passaram | Abertura/renderização em Xvfb | DEB, AppImage e tar.gz |
| Linux ARM64 | 14 passaram | Abertura/renderização em Xvfb | DEB, AppImage e tar.gz |

O fluxo de release repete as verificações para a tag publicada e só publica se os cinco alvos passarem. As capturas dos runners Linux e macOS também foram inspecionadas visualmente; não houve operação manual em um computador macOS/Linux de uso diário.

## Release publicada — PASSOU

A [release v2.0.0](https://github.com/ThHSzR/pretinho-audio/releases/tag/v2.0.0), commit `9e0f038`, foi publicada após os cinco alvos passarem novamente na [execução da tag](https://github.com/ThHSzR/pretinho-audio/actions/runs/49064241553).

Os 12 links de pacotes responderam HTTP 200 com o tamanho esperado. Os SHA-256 do manifesto foram conciliados com os digests dos 12 assets calculados pelo GitHub. O instalador Windows foi baixado e teve seu hash calculado localmente:

```text
Pretinho-Audio-2.0.0-Windows-x64-Setup.exe
70.050.179 bytes
SHA-256: bf8fdad4b70f27e6e310ce1736ad357cb9ac82f6eabd03ba6b43a73f03c07e9e
```

Esse pacote oficial MSVC passou também pelo teste local de instalação, atalho do menu Iniciar, diagnóstico dos auxiliares, conversão WAV → MP3 e desinstalação com preservação dos hashes da música e da fila. A instalação de teste foi removida; o instalador publicado permanece disponível para instalação pelo usuário.

## Limites da validação

Não foram testados todos os sites suportados por yt-dlp, todas as versões de Windows/macOS/Linux, Windows ARM por emulação ou todo ambiente de bandeja Linux. A reprodução sonora não foi validada por escuta humana nem coberta por testes com todos os codecs. Assinatura comercial, notarização Apple, login de navegador, Spotify/iTunes e capítulos não fazem parte desta versão.

As capturas do README mostram o aplicativo real com fila vazia e um caminho de destino de exemplo. Não representam downloads ou progresso simulado.
