//! Parsing and canonicalization for Rust type strings.
//!
//! The schema compares declared types by canonical token text, and the harness
//! plan does the same for action signatures and symbolic-value types. Both
//! callers reach the one `syn`-backed implementation here rather than keeping
//! their own copies (decision D13).

use quote::ToTokens;
use syn::{
    AngleBracketedGenericArguments, BoundLifetimes, GenericArgument, GenericParam,
    ParenthesizedGenericArguments, PathArguments, ReturnType, Type, TypeArray, TypeFnPtr,
    TypeGroup, TypeImplTrait, TypeMacro, TypeParen, TypePath, TypePtr, TypeReference, TypeSlice,
    TypeTraitObject, TypeTuple,
};

/// Lifetime names bound by an enclosing `for<..>` binder.
#[derive(Clone, Copy)]
struct LifetimeScope<'a>(&'a [String]);

impl LifetimeScope<'_> {
    /// Scope with no bound lifetimes.
    const EMPTY: LifetimeScope<'static> = LifetimeScope(&[]);

    /// Reports whether `name` is bound in this scope.
    fn contains(&self, name: &str) -> bool {
        self.0.iter().any(|bound| bound == name)
    }
}

/// Parses a theorem-owned Rust type string.
pub(crate) fn parse(ty: &str) -> Result<Type, syn::Error> {
    syn::parse_str(ty.trim())
}

/// Returns the canonical token stream for a valid Rust type string.
pub(crate) fn canonical_token_stream(ty: &str) -> Option<String> {
    parse(ty)
        .ok()
        .map(|parsed| parsed.to_token_stream().to_string())
}

/// Removes parentheses and parser groups wrapping a type.
///
/// Parentheses do not change a type's outermost shape, so `(&u8)` is the same
/// reference type as `&u8` and `(Config)` is the same path type as `Config`.
fn peel_parentheses(mut ty: Type) -> Type {
    loop {
        match ty {
            Type::Paren(paren) => ty = *paren.elem,
            Type::Group(group) => ty = *group.elem,
            other => return other,
        }
    }
}

/// Reports whether a type's outermost layer is a reference, and whether it is
/// mutable.
///
/// `Some(true)` is `&mut T`, `Some(false)` is `&T` or `&'a T`, and `None` is any
/// other outermost shape, including `Box<&mut T>` and `Option<&T>`. Parentheses
/// and parser groups are transparent: `(&u8)` is a shared reference and
/// `(&mut u8)` is a mutable reference. Only the outermost reference decides how
/// an argument is passed.
pub(crate) fn outer_reference(ty: &str) -> Option<bool> {
    match peel_parentheses(parse(ty).ok()?) {
        Type::Reference(reference) => Some(reference.mutability.is_some()),
        _ => None,
    }
}

/// Reports whether a type can name a struct literal target.
///
/// A struct literal needs a path type with no qualified self and no generic
/// arguments, after removing parentheses and at most one reference layer.
/// `Config`, `(Config)`, `&Config` and `&(Config)` qualify; `Vec<u8>`,
/// `Box<Config>`, `Option<&T>` and `(u8, u8)` do not, because their inner types
/// cannot be spelled as path segments.
pub(crate) fn is_struct_literal_target(ty: &str) -> bool {
    let Ok(parsed) = parse(ty) else {
        return false;
    };
    let unwrapped = peel_parentheses(parsed);
    let target = match unwrapped {
        Type::Reference(reference) => peel_parentheses(*reference.elem),
        other => other,
    };
    let Type::Path(path) = target else {
        return false;
    };
    path.qself.is_none()
        && path
            .path
            .segments
            .iter()
            .all(|segment| matches!(segment.arguments, PathArguments::None))
}

