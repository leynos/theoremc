//! Resolved invocations: ordered arguments, passing modes, and results.
//!
//! Author argument order carries no meaning. [`ResolvedInvocation::try_new`]
//! takes an unordered argument map and produces arguments in the order the
//! signature declares, so two authors who list the same arguments differently
//! build the same plan. Arity errors (an unknown or missing argument) are
//! reported separately from type-shape errors such as a record argument for a
//! parameter whose type cannot name a struct (`INV-arguments`).
//!
//! The signature itself lives in [`super::action`]; this module owns the call
//! site, the ordered arguments, the invocation mode, and the optional result.

use indexmap::IndexMap;

use crate::harness_plan::action::{ActionParameter, InvocationMode, PassingMode, ResolvedAction};
use crate::harness_plan::identity::PlanSection;
use crate::harness_plan::invocation_error::{InvocationError, InvocationErrorKind};
use crate::harness_plan::names::{BindingId, ParameterName};
use crate::harness_plan::values::{ArgumentValue, ArgumentValueView};

/// One argument of a resolved invocation, paired with its declared parameter.
///
/// # Examples
///
/// ```
/// use theoremc_core::harness_plan::{
///     ActionParameter, ArgumentValue, ParameterName, PassingMode, PlanLiteral, PlanValue,
///     ResolvedArgument, RustType,
/// };
///
/// let argument = ResolvedArgument::new(
///     ActionParameter::new(
///         ParameterName::try_new("value").expect("valid"),
///         RustType::try_new("u8").expect("valid"),
///     ),
///     ArgumentValue::value(PlanValue::from(PlanLiteral::Integer(3))),
/// );
/// assert_eq!(
///     argument.passing_mode(),
///     PassingMode::Move,
///     "a value argument passes by move",
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ResolvedArgument {
    /// The declared parameter this argument fills.
    parameter: ActionParameter,
    /// The argument's value.
    value: ArgumentValue,
}

impl ResolvedArgument {
    /// Pairs a declared parameter with its argument value.
    #[must_use]
    pub const fn new(parameter: ActionParameter, value: ArgumentValue) -> Self {
        Self { parameter, value }
    }

    /// Returns the declared parameter.
    #[must_use]
    pub const fn parameter(&self) -> &ActionParameter {
        &self.parameter
    }

    /// Returns the argument's value shape.
    #[must_use]
    pub const fn value(&self) -> &ArgumentValue {
        &self.value
    }

    /// Returns the passing mode the declared parameter implies.
    #[must_use]
    pub fn passing_mode(&self) -> PassingMode {
        self.parameter.passing_mode()
    }
}

/// Where an invocation sits in its theorem source.
///
/// A `let` site always binds a result; a `do` site may or may not. The two are
/// distinct constructors so an operation's identity section cannot disagree
/// with its kind (`INV-section-kind`, decision D17).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum InvocationSite {
    /// A `Let` step at a zero-based position.
    Let(usize),
    /// A `Do` step at a zero-based position.
    Do(usize),
}

impl InvocationSite {
    /// Returns the zero-based position of the step.
    #[must_use]
    pub const fn position(self) -> usize {
        match self {
            Self::Let(position) | Self::Do(position) => position,
        }
    }

    /// Returns the section this site's identity belongs to.
    #[must_use]
    pub const fn section(self) -> PlanSection {
        match self {
            Self::Let(_) => PlanSection::Let,
            Self::Do(_) => PlanSection::Do,
        }
    }
}

/// A validated invocation: one action, its arguments, and its optional result.
///
/// # Examples
///
/// ```
/// use theoremc_core::harness_plan::{
///     ActionParameter, ArgumentValue, BindingId, InvocationMode, InvocationSite, ParameterName,
///     PlanLiteral, PlanValue, ResolvedAction, ResolvedInvocation, RustType,
/// };
/// use theoremc_core::canonical_action_name::CanonicalActionName;
/// use indexmap::IndexMap;
///
/// let action = ResolvedAction::try_new(
///     CanonicalActionName::new("demo.normalize").expect("canonical"),
///     vec![ActionParameter::new(
///         ParameterName::try_new("value").expect("valid"),
///         RustType::try_new("&u8").expect("valid"),
///     )],
///     RustType::try_new("u8").expect("valid"),
/// )
/// .expect("distinct parameters");
///
/// let arguments = IndexMap::from([(
///     ParameterName::try_new("value").expect("valid"),
///     ArgumentValue::value(PlanValue::from(PlanLiteral::Integer(3))),
/// )]);
/// let invocation = ResolvedInvocation::try_new(
///     InvocationSite::Let(0),
///     action,
///     &arguments,
///     Some(BindingId::source("once").expect("valid")),
/// )
/// .expect("complete arguments");
/// assert_eq!(invocation.mode(), InvocationMode::Call, "a let site is a call");
/// assert_eq!(
///     invocation.site(),
///     InvocationSite::Let(0),
///     "the let site round-trips",
/// );
/// assert_eq!(
///     invocation.result().map(ToString::to_string),
///     Some("once".to_owned()),
///     "the result binding round-trips",
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ResolvedInvocation {
    /// Where the invocation sits in the source document.
    site: InvocationSite,
    /// The resolved action and its declared signature.
    action: ResolvedAction,
    /// Arguments in declared parameter order.
    arguments: Vec<ResolvedArgument>,
    /// The mode the renderer uses to invoke the action.
    mode: InvocationMode,
    /// The binding the result is stored in, when there is one.
    result: Option<BindingId>,
}

