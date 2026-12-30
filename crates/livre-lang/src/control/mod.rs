//! Control System Toolbox. Each area has its own module. Functions are in a `NAMES` list with a
//! `call` dispatcher, and `call` here routes a name to its module. Methods of the model classes are in
//! a `METHODS` list with a `method` dispatcher, which `class::call` runs. `model`, `display`,
//! `metadata` and `plots` only serve the others, and `channels` also serves the subscripts and
//! brackets of the language.
//!
//! The definitions follow the function reference at mathworks.com/help/control (R2023b).

pub mod access;
pub mod analysis;
pub mod channels;
pub mod class;
pub mod construct;
pub mod convert;
pub mod descriptor;
pub mod display;
pub mod errors;
pub mod freqresp;
pub mod interconnect;
pub mod margins;
pub mod metadata;
pub mod model;
pub mod plots;
pub mod realization;
pub mod ss_interconnect;
pub mod ss_responses;
pub mod ss_zeros;
pub mod statespace;
pub mod timeresp;
pub mod transmission;
pub mod zpk_interconnect;

use crate::builtins::Ret;
use crate::error::rt;
use crate::interp::Interpreter;
use crate::value::*;

/// The outputs in the cell that `class::call` gives.
fn unpacked(r: Option<Vec<Value>>) -> Option<Vec<Value>> {
    match r?.into_iter().next()? {
        Value::Cell(c) => Some(c.data),
        v => Some(vec![v]),
    }
}

/// The function in `name`, if one of the control modules provides it.
pub fn call(it: &mut Interpreter, name: &str, a: &[Value], nargout: usize) -> Ret {
    if analysis::NAMES.contains(&name) {
        return analysis::call(it, name, a, nargout);
    }
    if realization::NAMES.contains(&name) {
        return realization::call(it, name, a, nargout);
    }
    if timeresp::NAMES.contains(&name) {
        return timeresp::call(it, name, a, nargout);
    }
    if margins::NAMES.contains(&name) {
        return margins::call(it, name, a, nargout);
    }
    if construct::NAMES.contains(&name) || class::NAMES.contains(&name) {
        let result = if class::NAMES.contains(&name) { class::call(it, name, a, nargout) } else { construct::call(it, name, a, nargout) };
        it.show_model_warnings();
        return result;
    }
    let is_model = |v: &Value| matches!(v, Value::Object(o) if class::is_model(o));
    match a.first() {
        Some(v) if name == "abs" && is_model(v) => errors::not_numeric(),
        Some(Value::Num(_)) if name == "dcgain" && a.len() == 1 => rt("Wrong number of input arguments."),
        // The poles of a matrix, whose second argument is a sample time.
        Some(Value::Num(m)) if name == "damp" && m.kind != crate::value::Kind::Char => {
            let ts = a.get(1).cloned().unwrap_or(Value::num(0.0));
            let empty = Value::empty();
            let Some(model) = construct::call(it, "ss", &[a[0].clone(), empty.clone(), empty.clone(), empty, ts], 1)? else { return Ok(None) };
            class::call(it, "matlivre_lti_method", &[Value::chars("damp"), Value::num(nargout as f64), model[0].clone()], 1).map(unpacked)
        }
        // MATLAB counts the arguments of these before it looks at them.
        Some(Value::Num(_)) if matches!(name, "series" | "parallel" | "feedback") && !a.iter().any(is_model) => errors::too_few_inputs(),
        // The methods of a model, called without one.
        Some(v) if !is_model(v) && class::is_method(name) && !crate::builtins::exists(name) => rt(format!("Undefined function '{name}' for input arguments of type '{}'.", v.class_name())),
        _ => Ok(None),
    }
}
