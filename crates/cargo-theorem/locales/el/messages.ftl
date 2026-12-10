# Messages for `cargo theorem` in the `el` locale.
#
# Every key is derived from the command definitions; never rename one.
# Comments stay in English in every catalogue. Text in backticks and
# placeables such as { $argument } must survive unchanged.
# See docs/translators-guide.md before editing.

# Command summaries.
cargo-theorem-about = Εξωτερικό περίβλημα που ακολουθεί τη σύμβαση του Cargo για τα ορίσματα των εξωτερικών υποεντολών
cargo-theorem-theorem-about = Ρίζα εντολών του theoremc, ενσωματωμένη στο Cargo
cargo-theorem-theorem-context-about = Παραγωγή του συμπαγούς περιβάλλοντος εντολών με έκδοση για πράκτορες

# Help for the options that every command accepts.
cargo-theorem-theorem-args-color-help = Προτιμώμενη πολιτική χρώματος: `auto`, `always` ή `never`
cargo-theorem-theorem-args-emoji-help = Προτιμώμενη πολιτική για τα emoji: `auto`, `always` ή `never`
cargo-theorem-theorem-args-progress-help = Προτιμώμενη εμφάνιση της προόδου: `auto`, `always` ή `never`
cargo-theorem-theorem-args-accessibility-help = Προτιμώμενη πολιτική προσβασιμότητας: `auto`, `on` ή `off`
cargo-theorem-theorem-args-width-help = Προτιμώμενο πλάτος τερματικού· αν δεν δοθεί τιμή, χρησιμοποιείται η προεπιλογή του μηχανισμού απόδοσης
cargo-theorem-theorem-args-locale-help = Τοπικές ρυθμίσεις που ζητούνται για την έξοδο εντολών που διαβάζεται από άνθρωπο
cargo-theorem-theorem-args-config_path-help = Ρητή διαδρομή ρυθμίσεων, η οποία μένει εκτός των συγχωνευμένων ρυθμίσεων της εφαρμογής
cargo-theorem-theorem-args-quiet-help = Απόκρυψη της μη απαραίτητης εξόδου που διαβάζεται από άνθρωπο
cargo-theorem-theorem-args-verbose-help = Αύξηση της διαγνωστικής λεπτομέρειας στην έξοδο που διαβάζεται από άνθρωπο
cargo-theorem-theorem-args-no_input-help = Απενεργοποίηση των προτροπών στις εντολές που υποστηρίζουν αλληλεπίδραση
cargo-theorem-theorem-args-plain-help = Απενεργοποίηση των διακοσμητικών στοιχείων της εξόδου που διαβάζεται από άνθρωπο
cargo-theorem-theorem-args-no_pager-help = Απενεργοποίηση της σελιδοποίησης της εξόδου που διαβάζεται από άνθρωπο
cargo-theorem-theorem-args-profile-help = Επιλογή ονομασμένου προφίλ ρυθμίσεων

# Help for the options of `cargo theorem context`.
cargo-theorem-theorem-context-args-json-help = Παραγωγή του εγγράφου περιβάλλοντος για πράκτορες, αναγνώσιμου από μηχανή

# Command-line parser errors. Every variable is an opaque string.
clap-error-missing-argument = Λείπει υποχρεωτικό όρισμα: { $argument }
clap-error-unknown-argument = Άγνωστο όρισμα: { $argument }
clap-error-invalid-value = Μη έγκυρη τιμή για το { $argument }: { $value }
clap-error-missing-subcommand = Λείπει υποεντολή. Διαθέσιμες επιλογές: { $valid_subcommands }