impl ResolvedInvocation {
    /// Validates and orders an invocation's arguments against its signature.
    ///
    /// # Errors
    ///
    /// Returns [`InvocationError`] when a `let` site has no result binding, an
    /// argument names no declared parameter, a declared parameter has no
    /// argument, or a record argument targets a parameter type that cannot name
    /// a struct.
    pub fn try_new(
        site: InvocationSite,
        action: ResolvedAction,
        arguments: &IndexMap<ParameterName, ArgumentValue>,
        result: Option<BindingId>,
    ) -> Result<Self, InvocationError> {
        reject_missing_let_result(site, result.as_ref(), &action)?;
        let ordered = order_arguments(&action, arguments)?;
        Ok(Self {
            site,
            action,
            arguments: ordered,
            mode: InvocationMode::Call,
            result,
        })
    }

    /// Returns the invocation's source site.
    #[must_use]
    pub const fn site(&self) -> InvocationSite {
        self.site
    }

    /// Returns the resolved action.
    #[must_use]
    pub const fn action(&self) -> &ResolvedAction {
        &self.action
    }

    /// Returns the arguments in declared parameter order.
    #[must_use]
    pub fn arguments(&self) -> &[ResolvedArgument] {
        &self.arguments
    }

    /// Returns the invocation mode.
    #[must_use]
    pub const fn mode(&self) -> InvocationMode {
        self.mode
    }

    /// Returns the binding the result is stored in, when there is one.
    #[must_use]
    pub const fn result(&self) -> Option<&BindingId> {
        self.result.as_ref()
    }

    /// Lends a read-only view of the invocation to a renderer.
    #[must_use]
    pub fn view(&self) -> ResolvedInvocationView<'_> {
        ResolvedInvocationView {
            site: self.site,
            action: &self.action,
            arguments: &self.arguments,
            mode: self.mode,
            result: self.result.as_ref(),
        }
    }
}

/// A borrowed, read-only view of a [`ResolvedInvocation`].
#[derive(Debug, Clone, Copy)]
pub struct ResolvedInvocationView<'a> {
    /// Where the invocation sits in the source document.
    site: InvocationSite,
    /// The resolved action and its declared signature.
    action: &'a ResolvedAction,
    /// Arguments in declared parameter order.
    arguments: &'a [ResolvedArgument],
    /// The invocation mode.
    mode: InvocationMode,
    /// The binding the result is stored in.
    result: Option<&'a BindingId>,
}

impl<'a> ResolvedInvocationView<'a> {
    /// Returns the invocation's source site.
    #[must_use]
    pub const fn site(self) -> InvocationSite {
        self.site
    }

    /// Returns the resolved action.
    #[must_use]
    pub const fn action(self) -> &'a ResolvedAction {
        self.action
    }

    /// Returns the arguments in declared parameter order.
    #[must_use]
    pub const fn arguments(self) -> &'a [ResolvedArgument] {
        self.arguments
    }

    /// Returns the invocation mode.
    #[must_use]
    pub const fn mode(self) -> InvocationMode {
        self.mode
    }

    /// Returns the result binding, when there is one.
    #[must_use]
    pub const fn result(self) -> Option<&'a BindingId> {
        self.result
    }
}

/// Rejects a `let` site that failed to bind a result.
fn reject_missing_let_result(
    site: InvocationSite,
    result: Option<&BindingId>,
    action: &ResolvedAction,
) -> Result<(), InvocationError> {
    if matches!(site, InvocationSite::Let(_)) && result.is_none() {
        return Err(InvocationError {
            action: action.name().clone(),
            parameter: None,
            kind: InvocationErrorKind::MissingLetResult,
            path: None,
        });
    }
    Ok(())
}

/// Returns the arguments in declared parameter order.
fn order_arguments(
    action: &ResolvedAction,
    arguments: &IndexMap<ParameterName, ArgumentValue>,
) -> Result<Vec<ResolvedArgument>, InvocationError> {
    if let Some(unknown) = arguments
        .keys()
        .find(|name| !action.parameters().iter().any(|p| p.name() == *name))
    {
        return Err(InvocationError {
            action: action.name().clone(),
            parameter: Some(unknown.clone()),
            kind: InvocationErrorKind::UndeclaredParameter,
            path: None,
        });
    }
    let mut ordered = Vec::with_capacity(action.parameters().len());
    for parameter in action.parameters() {
        let Some(value) = arguments.get(parameter.name()) else {
            return Err(InvocationError {
                action: action.name().clone(),
                parameter: Some(parameter.name().clone()),
                kind: InvocationErrorKind::MissingParameter,
                path: None,
            });
        };
        reject_unsupported_record(parameter, value, action)?;
        ordered.push(ResolvedArgument::new(parameter.clone(), value.clone()));
    }
    Ok(ordered)
}

/// Rejects a record argument for a parameter whose type cannot name a struct.
fn reject_unsupported_record(
    parameter: &ActionParameter,
    value: &ArgumentValue,
    action: &ResolvedAction,
) -> Result<(), InvocationError> {
    let is_record = matches!(value.view(), ArgumentValueView::Record(_));
    if is_record && !parameter.accepts_record() {
        return Err(InvocationError {
            action: action.name().clone(),
            parameter: Some(parameter.name().clone()),
            kind: InvocationErrorKind::UnsupportedRecordType {
                declared: parameter.declared().source().to_owned(),
            },
            path: None,
        });
    }
    Ok(())
}
