# Segurança

O renderer carrega apenas recursos locais, sem Node.js e com sandbox, isolamento de contexto e CSP. A ponte IPC expõe uma lista restrita de operações; a origem é verificada no processo principal. Downloads e conversões usam subprocessos com argumentos separados, sem shell. Configurações e plugins externos do yt-dlp são ignorados; não há execução automática de plugins nem carregamento remoto de componentes EJS.

O aplicativo não lê cookies, credenciais ou sessões de navegador. Logs de URLs removem parâmetros de consulta antes da persistência. Os endereços adicionados e caminhos dos arquivos fazem parte do estado local e devem ser tratados como dados privados. Exportar a fila em CSV compartilha esses endereços explicitamente.

O empacotamento não inclui dependências npm de produção. Dependências de compilação/teste são auditadas separadamente e ficam apenas no ambiente de desenvolvimento. Os executáveis auxiliares são de terceiros; os hashes e avisos são incluídos no pacote.

Na preparação da versão 1.0.0, `npm audit --omit=dev` retornou zero ocorrências. A cadeia de empacotamento electron-builder possui 11 avisos moderados de dependências de desenvolvimento; eles não são módulos embarcados no aplicativo. O override de `tar` para 8.0.2 remove os avisos altos conhecidos desse componente sem rebaixar o empacotador. Não processe arquivos de construção vindos de fontes não confiáveis.

Relatos de falha devem omitir tokens, URLs privadas, nomes pessoais e caminhos desnecessários. Preserve uma cópia do estado antes de reproduzir problemas que envolvam arquivos.
