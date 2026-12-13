# Pretinho Audio

**Baixe, converta e organize áudio no seu computador.** Interface em português, fila persistente, playlists, tags, capas e um destino para suas músicas sempre à vista.

Aplicativo independente para desktop, inspirado no fluxo de conversores como o MediaHuman. Feito com Electron, yt-dlp e FFmpeg. Sem conta ou API paga; os áudios são processados localmente.

![Tela inicial do Pretinho Audio](assets/screenshot.png)

## Download

Baixe um pacote pronto: **não precisa instalar Node.js, Python, yt-dlp ou FFmpeg**. As ferramentas já acompanham o aplicativo.

| Sistema | Instalador | Alternativa |
| --- | --- | --- |
| Windows x64 | [Instalar no Windows](https://github.com/ThHSzR/pretinho-audio/releases/latest/download/Pretinho-Audio-1.0.0-Windows-x64-Setup.exe) | [ZIP portátil](https://github.com/ThHSzR/pretinho-audio/releases/latest/download/Pretinho-Audio-1.0.0-win-x64.zip) |
| macOS Apple Silicon (M1 ou mais recente) | [DMG arm64](https://github.com/ThHSzR/pretinho-audio/releases/latest/download/Pretinho-Audio-1.0.0-mac-arm64.dmg) | [ZIP arm64](https://github.com/ThHSzR/pretinho-audio/releases/latest/download/Pretinho-Audio-1.0.0-mac-arm64.zip) |
| macOS Intel | [DMG x64](https://github.com/ThHSzR/pretinho-audio/releases/latest/download/Pretinho-Audio-1.0.0-mac-x64.dmg) | [ZIP x64](https://github.com/ThHSzR/pretinho-audio/releases/latest/download/Pretinho-Audio-1.0.0-mac-x64.zip) |
| Linux x64 | [AppImage](https://github.com/ThHSzR/pretinho-audio/releases/latest/download/Pretinho-Audio-1.0.0-linux-x64.AppImage) | [DEB](https://github.com/ThHSzR/pretinho-audio/releases/latest/download/Pretinho-Audio-1.0.0-linux-x64.deb) |
| Linux ARM64 | [AppImage arm64](https://github.com/ThHSzR/pretinho-audio/releases/latest/download/Pretinho-Audio-1.0.0-linux-arm64.AppImage) | [DEB arm64](https://github.com/ThHSzR/pretinho-audio/releases/latest/download/Pretinho-Audio-1.0.0-linux-arm64.deb) |

[Todos os arquivos, checksums e notas da versão](https://github.com/ThHSzR/pretinho-audio/releases/latest) · [Compilações e testes](https://github.com/ThHSzR/pretinho-audio/actions)

Os links acima se referem à versão 1.0.0. Só considere um pacote disponível quando ele estiver listado na release publicada. Consulte o resultado dos jobs para distinguir compilação e teste em cada plataforma. Não há pacote Android, iOS, Windows 32 bits ou Linux ARM de 32 bits. No Windows ARM, o pacote x64 depende da emulação do sistema e não foi validado em hardware ARM.

## Instalação

### Windows

1. Baixe e execute `Pretinho-Audio-1.0.0-Windows-x64-Setup.exe`.
2. O assistente em português cria a entrada **Pretinho Audio** no menu Iniciar, pesquisável pela tecla Windows.
3. Marque ou desmarque **Criar ícone na área de trabalho**. A pasta do programa é definida automaticamente; não é a pasta das músicas.
4. Na primeira abertura, escolha a pasta dos áudios ou aceite a sugestão `Músicas/Pretinho Audio`.
5. O destino fica no topo da tela inicial, junto ao botão **Escolher pasta**. A alteração vale para faixas adicionadas a partir daquele momento.

O aplicativo permanece na bandeja quando a opção **Fechar para a bandeja** está habilitada. Abra com duplo clique ou use o menu para iniciar, pausar e sair. A desinstalação é feita nas configurações de Aplicativos do Windows; músicas e dados de usuário são preservados.

Para usar sem instalação, extraia o ZIP inteiro e abra `Pretinho Audio.exe`. O ZIP não registra atalhos e não altera o menu Iniciar. O estado ainda fica na pasta de dados do usuário.

### macOS

Abra o DMG e arraste **Pretinho Audio** para **Aplicativos**. Depois, abra pela pasta Aplicativos ou pela busca do sistema. Use o pacote correspondente ao processador. A primeira execução também solicita o destino dos áudios.

Os pacotes desta versão não têm assinatura Developer ID nem notarização Apple. O macOS pode exigir aprovação explícita em **Ajustes do Sistema → Privacidade e Segurança** para permitir a abertura após uma tentativa. Não há certificado comercial incluído.

### Linux

Em Debian/Ubuntu, o DEB instala o programa e a entrada no menu de aplicativos:

```bash
sudo apt install ./Pretinho-Audio-1.0.0-linux-x64.deb
```

Troque `x64` por `arm64` se necessário. Para o AppImage:

```bash
chmod +x Pretinho-Audio-1.0.0-linux-x64.AppImage
./Pretinho-Audio-1.0.0-linux-x64.AppImage
```

AppImage depende de suporte a FUSE no host e não instala atalho automaticamente. A bandeja depende do ambiente gráfico e do suporte a indicadores. Os auxiliares yt-dlp para Linux requerem glibc compatível; use uma distribuição atual (Ubuntu 22.04 ou mais recente como referência). Não há suporte a Alpine/musl neste pacote.

## Usar

1. Cole um link no campo da fila ou clique em **Adicionar link**. `Ctrl+V` fora dos campos também abre a inclusão.
2. Clique em **Analisar links**. Para playlists e canais, escolha quais faixas entram na fila. Vários links podem ser informados, um por linha.
3. Confira o formato e a pasta. A configuração padrão é **MP3, 320 kbps, um download por vez**.
4. Clique em **Iniciar fila**. Com itens selecionados, os comandos de iniciar e pausar atuam na seleção; sem seleção, atuam na fila inteira.
5. Quando concluir, ouça no player integrado, revele o arquivo no gerenciador ou ajuste informações pela biblioteca.

O botão de arquivo com `+` importa áudios/vídeos locais para conversão. Arrastar e soltar arquivos também funciona. O botão de importação de lista lê URLs de TXT/CSV; o de exportação salva a fila em CSV. Na biblioteca, **Exportar M3U** gera uma playlist com os caminhos absolutos dos arquivos concluídos.

## Recursos

- MP3 (64, 128, 192, 256 ou 320 kbps), M4A/AAC, AAC, Opus, OGG Vorbis, FLAC, WAV e áudio original sem reconversão.
- Download somente de áudio quando a fonte fornece uma faixa separada; fallback para mídia com áudio quando necessário.
- Fontes públicas compatíveis com os extratores do yt-dlp, incluindo YouTube, SoundCloud, Bandcamp e Vimeo. A compatibilidade de cada serviço depende da versão do extrator e da resposta do serviço.
- Análise e seleção de vídeos em playlists e canais. Limite de 5.000 entradas por análise e 50 URLs por lote.
- Fila persistente, pausa, retomada, cancelamento, reordenação, tentativas com backoff, limite de velocidade e até quatro trabalhos simultâneos. Cada download usa um fragmento/conexão de trabalho por vez.
- Arquivos parciais preservados para retomada quando a origem permite. Converter arquivo local após pausa reinicia a conversão.
- Deduplicação por URL/arquivo local e formato. O histórico ignora duplicadas concluídas se o arquivo ainda existe; arquivos ausentes podem ser baixados novamente.
- Organização por playlist, numeração e nomes por artista/título. Colisões geram sufixos `(2)`, `(3)` etc., sem sobrescrever a música anterior.
- Metadados de título, artista, álbum, gênero, data e número da faixa. Tags podem ser editadas antes ou depois da conversão.
- Capa da fonte incorporada nos formatos compatíveis; capa personalizada em JPG/PNG para MP3, M4A e FLAC. Edição de arquivo concluído gera backup `.before-tags-*.bak` ao lado do original.
- Biblioteca com busca, ordenação, player, acesso à pasta e exportação M3U8. A reprodução depende dos codecs do Chromium; um player externo pode ser necessário para alguns formatos.
- Acompanhamento de playlists/canais: novidades entram na fila no intervalo configurado, apenas enquanto o aplicativo estiver aberto. As entradas atuais ficam registradas na inclusão da fonte; somente novidades posteriores são adicionadas automaticamente. Baixar automaticamente depende da preferência **Iniciar ao adicionar**.
- Detecção opcional de links na área de transferência: apresenta a janela de análise para serviços reconhecidos; requer confirmar a inclusão na interface.
- Notificações, bandeja, progresso na barra de tarefas do Windows, tema claro/escuro, diagnóstico de ferramentas e configuração inicial do destino.

## Limites conhecidos

- Este aplicativo é independente e não reproduz todas as integrações proprietárias do MediaHuman: não há importação direta para iTunes/Music.app, correspondência Spotify/Deezer, divisão por capítulos ou interface multilíngue. Para players externos, use M3U e a pasta de saída.
- Não há leitura de cookies/sessões do navegador, login, suporte a mídia protegida por DRM ou mecanismos para contornar CAPTCHA/MFA. Conteúdo privado, restrito ou bloqueado pode falhar com uma mensagem da ferramenta.
- A taxa selecionada é a de codificação, não uma promessa da qualidade da fonte. Transcodificar para 320 kbps, FLAC ou WAV não recupera áudio perdido.
- Cada faixa guarda uma cópia das preferências ao entrar na fila. Alterar o destino ou o formato não move músicas existentes nem muda trabalhos já adicionados. Remova o registro e adicione novamente para usar novas opções.
- Links expirados e alterações nos serviços podem exigir uma nova versão do yt-dlp. Nesta versão a atualização das ferramentas é feita junto ao aplicativo ou pelo código-fonte.
- O programa não inicia com o sistema, não agenda tarefas quando fechado e não sincroniza biblioteca pela nuvem. Acompanhamentos verificam as primeiras 5.000 entradas da fonte e não detectam alterações em itens fora desse limite.
- Electron inclui seu próprio runtime. O instalador é maior que a interface e o consumo de memória não foi comparado com o MediaHuman. Não há alegação de economia de recursos sem medição.

## Desenvolvimento

Requisitos: **Node.js 24 LTS**, npm, Git e rede para baixar dependências/ferramentas. Compile no próprio sistema e arquitetura de destino. A execução cotidiana do pacote pronto não requer esses pré-requisitos.

```bash
git clone https://github.com/ThHSzR/pretinho-audio.git
cd pretinho-audio
npm ci
npm run setup
npm start
```

`setup` usa a versão yt-dlp fixada em `tools.json`, valida o executável com o SHA-256 oficial e prepara FFmpeg e FFprobe da distribuição `ffmpeg-static`. Não utiliza executáveis encontrados acidentalmente no PATH. O runtime JavaScript necessário ao yt-dlp vem do próprio Electron em modo Node. Os arquivos `bin/versions.json`, hashes dos auxiliares e licenças entram no pacote.

```bash
npm test
npm run test:integration
npm run test:ui
npm run build
```

Os testes de integração geram um tom de 440 Hz, convertem nos oito modos e usam um servidor HTTP local para provar download, conversão e gravação. Os testes de UI abrem uma instância isolada do Electron, passam pela primeira execução, convertem um arquivo real, editam tags, testam reprodução e geram as capturas de tela. Eles não usam músicas ou sessões do usuário. No Linux com servidor sem display, use `xvfb-run -a npm run test:ui` com as dependências gráficas do Electron instaladas.

O workflow de release compila e testa Windows x64, macOS x64/arm64 e Linux x64/arm64 em runners nativos do GitHub. Os artefatos só são publicados juntos quando todos os jobs obrigatórios passam. Tags `v*` disparam uma nova release; `workflow_dispatch` permite gerar artefatos sem publicar uma tag.

Estrutura:

```text
src/core.js        fila, persistência, download, conversão, tags e acompanhamentos
src/main.js        ciclo de vida, diálogos nativos e IPC validado
src/preload.js     ponte restrita entre interface e aplicação
src/ui/           interface local HTML/CSS/JS
scripts/          preparação de ferramentas, testes de UI e empacotamento
test/             testes unitários e integração com executáveis reais
assets/           ícones, capturas e página de atalhos do instalador
electron-builder.yml  alvos e configuração dos instaladores
```

## Dados, backup e recuperação

A pasta real de dados aparece em **Sobre o Pretinho → Diagnóstico**. Exemplos usuais:

- Windows: `%APPDATA%/pretinho-audio`
- macOS: `~/Library/Application Support/pretinho-audio`
- Linux: `~/.config/pretinho-audio`

`state.json` contém fila, preferências e fontes acompanhadas; `state.json.bak` guarda a gravação anterior. `jobs/<UUID>/` contém parciais; `covers/` contém capas personalizadas. O estado é gravado por arquivo temporário e substituição. No reinício, trabalhos pendentes voltam pausados. Um estado inválido é preservado com sufixo `.corrupt-*`; o aplicativo tenta restaurar o backup. Se ambos forem inválidos, interrompe a abertura sem descartar os arquivos.

Para fazer backup, saia pelo menu da bandeja e copie a pasta de dados **e a pasta das músicas**. Para restaurar, com o aplicativo fechado, restaure ambas nos mesmos caminhos. A biblioteca referencia caminhos absolutos: mover os arquivos externamente pode exigir adicioná-los novamente. Remover da lista preserva mídia e parciais; caches órfãos podem ser removidos manualmente após backup e com o aplicativo fechado.

## Solução de problemas

| Sintoma | O que verificar |
| --- | --- |
| Download falhou | Abra **Mais opções → Ver detalhes**; confira URL, conexão, disponibilidade pública e versão do extrator |
| yt-dlp/FFmpeg indisponível | Execute o diagnóstico; no desenvolvimento, rode `npm run setup`; em pacote pronto, reinstale o pacote completo |
| Arquivo não reproduz | Confira se ainda existe no destino; tente um player externo compatível com o codec |
| Fechei a janela e continua aberto | Comportamento da bandeja; use **Sair** no menu ou desative **Fechar para a bandeja** |
| Mudei o destino mas uma faixa usa o antigo | O destino é capturado ao adicionar a faixa; remova o registro e adicione de novo |
| Link pede login ou CAPTCHA | A versão não acessa sessões de navegador; use conteúdo público acessível |
| AppImage não abre | Confira permissões de execução, FUSE e compatibilidade glibc; considere o DEB |

Pacotes não possuem assinatura comercial. Baixe do repositório oficial deste projeto e compare o SHA-256 com o arquivo da release. Não há atualização automática silenciosa.

## Licenças

Código original: [MIT](LICENSE). Ferramentas auxiliares e runtime: [avisos e fontes de terceiros](THIRD-PARTY-NOTICES.md). Use conteúdos próprios, autorizados ou disponíveis para download conforme as regras do serviço.
