# Messages for `cargo theorem` in the `fr` locale.
#
# Every key is derived from the command definitions; never rename one.
# Comments stay in English in every catalogue. Text in backticks and
# placeables such as { $argument } must survive unchanged.
# See docs/translators-guide.md before editing.

# Command summaries.
cargo-theorem-about = Enveloppe externe conforme à la convention de Cargo pour les arguments des sous-commandes externes
cargo-theorem-theorem-about = Racine des commandes de theoremc, intégrée à Cargo
cargo-theorem-theorem-context-about = Émettre le contexte de commandes compact et versionné destiné aux agents

# Help for the options that every command accepts.
cargo-theorem-theorem-args-color-help = Politique de couleur préférée : `auto`, `always` ou `never`
cargo-theorem-theorem-args-emoji-help = Politique d'émojis préférée : `auto`, `always` ou `never`
cargo-theorem-theorem-args-progress-help = Affichage de la progression préféré : `auto`, `always` ou `never`
cargo-theorem-theorem-args-accessibility-help = Politique d'accessibilité préférée : `auto`, `on` ou `off`
cargo-theorem-theorem-args-width-help = Largeur de terminal préférée ; en l'absence de valeur, la valeur par défaut du moteur de rendu s'applique
cargo-theorem-theorem-args-locale-help = Paramètres régionaux demandés pour la sortie des commandes lisible par l'humain
cargo-theorem-theorem-args-config_path-help = Chemin de configuration explicite, exclu des paramètres d'application fusionnés
cargo-theorem-theorem-args-quiet-help = Supprimer la sortie lisible par l'humain non essentielle
cargo-theorem-theorem-args-verbose-help = Augmenter le niveau de détail des diagnostics dans la sortie lisible par l'humain
cargo-theorem-theorem-args-no_input-help = Désactiver les invites pour les commandes qui prennent en charge l'interaction
cargo-theorem-theorem-args-plain-help = Désactiver les éléments décoratifs de la sortie lisible par l'humain
cargo-theorem-theorem-args-no_pager-help = Désactiver la pagination de la sortie lisible par l'humain
cargo-theorem-theorem-args-profile-help = Sélectionner un profil de configuration nommé

# Help for the options of `cargo theorem context`.
cargo-theorem-theorem-context-args-json-help = Émettre le document de contexte d'agent lisible par une machine

# Command-line parser errors. Every variable is an opaque string.
clap-error-missing-argument = Argument requis manquant : { $argument }
clap-error-unknown-argument = Argument inconnu : { $argument }
clap-error-invalid-value = Valeur non valide pour { $argument } : { $value }
clap-error-missing-subcommand = Sous-commande manquante. Options disponibles : { $valid_subcommands }
