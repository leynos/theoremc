# Messages for `cargo theorem` in the `pt-PT` locale.
#
# Every key is derived from the command definitions; never rename one.
# Comments stay in English in every catalogue. Text in backticks and
# placeables such as { $argument } must survive unchanged.
# See docs/translators-guide.md before editing.

# Command summaries.
cargo-theorem-about = Wrapper externo que segue a convenção do Cargo para argumentos de subcomandos externos
cargo-theorem-theorem-about = Raiz de comandos do theoremc, nativa do Cargo
cargo-theorem-theorem-context-about = Emitir o contexto de comandos para agentes, compacto e versionado

# Help for the options that every command accepts.
cargo-theorem-theorem-args-color-help = Política de cor preferida: `auto`, `always` ou `never`
cargo-theorem-theorem-args-emoji-help = Política de emojis preferida: `auto`, `always` ou `never`
cargo-theorem-theorem-args-progress-help = Apresentação do progresso preferida: `auto`, `always` ou `never`
cargo-theorem-theorem-args-accessibility-help = Política de acessibilidade preferida: `auto`, `on` ou `off`
cargo-theorem-theorem-args-width-help = Largura de terminal preferida; na ausência de um valor, é utilizada a predefinição do renderizador
cargo-theorem-theorem-args-locale-help = Definições regionais pedidas para a saída de comandos legível por pessoas
cargo-theorem-theorem-args-config_path-help = Caminho de configuração explícito, mantido fora das definições combinadas da aplicação
cargo-theorem-theorem-args-quiet-help = Suprimir a saída legível por pessoas que não seja essencial
cargo-theorem-theorem-args-verbose-help = Aumentar o detalhe de diagnóstico na saída legível por pessoas
cargo-theorem-theorem-args-no_input-help = Desativar os pedidos de entrada nos comandos que suportam interação
cargo-theorem-theorem-args-plain-help = Desativar os elementos decorativos da saída legível por pessoas
cargo-theorem-theorem-args-no_pager-help = Desativar a paginação da saída legível por pessoas
cargo-theorem-theorem-args-profile-help = Selecionar um perfil de configuração com nome

# Help for the options of `cargo theorem context`.
cargo-theorem-theorem-context-args-json-help = Emitir o documento de contexto para agentes legível por máquinas

# Command-line parser errors. Every variable is an opaque string.
clap-error-missing-argument = Falta um argumento obrigatório: { $argument }
clap-error-unknown-argument = Argumento desconhecido: { $argument }
clap-error-invalid-value = Valor inválido para { $argument }: { $value }
clap-error-missing-subcommand = Falta o subcomando. Opções disponíveis: { $valid_subcommands }
