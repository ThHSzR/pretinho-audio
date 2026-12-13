# Componentes de terceiros

A licença MIT cobre o código original do Pretinho Audio. Os executáveis auxiliares são programas independentes, executados como subprocessos, e mantêm suas próprias licenças. Não removemos os avisos distribuídos com eles.

| Componente | Projeto e código | Licença |
| --- | --- | --- |
| Electron | https://github.com/electron/electron | MIT e avisos Chromium/Node.js incluídos no pacote |
| yt-dlp | https://github.com/yt-dlp/yt-dlp/tree/2026.12.12 | Unlicense no projeto; executáveis oficiais incluem componentes GPL e outros. Consulte `resources/bin/yt-dlp-THIRD-PARTY-LICENSES.txt` |
| FFmpeg | https://ffmpeg.org/ | Os binários de ffmpeg-static utilizados são GPL v3; consulte `resources/bin/FFmpeg-BINARY.LICENSE`, `FFmpeg-BINARY.README` e `FFmpeg-LICENSE.txt` |
| ffmpeg-static | https://github.com/eugeneware/ffmpeg-static | GPL-3.0-or-later; usado durante a preparação do pacote |
| electron-builder | https://github.com/electron-userland/electron-builder | MIT; ferramenta de desenvolvimento |
| Playwright | https://github.com/microsoft/playwright | Apache-2.0; ferramenta de teste |

Os binários FFmpeg vêm do release [b6.1.1 de ffmpeg-static](https://github.com/eugeneware/ffmpeg-static/releases/tag/b6.1.1). Os READMEs específicos de cada arquitetura identificam a procedência e a revisão do código-fonte. No Windows, o pacote identifica a revisão FFmpeg `e38092ef93`, disponibilizada em https://github.com/FFmpeg/FFmpeg/tree/e38092ef93. Consulte os links de origem, os READMEs distribuídos e os scripts do projeto ffmpeg-static para o código-fonte e as configurações dos binários e seus componentes externos.

As marcas YouTube, SoundCloud, Bandcamp, Vimeo e MediaHuman pertencem a seus titulares. Este projeto não possui afiliação com essas empresas. Os serviços acessados podem ter termos próprios e mudar independentemente deste aplicativo.
