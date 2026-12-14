# Segurança

O aplicativo e a interface são nativos em Rust. Não há renderer web, JavaScript de interface, servidor HTTP ou ponte IPC de navegador. URLs aceitam apenas HTTP/HTTPS sem credenciais. Processos recebem argumentos separados por `std::process::Command`, sem shell.

O yt-dlp ignora configurações e plugins externos durante operações de mídia, e não busca componentes EJS remotamente. QuickJS-NG é usado apenas pelo downloader; o aplicativo não importa sessões/cookies de navegadores nem lê senhas ou tokens.

Fila e parciais são locais. Parâmetros de consulta são removidos dos logs antes da persistência; URLs originais permanecem no estado local e nas exportações solicitadas pelo usuário. Não publique o estado ou logs com dados privados. Em Unix, o diretório de dados é protegido para o usuário.

Arquivos concluídos não são sobrescritos em colisões. Edições de tags preparam um novo arquivo e preservam backup antes da troca. O fechamento cancela trabalhos e aguarda a interrupção dos subprocessos dentro de um limite de tempo. A desinstalação preserva músicas e dados do usuário.

Os auxiliares são de terceiros e possuem licenças próprias. `bin/versions.json` registra a origem e os hashes do pacote. Mudanças em sites de origem podem exigir atualizar o extrator. Não há atualização silenciosa.

A pesquisa usa o prefixo de busca do yt-dlp com o texto em um único argumento após `--`; a entrada não é executada por um shell. Resultados de busca usam identificadores de vídeo e URLs canônicas do YouTube. O botão de área de transferência valida o texto como link antes da análise.

Miniaturas são obtidas somente dos hosts HTTPS esperados do YouTube, sem redirecionamentos, com certificados TLS verificados, limite de tempo, 2 MiB por resposta e 2 milhões de pixels antes da decodificação. As imagens ficam em memória e o carregamento é cancelado quando a busca é substituída.