/// Parses a Rust type and returns its first free named lifetime.
///
/// A lifetime is "free" when it is named, is neither `'static` nor `'_`, and
/// is not bound by a `for<..>` binder around the position it appears in.
/// Parsing failures are reported as [`syn::Error`]; a type that parses but
/// carries no free named lifetime yields `Ok(None)`.
pub(crate) fn parse_with_free_named_lifetime(ty: &str) -> Result<Option<String>, syn::Error> {
    let parsed = parse(ty)?;
    Ok(free_named_lifetime_in_type(&parsed, LifetimeScope::EMPTY))
}

/// Returns the first free named lifetime in a Rust type string.
#[cfg(test)]
pub(crate) fn free_named_lifetime(ty: &str) -> Option<String> {
    parse(ty)
        .ok()
        .and_then(|parsed| free_named_lifetime_in_type(&parsed, LifetimeScope::EMPTY))
}

/// Scans one parsed type for a free named lifetime.
///
/// The scan recurses through the composite `syn::Type` variants that can
/// contain a lifetime, including function pointers and `Fn`-family
/// parenthesized arguments.
fn free_named_lifetime_in_type(ty: &Type, scope: LifetimeScope<'_>) -> Option<String> {
    match ty {
        Type::Array(array) => free_named_lifetime_in_array(array, scope),
        Type::FnPtr(fn_ptr) => free_named_lifetime_in_fn_ptr(fn_ptr, scope),
        Type::Group(group) => free_named_lifetime_in_group(group, scope),
        Type::ImplTrait(impl_trait) => free_named_lifetime_in_impl_trait(impl_trait, scope),
        Type::Macro(type_macro) => free_named_lifetime_in_macro(type_macro, scope),
        Type::Paren(paren) => free_named_lifetime_in_paren(paren, scope),
        Type::Path(path) => free_named_lifetime_in_path(path, scope),
        Type::Ptr(ptr) => free_named_lifetime_in_ptr(ptr, scope),
        Type::Reference(reference) => free_named_lifetime_in_reference(reference, scope),
        Type::Slice(slice) => free_named_lifetime_in_slice(slice, scope),
        Type::TraitObject(trait_object) => free_named_lifetime_in_trait_object(trait_object, scope),
        Type::Tuple(tuple) => free_named_lifetime_in_tuple(tuple, scope),
        _ => None,
    }
}

/// Scans an array element type.
fn free_named_lifetime_in_array(ty: &TypeArray, scope: LifetimeScope<'_>) -> Option<String> {
    free_named_lifetime_in_type(&ty.elem, scope)
}

/// Scans a function-pointer type for a free named lifetime.
///
/// A `for<..>` binder written on the pointer introduces lifetimes that are
/// bound across its whole signature, so the binder is added to the scope
/// before the signature is scanned.
fn free_named_lifetime_in_fn_ptr(ty: &TypeFnPtr, scope: LifetimeScope<'_>) -> Option<String> {
    ty.lifetimes.as_ref().map_or_else(
        || free_named_lifetime_in_fn_ptr_signature(ty, scope),
        |lifetimes| {
            let scoped_lifetimes = scoped_lifetimes(scope, Some(lifetimes));
            free_named_lifetime_in_fn_ptr_signature(ty, LifetimeScope(&scoped_lifetimes))
        },
    )
}

/// Scans the inputs and output of a function-pointer signature.
///
/// Earlier `syn` releases exposed each input as a bare type; `syn 3` wraps it
/// in a [`NamedArg`], so the argument type is read from its `ty` field.
fn free_named_lifetime_in_fn_ptr_signature(
    ty: &TypeFnPtr,
    scope: LifetimeScope<'_>,
) -> Option<String> {
    ty.inputs
        .iter()
        .find_map(|arg| free_named_lifetime_in_type(&arg.ty, scope))
        .or_else(|| free_named_lifetime_in_return_type(&ty.output, scope))
}

/// Scans the inner type of a grouped type.
fn free_named_lifetime_in_group(ty: &TypeGroup, scope: LifetimeScope<'_>) -> Option<String> {
    free_named_lifetime_in_type(&ty.elem, scope)
}

