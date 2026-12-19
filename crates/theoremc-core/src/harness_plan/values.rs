//! Argument values the plan carries for resolved invocations.
//!
//! A resolved invocation passes one value per declared parameter. That value is
//! either a scalar-shaped [`PlanValue`] or an ordered struct-literal
//! [`RecordField`] list (decision D15):
//!
//! - [`PlanValue`] is a literal, a binding reference, or a list of values;
//! - a record may appear only at the root of an argument, because synthesizing
//!   `T { .. }` needs a type path that a nested map cannot supply;
//! - a list contains values only, so records cannot nest.
//!
//! This mirrors what the existing argument-lowering prototype already rejects,
//! but it rejects those shapes at construction with structural context rather
//! than at render time.
//!
//! Literals are `bool`, `i64`, [`FiniteF64`], and `String`. [`FiniteF64`]
//! refuses non-finite values and compares by bit pattern, so the whole plan
//! derives `Eq`: a `NaN` result is either impossible or an explicit, comparable
//! value, never a silent `Eq` violation.

use std::fmt;

use crate::harness_plan::invocation_error::ArgumentSegment;
use crate::harness_plan::names::{BindingId, FieldName};

/// A floating-point literal with total equality.
///
/// The constructor refuses infinities and NaN, so every `FiniteF64` is a finite
/// IEEE-754 value. Equality and hashing use the bit pattern, which is total for
/// the accepted domain and keeps `Eq` honest.
///
/// # Examples
///
/// ```
/// use theoremc_core::harness_plan::FiniteF64;
///
/// let pi = FiniteF64::try_new(3.5).expect("3.5 is finite");
/// assert_eq!(pi.get(), 3.5, "the finite value round-trips");
/// assert_eq!(
///     pi, FiniteF64::try_new(3.5).expect("3.5 is finite"),
///     "equal finite values compare equal",
/// );
/// assert_eq!(-0.0_f64, 0.0_f64, "IEEE-754 equality collapses signed zero");
/// assert_ne!(
///     FiniteF64::try_new(-0.0).expect("negative zero is finite"),
///     FiniteF64::try_new(0.0).expect("zero is finite"),
///     "bit-pattern equality keeps signed zero distinct",
/// );
/// assert!(FiniteF64::try_new(f64::NAN).is_err(), "NaN has no total order");
/// assert!(FiniteF64::try_new(f64::INFINITY).is_err(), "infinity is refused");
/// ```
#[derive(Debug, Clone, Copy)]
pub struct FiniteF64(f64);

impl FiniteF64 {
    /// Validates a finite floating-point literal.
    ///
    /// # Errors
    ///
    /// Returns [`PlanValueError::NonFiniteFloat`] when the value is NaN or
    /// infinite.
    pub fn try_new(value: f64) -> Result<Self, PlanValueError> {
        if value.is_finite() {
            Ok(Self(value))
        } else {
            Err(PlanValueError::NonFiniteFloat {
                value: value.to_string(),
            })
        }
    }

    /// Returns the underlying float.
    #[must_use]
    pub const fn get(self) -> f64 {
        self.0
    }

    /// Returns the value's bit pattern, which defines its equality and hash.
    #[must_use]
    const fn bits(self) -> u64 {
        self.0.to_bits()
    }
}

impl PartialEq for FiniteF64 {
    fn eq(&self, other: &Self) -> bool {
        self.bits() == other.bits()
    }
}

impl Eq for FiniteF64 {}

impl std::hash::Hash for FiniteF64 {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.bits().hash(state);
    }
}

impl fmt::Display for FiniteF64 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// A scalar literal in an argument.
///
/// # Examples
///
/// ```
/// use theoremc_core::harness_plan::{FiniteF64, PlanLiteral};
///
/// let flag = PlanLiteral::Bool(true);
/// let label = PlanLiteral::String("graph".to_owned());
/// let count = PlanLiteral::Integer(42);
/// let ratio = PlanLiteral::Float(FiniteF64::try_new(0.5).expect("finite"));
/// assert_ne!(flag, label, "different literal variants stay distinct");
/// assert_ne!(
///     count, PlanLiteral::Integer(43), "different integer literals stay distinct",
/// );
/// assert_eq!(
///     ratio, PlanLiteral::Float(FiniteF64::try_new(0.5).expect("finite")),
///     "equal finite floats compare equal",
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PlanLiteral {
    /// A boolean literal.
    Bool(bool),
    /// A signed integer literal.
    Integer(i64),
    /// A finite floating-point literal.
    Float(FiniteF64),
    /// A string literal.
    String(String),
}

