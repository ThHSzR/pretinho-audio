# Pretinho Audio — Rust nativo

**Baixe, converta e organize áudio em um aplicativo de desktop nativo.** Interface em português, fila persistente, playlists, metadados, capas e destino das músicas visível na tela inicial.

A versão **2.1** simplifica a tela principal e adiciona pesquisa por nome no YouTube e o botão **Colar link**.

O aplicativo e a interface são escritos em **Rust + egui**. A versão 2 substitui o protótipo Electron: não embarca Chromium, WebView, Node.js nem servidor web. A interface redesenha quando há mudanças; downloads e conversões rodam em workers separados.

![Interface nativa do Pretinho Audio](assets/screenshot.png)

[Pesquisa no YouTube](assets/pesquisa-youtube.png) · [Primeira abertura](assets/primeira-abertura.png) · [Tema claro](assets/tema-claro.png) · [Validação da atualização](VALIDACAO-2.1.md)

## Download

Os pacotes prontos incluem yt-dlp, FFmpeg, FFprobe e QuickJS-NG. **Não é necessário instalar Rust, Python ou outras ferramentas para usar o programa.**

| Sistema | Instalar | Outras opções |
| --- | --- | --- |
| Windows 10/11 x64 | [Instalador em português](https://github.com/ThHSzR/pretinho-audio/releases/download/v2.1.0/Pretinho-Audio-2.1.0-Windows-x64-Setup.exe) | [ZIP portátil](https://github.com/ThHSzR/pretinho-audio/releases/download/v2.1.0/Pretinho-Audio-2.1.0-Windows-x64.zip) |
| macOS Apple Silicon | [DMG arm64](https://github.com/ThHSzR/pretinho-audio/releases/download/v2.1.0/Pretinho-Audio-2.1.0-macOS-arm64.dmg) | [ZIP arm64](https://github.com/ThHSzR/pretinho-audio/releases/download/v2.1.0/Pretinho-Audio-2.1.0-macOS-arm64.zip) |
| macOS Intel | [DMG x64](https://github.com/ThHSzR/pretinho-audio/releases/download/v2.1.0/Pretinho-Audio-2.1.0-macOS-x64.dmg) | [ZIP x64](https://github.com/ThHSzR/pretinho-audio/releases/download/v2.1.0/Pretinho-Audio-2.1.0-macOS-x64.zip) |
| Linux x64 | [DEB](https://github.com/ThHSzR/pretinho-audio/releases/download/v2.1.0/Pretinho-Audio-2.1.0-Linux-x64.deb) | [AppImage](https://github.com/ThHSzR/pretinho-audio/releases/download/v2.1.0/Pretinho-Audio-2.1.0-Linux-x64.AppImage) · [tar.gz](https://github.com/ThHSzR/pretinho-audio/releases/download/v2.1.0/Pretinho-Audio-2.1.0-Linux-x64.tar.gz) |
| Linux ARM64 | [DEB arm64](https://github.com/ThHSzR/pretinho-audio/releases/download/v2.1.0/Pretinho-Audio-2.1.0-Linux-arm64.deb) | [AppImage arm64](https://github.com/ThHSzR/pretinho-audio/releases/download/v2.1.0/Pretinho-Audio-2.1.0-Linux-arm64.AppImage) · [tar.gz arm64](https://github.com/ThHSzR/pretinho-audio/releases/download/v2.1.0/Pretinho-Audio-2.1.0-Linux-arm64.tar.gz) |

[Todas as versões, hashes e notas](https://github.com/ThHSzR/pretinho-audio/releases) · [Compilações e testes](https://github.com/ThHSzR/pretinho-audio/actions)

Só considere um pacote publicado quando ele estiver listado na release. Os links desta tabela se referem à versão 2.1.0. Não há pacotes Android, iOS ou 32 bits. Windows ARM pode executar o pacote x64 por emulação, mas não foi validado em hardware ARM Windows.

## Instalação

### Windows

1. Execute o arquivo `Pretinho-Audio-2.1.0-Windows-x64-Setup.exe`.
2. No assistente, escolha se deseja **Criar ícone na área de trabalho**. O atalho do **menu Iniciar** é criado automaticamente: pesquise **Pretinho Audio** pela tecla Windows.
3. O programa é instalado por usuário, sem escolher uma pasta e sem exigir administrador, em `%LOCALAPPDATA%/Programs/Pretinho Audio`.
4. Na primeira abertura, escolha onde salvar as músicas ou aceite a sugestão da pasta Músicas.
5. Na tela da fila, o campo **Salvar músicas em** e o botão **Escolher pasta** ficam logo abaixo do título.

A pasta do programa e o destino dos áudios são independentes. Alterar o destino vale para novas faixas; músicas existentes e trabalhos já adicionados mantêm seus caminhos.

Com **Fechar para a bandeja** habilitado, fechar a janela mantém os trabalhos ativos. Use o menu da bandeja para abrir, iniciar, pausar ou sair. Abrir o programa novamente também traz a janela existente à frente, sem criar uma segunda instância para o mesmo perfil.

Desinstale em **Configurações → Aplicativos**. Músicas, fila, preferências e parciais são preservados. O ZIP portátil pode ser extraído e aberto por `Pretinho Audio.exe`; ele não instala atalhos nem registra o programa no menu Iniciar.

### macOS

Abra o DMG, arraste **Pretinho Audio** para **Aplicativos** e abra pelo Finder ou pela busca do sistema. Escolha o pacote Intel ou Apple Silicon conforme o processador. A primeira abertura solicita a pasta das músicas.

O bundle possui assinatura ad hoc para integridade local, sem certificado Developer ID nem notarização Apple. O Gatekeeper pode exigir aprovação explícita em **Ajustes do Sistema → Privacidade e Segurança**, após tentar abrir o aplicativo. A versão não inclui certificado comercial.

### Linux

Em Debian/Ubuntu, instale o DEB para registrar o programa no menu de aplicativos:

```bash
sudo apt install ./Pretinho-Audio-2.1.0-Linux-x64.deb
```

Troque `x64` por `arm64` se necessário. Para o AppImage:

```bash
chmod +x Pretinho-Audio-2.1.0-Linux-x64.AppImage
./Pretinho-Audio-2.1.0-Linux-x64.AppImage
```

O AppImage exige FUSE no host. O tar.gz é uma alternativa portátil: extraia o diretório inteiro e execute `pretinho-audio`. As compilações Linux usam Ubuntu 24.04/glibc; não são pacotes Alpine/musl. A interface requer OpenGL e bibliotecas gráficas do desktop. A bandeja depende do suporte a StatusNotifier/AppIndicator do ambiente; se ela não puder ser criada, fechar a janela encerra o programa para evitar deixá-lo inacessível.

No Linux, os seletores de pasta e arquivos usam `xdg-desktop-portal` e um backend compatível com o ambiente (GNOME, KDE ou GTK). Desktops mínimos podem precisar instalar/configurar esses componentes para que os diálogos abram.

## Usar

1. No campo **Link ou nome da música**, cole um link ou digite o nome da música/artista. Clique em **Buscar** ou pressione **Enter**.
2. Nomes são pesquisados no YouTube. O programa mostra até **10 resultados** com miniaturas, título, duração e canal/artista quando informados pela fonte. A interface continua inteiramente nativa.
3. Na pesquisa, nenhuma opção vem marcada. Clique no título, na miniatura ou na caixa de seleção e use **Adicionar à fila**. É possível escolher uma ou várias músicas; a ordem dos resultados é preservada.
4. Para um link já copiado, clique em **Colar link**. O botão lê a área de transferência e busca as faixas em uma única ação. Ele não inicia um download sem a seleção/confirmação; a preferência de início automático continua valendo após adicionar à fila.
5. Confira o destino visível em **Salvar músicas em**. O padrão é **MP3, 320 kbps, um download por vez**.
6. Use **Baixar fila**. Com seleção, o botão atua nas faixas selecionadas. Durante um trabalho, ele muda para **Pausar fila** ou **Pausar selecionadas**.

**Mais opções** guarda arquivos locais, inclusão de vários links, importação TXT/CSV, exportação CSV, filtros e ações de seleção. Os quatro filtros continuam disponíveis sem ocupar a tela inteira. Cada faixa tem o menu **Mais** para tags/capa, pasta, detalhes, origem, reordenação, cancelamento e remoção. Na biblioteca, a exportação M3U fica em **Mais opções**.

Playlists e canais mantêm análise/seleção e acompanhamentos. Para vários links, use **Mais opções → Adicionar vários links**. Arrastar/soltar continua adicionando arquivos locais.

### Atualizar da versão 2.0

Saia pelo menu da bandeja e execute o instalador 2.1. O instalador Windows pede que o programa seja fechado antes da atualização; ele não encerra downloads à força. Fila, preferências, parciais e músicas continuam nos mesmos locais. A atualização lê os dados existentes sem exigir uma nova escolha de destino.

## Recursos implementados

- MP3 de 64 a 320 kbps, M4A, AAC, Opus, OGG Vorbis, FLAC, WAV e áudio original sem reconversão.
- Pesquisa por nome no YouTube, com até 10 opções e miniaturas JPEG/PNG/WebP carregadas em segundo plano; nenhum navegador embutido ou chave de API obrigatória.
- Botão **Colar link** independente da detecção automática opcional da área de transferência.
- Extração de áudio por yt-dlp, sem baixar a faixa de vídeo quando há áudio separado disponível.
- Fontes públicas suportadas pelos extratores do yt-dlp, incluindo YouTube, SoundCloud, Bandcamp e Vimeo. A disponibilidade de cada serviço pode mudar independentemente do aplicativo.
- Playlists/canais com análise e seleção; até 5.000 entradas por análise e 50 links por lote.
- Fila persistente, pausa, retomada, cancelamento, reordenação, até quatro trabalhos simultâneos, tentativas com backoff e limite de velocidade por download. Cada trabalho usa um fragmento/conexão de download por vez.
- Parciais mantidos em pausa e após reinício. A retomada depende do suporte da origem; conversões locais interrompidas são reiniciadas.
- Deduplicação por fonte e formato; arquivos concluídos ausentes podem ser recompostos. URLs YouTube equivalentes usam o identificador do vídeo para evitar duplicação por parâmetros de link.
- Organização por playlist, numeração e padrões de nome. Colisões geram `(2)`, `(3)` etc.; músicas anteriores não são sobrescritas.
- Tags de título, artista, álbum, gênero, data e faixa. Capa da fonte quando disponível; JPG/PNG personalizado para MP3, M4A e FLAC.
- Ao editar um arquivo concluído, backup `.before-tags-*.bak` ao lado do original.
- Biblioteca com busca, ordenação, player nativo com volume/pausa/posição, pasta e exportação M3U.
- Acompanhamento de playlists/canais enquanto o aplicativo está aberto. As entradas atuais são registradas ao acompanhar; somente novidades posteriores são adicionadas. Início automático respeita as preferências.
- Detecção opcional de links copiados de serviços reconhecidos. A inclusão na fila continua exigindo confirmação na interface.
- Bandeja com abrir/iniciar/pausar/sair, avisos dentro do aplicativo, tema claro/escuro e diagnóstico dos quatro auxiliares.

## Limites e compatibilidade

- Este é um aplicativo independente, não uma cópia integral do MediaHuman. Não há integração direta com iTunes/Music.app, correspondência de playlists Spotify/Deezer, divisão por capítulos ou interface multilíngue.
- Não lê cookies, credenciais ou sessões de navegador e não implementa login, DRM, CAPTCHA ou MFA. Conteúdo privado, restrito ou bloqueado pode falhar com a mensagem da ferramenta.
- Selecionar 320 kbps ou FLAC não recupera qualidade perdida no original. A taxa é de codificação, não uma garantia sobre a fonte.
- Preferências de saída são capturadas ao adicionar cada faixa. Mudar formato ou pasta não altera trabalhos existentes nem move músicas concluídas.
- O player depende dos codecs suportados pelo decoder nativo; alguns arquivos, especialmente Opus, podem exigir um player externo. A conversão e o arquivo final continuam disponíveis.
- Acompanhamentos não rodam com o aplicativo fechado e só analisam as primeiras 5.000 entradas da fonte. Não há início com o sistema, sincronização em nuvem nem atualizador silencioso.
- Os avisos de conclusão desta versão aparecem dentro do aplicativo. A disponibilidade da bandeja varia por desktop Linux.
- Os executáveis de conversão representam boa parte do pacote. Veja os [registro histórico de tamanhos e consumo](VALIDACAO.md); os valores variam conforme a plataforma e a atividade.

## Compilar e testar

Requisitos de desenvolvimento: **Rust estável 1.95 ou superior**, Cargo e Python 3.11+ para preparar/empacotar os auxiliares. No Windows, use o toolchain MSVC com Build Tools C++; no macOS, Xcode Command Line Tools. No Linux, instale as bibliotecas de desenvolvimento de ALSA, X11, Wayland, EGL/OpenGL e xkbcommon.

```bash
git clone https://github.com/ThHSzR/pretinho-audio.git
cd pretinho-audio
python scripts/prepare-tools.py
cargo test --locked
cargo run
```

```bash
cargo fmt --all --check
cargo check --all-targets --locked
cargo test --release --locked
cargo build --release --locked
python scripts/package-native.py
```

O empacotamento deve ocorrer no sistema/arquitetura de destino. NSIS é necessário para o instalador Windows; `dpkg-deb` e appimagetool para Linux; `hdiutil`, `codesign`, `sips` e `iconutil` para macOS. O script busca appimagetool apenas no ambiente de compilação. Resultados ficam em `native-dist/`.

`prepare-tools.py` baixa versões fixadas de yt-dlp e QuickJS-NG e confere os SHA-256. Prepara FFmpeg/FFprobe da distribuição ffmpeg-static e registra versões/hashes em `bin/versions.json`, junto das licenças. QuickJS-NG é um pequeno auxiliar do yt-dlp para interpretar os desafios JavaScript do YouTube; ele não desenha a interface e não é um navegador.

Os testes também verificam pesquisa versus link, seleção de resultados, Enter, falhas da área de transferência, descarte de respostas antigas, menus da interface e decodificação WebP. Os testes de clipboard usam um leitor substituível e não sobrescrevem a área de transferência do usuário.

Os testes geram tons de áudio, convertem nos oito modos, verificam tags/capa e usam um servidor HTTP local para provar pausa, arquivo parcial, HTTP Range e retomada. Também cobrem deduplicação, caminhos, colisões, recuperação do estado e CSV. Não usam músicas, credenciais ou sessões do usuário.

O workflow **Native Rust build and release** testa e compila Windows x64, macOS Intel/Apple Silicon e Linux x64/ARM64 em runners nativos. Uma tag `v2.*` só publica a release depois que os cinco jobs obrigatórios passam. Executar em runner não substitui testes em toda versão de sistema ou hardware.

Estrutura:

```text
native/discovery.rs   entrada unificada e resultados do YouTube
native/thumbnail.rs   miniaturas HTTPS com limites e decodificação
native/model.rs       modelos e validação
native/store.rs       estado, backup, recuperação e arquivos sem sobrescrita
native/process.rs     subprocessos, cancelamento e limites
native/engine.rs      fila, download, conversão, tags e acompanhamentos
native/gui.rs         interface nativa, player, bandeja e diálogos
native/main.rs        inicialização, instância única e CLI de diagnóstico/teste
tests/native_core.rs  testes e integração com executáveis reais
scripts/              preparação e empacotamento sem Node.js
assets/               ícones e instalador NSIS
```

## Dados, backup e recuperação

A pasta real aparece em **Sobre o Pretinho**. Em geral:

- Windows: `%APPDATA%/pretinho-audio`
- macOS: `~/Library/Application Support/pretinho-audio`
- Linux: `~/.config/pretinho-audio`

`state.json` contém fila, preferências e fontes; `state.json.bak` contém a gravação anterior. `jobs/<UUID>/` guarda parciais e `covers/` guarda capas escolhidas. O estado é escrito em temporário, sincronizado e substituído. Ao reiniciar, trabalhos pendentes voltam pausados. Um estado inválido é preservado como `.corrupt-*` antes da tentativa de recuperação pelo backup. Se estado e backup forem inválidos, a abertura é interrompida sem descartar os arquivos.

A versão 2 lê o schema 1 do protótipo, preservando trabalhos e arquivos; a cópia anterior permanece no backup. Não há reescrita do histórico Git ou exclusão automática de músicas.

Para backup, saia pela bandeja e copie a pasta de dados **e a pasta das músicas**. Restaure com o aplicativo fechado, preferencialmente nos mesmos caminhos: a biblioteca usa caminhos absolutos. Remover registros preserva mídia e parciais; caches órfãos podem ser revisados manualmente após backup.

## Solução de problemas

| Sintoma | Verificação |
| --- | --- |
| A pesquisa retornou vazio/erro | Tente música e artista; confira rede e disponibilidade pública. A busca usa o extrator do YouTube e pode ser afetada por mudanças do serviço |
| Colar link não preencheu | Copie um endereço HTTP/HTTPS de vídeo, playlist ou canal; imagens e textos comuns na área de transferência não são tratados como links |
| Download falhou | **Mais opções → Ver detalhes**; confirme URL, rede, disponibilidade pública e versão do extrator |
| Ferramenta indisponível | Abra **Sobre → Verificar ferramentas**; no desenvolvimento, execute `prepare-tools.py`; no pacote pronto, reinstale o pacote completo |
| Player não reproduz | Confira se o arquivo existe e tente um player externo compatível |
| A janela fechou, mas o programa continua | Use **Sair** na bandeja ou desative a preferência de fechar para a bandeja |
| Uma faixa usa o destino antigo | Preferências são capturadas na inclusão; remova o registro e adicione novamente |
| A fonte exige login/CAPTCHA | Esta versão usa conteúdo público e não acessa sessões de navegador |
| AppImage não abre | Verifique permissão de execução, FUSE, glibc e suporte gráfico; tente DEB/tar.gz |

Pacotes não possuem assinatura comercial. Confira o SHA-256 publicado na release. Código original sob [MIT](LICENSE); veja [avisos de terceiros](THIRD-PARTY-NOTICES.md). Use conteúdos próprios, autorizados ou disponíveis para download conforme as regras do serviço.
