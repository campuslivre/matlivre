//! The errors that several functions give, in the words of MATLAB R2026b.

use crate::error::{rt_id, LangError};
use crate::value::Value;

type R<T> = Result<T, LangError>;

pub(super) fn too_few_inputs<T>() -> R<T> {
    rt_id("MATLAB:narginchk:notEnoughInputs", "Not enough input arguments.")
}

/// An argument that is not a model nor a matrix.
pub(super) fn wrong_operand<T>(v: &Value) -> R<T> {
    rt_id("Control:general:InvalidOperand", format!("Invalid operand. Variables of type \"{}\" cannot be combined with other models.", v.class_name()))
}

pub(super) fn different_sample_times<T>() -> R<T> {
    rt_id("Control:combination:SampleTimeMismatch", "Sampling times must agree.")
}

/// A model where MATLAB only takes values.
pub fn not_numeric<T>() -> R<T> {
    rt_id("MATLAB:math:mustBeNumericCharOrLogical", "Invalid data type. Argument must be numeric, char, or logical.")
}

/// The numbers of inputs and outputs do not fit in a sum or in a product.
pub(super) fn different_sizes<T>() -> R<T> {
    rt_id("Control:combination:IncompatibleIODims", "Model I/O dimensions must agree.")
}

pub(super) fn wrong_exponent<T>() -> R<T> {
    rt_id("Control:transformation:mpower2", "In the expression \"M^K\", the exponent K must be a scalar integer.")
}

pub(super) fn power_not_square<T>() -> R<T> {
    rt_id("Control:transformation:mpower1", "In the expression \"M^K\", the model M must have the same number of inputs and outputs.")
}

pub(super) fn wrong_loop_sizes<T>() -> R<T> {
    rt_id("Control:combination:feedback5", "The first and second arguments of the \"feedback\" command must have compatible I/O sizes.")
}

pub(super) fn not_pairs<T>() -> R<T> {
    rt_id("Control:general:OptionHelper1", "Invalid syntax. Use name/value pairs to specify options and property values.")
}

/// The numerators and the denominators of a tf are not those of the same channels.
pub(super) fn different_tables<T>() -> R<T> {
    rt_id("Control:ltiobject:tfProperties2", "The values of the \"Numerator\" and \"Denominator\" properties must be arrays of compatible sizes.")
}

/// Names, paths or units of the states that are more or fewer than them.
pub(super) fn wrong_state_texts<T>(property: &str) -> R<T> {
    rt_id("Control:ltiobject:ssProperties3", format!("The value of the \"{property}\" property must match the number of states."))
}

/// `sys(:,:,k)`, or a function that takes the number of a model in an array, with only one model.
pub(super) fn beyond_array<T>() -> R<T> {
    rt_id("Control:ltiobject:access2", "One of the indices J1,...,JN exceeds the system array dimensions.")
}

/// A function that has no meaning for models of a class.
pub(super) fn wrong_class<T>(command: &str, class: &str) -> R<T> {
    rt_id("Control:general:NotSupportedModelsofClass", format!("The \"{command}\" command cannot be used for models of class \"{class}\"."))
}

/// A matrix of an ss with other values than finite numbers.
pub(super) fn wrong_matrix<T>(name: &str) -> R<T> {
    rt_id("Control:ltiobject:ssProperties6", format!("The \"{name}\" matrix must be a numeric array without Inf or NaN."))
}

/// A function that gives values and that was called with several models.
pub(super) fn one_model<T>(command: &str) -> R<T> {
    rt_id("Control:analysis:RequiresSingleModelWithOutputArgs", format!("The \"{command}\" command operates on a single model when used with output arguments."))
}