/// A decoded argument value below the argument root.
///
/// # Examples
///
/// ```
/// use theoremc_core::harness_plan::{BindingId, PlanLiteral, PlanValue};
///
/// let reference = PlanValue::Binding(BindingId::source("graph").expect("valid name"));
/// let list = PlanValue::List(vec![PlanLiteral::Integer(1).into(), reference.clone()]);
/// let expected = PlanValue::List(vec![
///     PlanValue::Literal(PlanLiteral::Integer(1)),
///     reference,
/// ]);
/// assert_eq!(list, expected, "a plan list preserves its element order");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PlanValue {
    /// A scalar literal.
    Literal(PlanLiteral),
    /// A reference to an earlier binding.
    Binding(BindingId),
    /// An ordered list of values.
    List(Vec<Self>),
}

impl From<PlanLiteral> for PlanValue {
    fn from(literal: PlanLiteral) -> Self {
        Self::Literal(literal)
    }
}

impl From<BindingId> for PlanValue {
    fn from(binding: BindingId) -> Self {
        Self::Binding(binding)
    }
}

/// One field of a struct-literal argument, retaining the author's order.
///
/// # Examples
///
/// ```
/// use theoremc_core::harness_plan::{FieldName, PlanLiteral, PlanValue, RecordField};
///
/// let field = RecordField::new(
///     FieldName::try_new("id").expect("a valid field name"),
///     PlanValue::from(PlanLiteral::Integer(1)),
/// );
/// assert_eq!(field.name().as_str(), "id", "a record field exposes its name");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RecordField {
    /// The field name, from the author's YAML key.
    name: FieldName,
    /// The field's value.
    value: PlanValue,
}

impl RecordField {
    /// Builds one record field.
    #[must_use]
    pub const fn new(name: FieldName, value: PlanValue) -> Self {
        Self { name, value }
    }

    /// Returns the field name.
    #[must_use]
    pub const fn name(&self) -> &FieldName {
        &self.name
    }

    /// Returns the field value.
    #[must_use]
    pub const fn value(&self) -> &PlanValue {
        &self.value
    }
}

/// One argument passed to a resolved action.
///
/// The two shapes are private so an argument cannot be built in an unsupported
/// state, and [`ArgumentValue::view`] lends either shape to a renderer.
///
/// # Examples
///
/// ```
/// use theoremc_core::harness_plan::{
///     ArgumentValue, ArgumentValueView, FieldName, PlanLiteral, PlanValue, RecordField,
/// };
///
/// let scalar = ArgumentValue::value(PlanValue::from(PlanLiteral::Integer(7)));
/// assert!(
///     matches!(scalar.view(), ArgumentValueView::Value(_)),
///     "a scalar argument views as a value",
/// );
///
/// let record = ArgumentValue::record(vec![RecordField::new(
///     FieldName::try_new("id").expect("valid"),
///     PlanValue::from(PlanLiteral::Integer(1)),
/// )])
/// .expect("distinct field names");
/// match record.view() {
///     ArgumentValueView::Record(fields) => {
///         assert_eq!(fields.len(), 1, "a record argument exposes its fields");
///     }
///     ArgumentValueView::Value(_) => panic!("a record argument must view as a record"),
/// }
///
/// let repeated = ArgumentValue::record(vec![
///     RecordField::new(
///         FieldName::try_new("id").expect("valid"),
///         PlanValue::from(PlanLiteral::Integer(1)),
///     ),
///     RecordField::new(
///         FieldName::try_new("id").expect("valid"),
///         PlanValue::from(PlanLiteral::Integer(2)),
///     ),
/// ]);
/// assert!(repeated.is_err(), "field names must be distinct");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ArgumentValue(ArgumentValueRepr);

