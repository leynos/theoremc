//! Loading and inspection helpers for the Fluent catalogue contracts.
//!
//! The helpers read `locales/<tag>/messages.ftl` from the crate directory,
//! build the same `FluentLocalizer` an application would, and reduce each
//! message to the parts the contracts compare: its literal text and the
//! variables it interpolates.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use anyhow::{Context, Result, anyhow};
use cap_std::{ambient_authority, fs_utf8::Dir};
use fluent_bundle::{FluentResource, concurrent::FluentBundle};
use fluent_syntax::ast;
use ortho_config::{FluentLocalizer, LanguageIdentifier, message_id_for};

/// Base segment that `cli.rs` passes to `LocalizeCmd::with_base`.
pub(super) const CATALOGUE_BASE: &str = "cargo-theorem";

/// The comparable parts of one catalogue message.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(super) struct MessageShape {
    /// The literal text of the message, with placeables removed.
    pub text: String,
    /// The names of the variables the message interpolates.
    pub variables: BTreeSet<String>,
    /// Whether the message opens with literal text instead of a placeable.
    pub opens_with_text: bool,
}

impl MessageShape {
    /// Return the backtick-quoted literals in the message, in sorted order.
    pub(super) fn backtick_literals(&self) -> Vec<&str> {
        let mut literals = self.text.split('`').skip(1).step_by(2).collect::<Vec<_>>();
        literals.sort_unstable();
        literals
    }
}

/// One parsed catalogue and the localizer built from it.
pub(super) struct Catalogue {
    /// The unparsed catalogue text.
    pub raw: String,
    /// Every message, by identifier.
    pub messages: BTreeMap<String, MessageShape>,
    /// The `OrthoConfig` localizer that serves this catalogue alone.
    pub localizer: FluentLocalizer,
}

/// Open the directory that holds one subdirectory per locale tag.
pub(super) fn open_locales() -> Result<Dir> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/locales");
    Dir::open_ambient_dir(path, ambient_authority())
        .with_context(|| format!("the locale directory {path} must open"))
}

/// List the locale tags that have a directory.
pub(super) fn shipped_tags(locales: &Dir) -> Result<BTreeSet<String>> {
    locales
        .entries()
        .context("the locale directory must be listable")?
        .map(|entry| {
            let name = entry.context("a locale directory entry must be readable")?;
            name.file_name()
                .context("a locale directory name must be valid UTF-8")
        })
        .collect()
}

/// Parse one catalogue and build its localizer without the upstream defaults.
///
/// The defaults are disabled so that a lookup can only succeed through this
/// catalogue; a key the catalogue lacks is then visible as a miss.
pub(super) fn load_catalogue(locales: &Dir, tag: &str) -> Result<Catalogue> {
    let raw = locales
        .read_to_string(format!("{tag}/messages.ftl"))
        .with_context(|| format!("the {tag} catalogue must be readable"))?;
    let resource = FluentResource::try_new(raw.clone())
        .map(Arc::new)
        .map_err(|(_, errors)| anyhow!("the {tag} catalogue is not valid Fluent: {errors:?}"))?;
    let locale = tag
        .parse::<LanguageIdentifier>()
        .map_err(|error| anyhow!("{tag} is not a valid locale tag: {error}"))?;
    let mut bundle = FluentBundle::new_concurrent(vec![locale.clone()]);
    bundle
        .add_resource(Arc::clone(&resource))
        .map_err(|errors| anyhow!("the {tag} catalogue repeats a message: {errors:?}"))?;
    let localizer = FluentLocalizer::builder(locale)
        .disable_defaults()
        .with_consumer_bundle(bundle)
        .try_build()
        .with_context(|| format!("the {tag} localizer must build"))?;
    let messages = resource.entries().filter_map(message_shape).collect();
    Ok(Catalogue {
        raw,
        messages,
        localizer,
    })
}

/// Load every catalogue named by `tags`.
pub(super) fn load_catalogues(tags: &[&str]) -> Result<BTreeMap<String, Catalogue>> {
    let locales = open_locales()?;
    tags.iter()
        .map(|tag| Ok(((*tag).to_owned(), load_catalogue(&locales, tag)?)))
        .collect()
}

/// Reduce a catalogue entry to its identifier and shape, skipping comments.
fn message_shape(entry: &ast::Entry<&str>) -> Option<(String, MessageShape)> {
    let ast::Entry::Message(message) = entry else {
        return None;
    };
    let mut shape = MessageShape::default();
    if let Some(pattern) = &message.value {
        shape.opens_with_text = matches!(
            pattern.elements.first(),
            Some(ast::PatternElement::TextElement { .. })
        );
        collect_pattern(pattern, &mut shape);
    }
    Some((message.id.name.to_owned(), shape))
}

/// Add a pattern's text and variables to `shape`.
fn collect_pattern(pattern: &ast::Pattern<&str>, shape: &mut MessageShape) {
    for element in &pattern.elements {
        match element {
            ast::PatternElement::TextElement { value } => shape.text.push_str(value),
            ast::PatternElement::Placeable { expression } => collect_expression(expression, shape),
        }
    }
}

/// Add an expression's variables, and the text of any variants, to `shape`.
fn collect_expression(expression: &ast::Expression<&str>, shape: &mut MessageShape) {
    match expression {
        ast::Expression::Inline(inline) => collect_inline(inline, shape),
        ast::Expression::Select { selector, variants } => {
            collect_inline(selector, shape);
            for variant in variants {
                collect_pattern(&variant.value, shape);
            }
        }
    }
}

/// Add the variable an inline expression references, if it references one.
///
/// Literals and references to other messages carry no variable of their own.
/// Function and term arguments are not inspected, because no catalogue uses
/// them; a catalogue that starts to must extend this collector.
fn collect_inline(inline: &ast::InlineExpression<&str>, shape: &mut MessageShape) {
    match inline {
        ast::InlineExpression::VariableReference { id } => {
            shape.variables.insert(id.name.to_owned());
        }
        ast::InlineExpression::Placeable { expression } => collect_expression(expression, shape),
        _ => {}
    }
}

/// Collect the summary and help text compiled into `command`, by message key.
///
/// The keys are derived independently of the localizer, from the command path
/// and the argument identifiers, so a disagreement with the keys that
/// `LocalizeCmd` looks up shows as untranslated text.
pub(super) fn compiled_text(command: &clap::Command) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    collect_compiled_text(command, &[CATALOGUE_BASE.to_owned()], &mut found);
    found
}

/// Record one command's summary and option help, then visit its subcommands.
fn collect_compiled_text(
    command: &clap::Command,
    path: &[String],
    found: &mut BTreeMap<String, String>,
) {
    if let Some(about) = command.get_about() {
        found.insert(message_id_for(path, "about"), about.to_string());
    }
    for argument in command.get_arguments() {
        if let Some(help) = argument.get_help() {
            let suffix = format!("args.{}.help", argument.get_id());
            found.insert(message_id_for(path, &suffix), help.to_string());
        }
    }
    for child in command.get_subcommands() {
        let child_path = [path, &[child.get_name().to_owned()]].concat();
        collect_compiled_text(child, &child_path, found);
    }
}
