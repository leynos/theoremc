# Messages for `cargo theorem` in the `es-419` locale.
#
# Every key is derived from the command definitions; never rename one.
# Comments stay in English in every catalogue. Text in backticks and
# placeables such as { $argument } must survive unchanged.
# See docs/translators-guide.md before editing.

# Command summaries.
cargo-theorem-about = Contenedor externo que sigue la convención de Cargo para los argumentos de subcomandos externos
cargo-theorem-theorem-about = Raíz de comandos de theoremc, nativa de Cargo
cargo-theorem-theorem-context-about = Emitir el contexto de comandos para agentes, compacto y versionado

# Help for the options that every command accepts.
cargo-theorem-theorem-args-color-help = Política de color preferida: `auto`, `always` o `never`
cargo-theorem-theorem-args-emoji-help = Política de emojis preferida: `auto`, `always` o `never`
cargo-theorem-theorem-args-progress-help = Visualización del progreso preferida: `auto`, `always` o `never`
cargo-theorem-theorem-args-accessibility-help = Política de accesibilidad preferida: `auto`, `on` u `off`
cargo-theorem-theorem-args-width-help = Ancho de terminal preferido; si no se indica, se usa el valor predeterminado del renderizador
cargo-theorem-theorem-args-locale-help = Configuración regional solicitada para la salida de comandos legible por personas
cargo-theorem-theorem-args-config_path-help = Ruta de configuración explícita, excluida de la configuración combinada de la aplicación
cargo-theorem-theorem-args-quiet-help = Suprimir la salida legible por personas que no sea esencial
cargo-theorem-theorem-args-verbose-help = Aumentar el detalle de diagnóstico en la salida legible por personas
cargo-theorem-theorem-args-no_input-help = Desactivar las solicitudes de entrada en los comandos que admiten interacción
cargo-theorem-theorem-args-plain-help = Desactivar los elementos decorativos de la salida legible por personas
cargo-theorem-theorem-args-no_pager-help = Desactivar la paginación de la salida legible por personas
cargo-theorem-theorem-args-profile-help = Seleccionar un perfil de configuración con nombre

# Help for the options of `cargo theorem context`.
cargo-theorem-theorem-context-args-json-help = Emitir el documento de contexto para agentes legible por máquinas

# Command-line parser errors. Every variable is an opaque string.
clap-error-missing-argument = Falta un argumento obligatorio: { $argument }
clap-error-unknown-argument = Argumento desconocido: { $argument }
clap-error-invalid-value = Valor no válido para { $argument }: { $value }
clap-error-missing-subcommand = Falta el subcomando. Opciones disponibles: { $valid_subcommands }