/// The private shape of an [`ArgumentValue`].
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum ArgumentValueRepr {
    /// A value-shaped argument.
    Value(PlanValue),
    /// A struct-literal argument with ordered, distinct fields.
    Record(Vec<RecordField>),
}

impl ArgumentValue {
    /// Builds a value-shaped argument.
    #[must_use]
    pub const fn value(value: PlanValue) -> Self {
        Self(ArgumentValueRepr::Value(value))
    }

    /// Builds a struct-literal argument.
    ///
    /// # Errors
    ///
    /// Returns [`PlanValueError::DuplicateField`] when two fields share a name.
    pub fn record(fields: Vec<RecordField>) -> Result<Self, PlanValueError> {
        for (index, field) in fields.iter().enumerate() {
            let earlier = fields
                .iter()
                .take(index)
                .any(|previous| previous.name() == field.name());
            if earlier {
                return Err(PlanValueError::DuplicateField {
                    field: field.name().clone(),
                });
            }
        }
        Ok(Self(ArgumentValueRepr::Record(fields)))
    }

    /// Lends the argument's shape to a renderer.
    #[must_use]
    pub fn view(&self) -> ArgumentValueView<'_> {
        match &self.0 {
            ArgumentValueRepr::Value(value) => ArgumentValueView::Value(value),
            ArgumentValueRepr::Record(fields) => ArgumentValueView::Record(fields),
        }
    }

    /// Returns every binding the argument refers to, in traversal order.
    ///
    /// Traversal is the order a renderer evaluates arguments in: fields in
    /// author order, list elements in list order, depth-first. The returned
    /// positions are the ordinal a scope diagnostic reports.
    #[must_use]
    pub(crate) fn binding_uses(&self) -> Vec<BindingUse<'_>> {
        let mut uses = Vec::new();
        match &self.0 {
            ArgumentValueRepr::Value(value) => value.collect_uses(&mut uses),
            ArgumentValueRepr::Record(fields) => {
                for field in fields {
                    collect_field_uses(field, &mut uses);
                }
            }
        }
        uses
    }
}

/// Appends one list element's uses, each prefixed by its index.
fn collect_element_uses<'a>(element: &'a PlanValue, index: usize, uses: &mut Vec<BindingUse<'a>>) {
    let mut nested = Vec::new();
    element.collect_uses(&mut nested);
    for mut use_site in nested {
        use_site.path.insert(0, ArgumentSegment::Element(index));
        uses.push(use_site);
    }
}

/// Appends one record field's uses, each prefixed by the field's own step.
fn collect_field_uses<'a>(field: &'a RecordField, uses: &mut Vec<BindingUse<'a>>) {
    let mut nested = Vec::new();
    field.value().collect_uses(&mut nested);
    for mut use_site in nested {
        use_site
            .path
            .insert(0, ArgumentSegment::Field(field.name()));
        uses.push(use_site);
    }
}

/// One binding use inside an argument, with the text path that located it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BindingUse<'a> {
    /// The binding the argument refers to.
    pub(crate) binding: &'a BindingId,
    /// The field or element path from the argument root to the use.
    pub(crate) path: Vec<ArgumentSegment<'a>>,
}

impl PlanValue {
    /// Appends every binding use in this value, depth-first.
    fn collect_uses<'a>(&'a self, uses: &mut Vec<BindingUse<'a>>) {
        match self {
            Self::Literal(_) => {}
            Self::Binding(binding) => uses.push(BindingUse {
                binding,
                path: Vec::new(),
            }),
            Self::List(elements) => {
                for (index, element) in elements.iter().enumerate() {
                    collect_element_uses(element, index, uses);
                }
            }
        }
    }
}

/// A borrowed view of one argument's shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArgumentValueView<'a> {
    /// A value-shaped argument.
    Value(&'a PlanValue),
    /// A struct-literal argument with ordered fields.
    Record(&'a [RecordField]),
}

/// Why an argument value could not be built.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum PlanValueError {
    /// A floating-point literal was not finite.
    #[error("float literal {value} is not finite")]
    NonFiniteFloat {
        /// The rejected value, rendered.
        value: String,
    },
    /// Two record fields shared a name.
    #[error("record argument names field '{field}' more than once")]
    DuplicateField {
        /// The repeated field name.
        field: FieldName,
    },
}