/// Scans the bounds of an `impl Trait` type.
fn free_named_lifetime_in_impl_trait(
    ty: &TypeImplTrait,
    scope: LifetimeScope<'_>,
) -> Option<String> {
    ty.bounds
        .iter()
        .find_map(|bound| free_named_lifetime_in_type_param_bound(bound, scope))
}

/// Scans the path arguments of a macro invocation used as a type.
fn free_named_lifetime_in_macro(ty: &TypeMacro, scope: LifetimeScope<'_>) -> Option<String> {
    free_named_lifetime_in_path_arguments(&ty.mac.path.segments, scope)
}

/// Scans the inner type of a parenthesized type.
fn free_named_lifetime_in_paren(ty: &TypeParen, scope: LifetimeScope<'_>) -> Option<String> {
    free_named_lifetime_in_type(&ty.elem, scope)
}

/// Scans the path arguments of a named type.
fn free_named_lifetime_in_path(ty: &TypePath, scope: LifetimeScope<'_>) -> Option<String> {
    free_named_lifetime_in_path_arguments(&ty.path.segments, scope)
}

/// Scans the pointee type of a raw pointer.
fn free_named_lifetime_in_ptr(ty: &TypePtr, scope: LifetimeScope<'_>) -> Option<String> {
    free_named_lifetime_in_type(&ty.elem, scope)
}

/// Scans a reference's lifetime and then the referent type.
fn free_named_lifetime_in_reference(
    ty: &TypeReference,
    scope: LifetimeScope<'_>,
) -> Option<String> {
    ty.lifetime
        .as_ref()
        .and_then(|lifetime| free_named_lifetime_name(&lifetime.ident.to_string(), scope))
        .or_else(|| free_named_lifetime_in_type(&ty.elem, scope))
}

/// Scans the element type of a slice.
fn free_named_lifetime_in_slice(ty: &TypeSlice, scope: LifetimeScope<'_>) -> Option<String> {
    free_named_lifetime_in_type(&ty.elem, scope)
}

/// Scans the bounds of a trait object.
fn free_named_lifetime_in_trait_object(
    ty: &TypeTraitObject,
    scope: LifetimeScope<'_>,
) -> Option<String> {
    ty.bounds
        .iter()
        .find_map(|bound| free_named_lifetime_in_type_param_bound(bound, scope))
}

/// Scans each element of a tuple type.
fn free_named_lifetime_in_tuple(ty: &TypeTuple, scope: LifetimeScope<'_>) -> Option<String> {
    ty.elems
        .iter()
        .find_map(|elem| free_named_lifetime_in_type(elem, scope))
}

/// Scans a return type, treating the default form as having none.
fn free_named_lifetime_in_return_type(
    output: &ReturnType,
    scope: LifetimeScope<'_>,
) -> Option<String> {
    match output {
        ReturnType::Default => None,
        ReturnType::Type(_, ty) => free_named_lifetime_in_type(ty, scope),
    }
}

/// Scans one trait or lifetime bound.
fn free_named_lifetime_in_type_param_bound(
    bound: &syn::TypeParamBound,
    scope: LifetimeScope<'_>,
) -> Option<String> {
    match bound {
        syn::TypeParamBound::Trait(trait_bound) => trait_bound.lifetimes.as_ref().map_or_else(
            || free_named_lifetime_in_path_arguments(&trait_bound.path.segments, scope),
            |lifetimes| {
                let scoped_lifetimes = scoped_lifetimes(scope, Some(lifetimes));
                free_named_lifetime_in_path_arguments(
                    &trait_bound.path.segments,
                    LifetimeScope(&scoped_lifetimes),
                )
            },
        ),
        syn::TypeParamBound::Lifetime(lifetime) => {
            free_named_lifetime_name(&lifetime.ident.to_string(), scope)
        }
        _ => None,
    }
}

