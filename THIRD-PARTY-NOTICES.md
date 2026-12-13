# Componentes de terceiros

O código original do Pretinho Audio é MIT. As dependências Rust são compiladas no executável sob suas respectivas licenças; os executáveis auxiliares são programas independentes, chamados como subprocessos.

| Componente | Fonte | Licença / distribuição |
| --- | --- | --- |
| Rust / std | https://github.com/rust-lang/rust | MIT/Apache-2.0 |
| egui/eframe | https://github.com/emilk/egui | MIT/Apache-2.0 |
| rodio | https://github.com/RustAudio/rodio | MIT/Apache-2.0 |
| tray-icon/muda | https://github.com/tauri-apps/tray-icon | MIT/Apache-2.0 |
| yt-dlp | https://github.com/yt-dlp/yt-dlp/tree/2026.12.12 | Unlicense no projeto; binários oficiais incluem componentes com outras licenças. Consulte `bin/yt-dlp-THIRD-PARTY-LICENSES.txt` |
| QuickJS-NG | https://github.com/quickjs-ng/quickjs/tree/v0.18.0 | MIT; `bin/QuickJS-LICENSE.txt` |
| FFmpeg/FFprobe | https://ffmpeg.org/ | Binários GPL distribuídos por ffmpeg-static; consulte `bin/FFmpeg-BINARY.LICENSE` e `bin/FFmpeg-BINARY.README` |

FFmpeg/FFprobe vêm do release [b6.1.1 de ffmpeg-static](https://github.com/eugeneware/ffmpeg-static/releases/tag/b6.1.1). Os READMEs específicos por arquitetura identificam a revisão, procedência e links de código-fonte. No Windows, a revisão FFmpeg é [e38092ef93](https://github.com/FFmpeg/FFmpeg/tree/e38092ef93). Os scripts e configurações da distribuição estão no repositório [ffmpeg-static](https://github.com/eugeneware/ffmpeg-static).

As versões Rust completas estão fixadas em `Cargo.lock`. O empacotamento inclui as licenças encontradas nos pacotes dessa árvore em `licenses.zip`, incluindo dependências de outras plataformas e desenvolvimento. O inventário não afirma que todos esses componentes são executados em cada sistema.

Marcas YouTube, SoundCloud, Bandcamp, Vimeo e MediaHuman pertencem a seus titulares. Este projeto é independente dessas empresas.