/// Scans each path segment's arguments.
fn free_named_lifetime_in_path_arguments(
    segments: &syn::punctuated::Punctuated<syn::PathSegment, syn::token::PathSep>,
    scope: LifetimeScope<'_>,
) -> Option<String> {
    segments
        .iter()
        .find_map(|segment| free_named_lifetime_in_arguments(&segment.arguments, scope))
}

/// Scans angle-bracketed or parenthesized path arguments.
fn free_named_lifetime_in_arguments(
    arguments: &PathArguments,
    scope: LifetimeScope<'_>,
) -> Option<String> {
    match arguments {
        PathArguments::None => None,
        PathArguments::AngleBracketed(angle_bracketed) => {
            free_named_lifetime_in_angle_bracketed_arguments(angle_bracketed, scope)
        }
        PathArguments::Parenthesized(parenthesized) => {
            free_named_lifetime_in_parenthesized_arguments(parenthesized, scope)
        }
    }
}

/// Scans each generic argument.
fn free_named_lifetime_in_angle_bracketed_arguments(
    arguments: &AngleBracketedGenericArguments,
    scope: LifetimeScope<'_>,
) -> Option<String> {
    arguments.args.iter().find_map(|argument| match argument {
        GenericArgument::Lifetime(lifetime) => {
            free_named_lifetime_name(&lifetime.ident.to_string(), scope)
        }
        GenericArgument::Type(ty) => free_named_lifetime_in_type(ty, scope),
        GenericArgument::AssocType(assoc) => free_named_lifetime_in_type(&assoc.ty, scope),
        GenericArgument::Constraint(constraint) => constraint
            .bounds
            .iter()
            .find_map(|bound| free_named_lifetime_in_type_param_bound(bound, scope)),
        _ => None,
    })
}

/// Scans the inputs and output of parenthesized generic arguments.
///
/// This is the `(A) -> B` form of a `Fn`-family bound or path, such as
/// `dyn Fn(&'a T)`. In `syn 3` each input is a [`NamedArg`] whose `ty` field
/// holds the argument type.
fn free_named_lifetime_in_parenthesized_arguments(
    arguments: &ParenthesizedGenericArguments,
    scope: LifetimeScope<'_>,
) -> Option<String> {
    arguments
        .inputs
        .iter()
        .find_map(|arg| free_named_lifetime_in_type(&arg.ty, scope))
        .or_else(|| free_named_lifetime_in_return_type(&arguments.output, scope))
}

/// Builds a scope extended by the names bound at `new_lifetimes`.
fn scoped_lifetimes(
    scope: LifetimeScope<'_>,
    new_lifetimes: Option<&BoundLifetimes>,
) -> Vec<String> {
    let mut scoped = scope.0.to_vec();
    if let Some(lifetimes) = new_lifetimes {
        scoped.extend(lifetimes.lifetimes.iter().filter_map(|param| match param {
            GenericParam::Lifetime(lifetime) => Some(lifetime.lifetime.ident.to_string()),
            _ => None,
        }));
    }
    scoped
}

/// Returns `name` when it is free, ignoring reserved and bound names.
fn free_named_lifetime_name(name: &str, scope: LifetimeScope<'_>) -> Option<String> {
    if is_reserved_lifetime_name(name) || is_bound_lifetime(name, scope) {
        None
    } else {
        Some(name.to_owned())
    }
}

/// Reports whether a lifetime name is reserved (`'static` or `'_`).
fn is_reserved_lifetime_name(name: &str) -> bool {
    name == "static" || name == "_"
}

/// Reports whether an enclosing binder already binds `name`.
fn is_bound_lifetime(name: &str, scope: LifetimeScope<'_>) -> bool {
    scope.contains(name)
}

#[cfg(test)]
#[path = "rust_type_property_tests.rs"]
mod property_tests;

#[cfg(test)]
#[path = "rust_type_tests.rs"]
mod tests;
