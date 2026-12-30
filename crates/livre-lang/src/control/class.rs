//! The `tf`, `zpk` and `ss` classes: their definitions, their methods, and the conversion between
//! objects and the models of `model`.

use super::convert::{tf_of, zpk_of};
use super::errors;
use super::model::{Model, Poly, Ss, Tf, Variable, Zpk};
use crate::builtins::{one, Ret};
use crate::class::{ClassDef, Object};
use crate::cplx::C;
use crate::error::{rt, rt_id, LangError};
use crate::interp::{Interpreter, OutputKind};
use crate::signal::poly::col_value;
use crate::value::*;
use std::cell::RefCell;
use std::rc::Rc;

type R<T> = Result<T, LangError>;

pub const NAMES: &[&str] = &["matlivre_lti_method"];

const TF_PROPS: &[&str] = &["Numerator", "Denominator", "Variable", "Ts"];
const ZPK_PROPS: &[&str] = &["Z", "P", "K", "Variable", "Ts"];
const SS_PROPS: &[&str] = &["A", "B", "C", "D", "E", "Ts"];
/// The methods implemented here; `all_methods` has those of the other modules too.
const METHODS: &[&str] = &["tfdata", "zpkdata", "disp", "exp", "sum", "sqrt", "real", "imag", "not", "and", "or", "rdivide", "ldivide", "power"];
/// The classes `isa` also accepts for a model.
const ANCESTORS: &[&str] = &["numlti", "lti", "DynamicSystem", "InputOutputModel"];

fn all_methods() -> impl Iterator<Item = &'static &'static str> {
    use super::{access, analysis, channels, freqresp, interconnect, statespace, timeresp};
    [METHODS, access::METHODS, analysis::METHODS, channels::METHODS, freqresp::METHODS, interconnect::METHODS, statespace::METHODS, timeresp::METHODS].into_iter().flatten()
}

/// Whether the classes have a method with this name.
pub(crate) fn is_method(name: &str) -> bool {
    all_methods().any(|m| *m == name)
}

fn tf_class() -> Rc<ClassDef> {
    thread_local! {
        static DEF: Rc<ClassDef> = build_class("tf");
    }
    DEF.with(|d| d.clone())
}

fn zpk_class() -> Rc<ClassDef> {
    thread_local! {
        static DEF: Rc<ClassDef> = build_class("zpk");
    }
    DEF.with(|d| d.clone())
}

fn ss_class() -> Rc<ClassDef> {
    thread_local! {
        static DEF: Rc<ClassDef> = build_class("ss");
    }
    DEF.with(|d| d.clone())
}

/// The properties of a class that an object always holds. The others are in `metadata`.
pub(crate) fn props(class: &str) -> &'static [&'static str] {
    match class {
        "zpk" => ZPK_PROPS,
        "ss" => SS_PROPS,
        _ => TF_PROPS,
    }
}

fn build_class(class: &str) -> Rc<ClassDef> {
    let mut src = format!("classdef {class}\n  properties\n");
    for p in props(class) {
        src += &format!("    {p}\n");
    }
    src += "  end\n  methods\n";
    for m in all_methods() {
        src += &format!("    function varargout = {m}(obj, varargin)\n      varargout = matlivre_lti_method('{m}', nargout, obj, varargin{{:}});\n    end\n");
    }
    src += "  end\nend\n";
    let ast = crate::class::parse_classdef(&src).expect("built-in class source parses");
    let mut def = ClassDef::build(ast, &[]);
    def.ancestors.extend(ANCESTORS.iter().map(|a| a.to_string()));
    Rc::new(def)
}

/// Whether the object is a `tf` of this toolbox (not a user's own class of that name).
pub fn is_tf(o: &Object) -> bool {
    o.class.name == "tf" && o.class.is_a("lti")
}

/// Whether the object is a `zpk` of this toolbox.
pub fn is_zpk(o: &Object) -> bool {
    o.class.name == "zpk" && o.class.is_a("lti")
}

/// Whether the object is an `ss` of this toolbox.
pub fn is_ss(o: &Object) -> bool {
    o.class.name == "ss" && o.class.is_a("lti")
}

/// Whether the object is a model of this toolbox.
pub fn is_model(o: &Object) -> bool {
    is_tf(o) || is_zpk(o) || is_ss(o)
}

// ---- object <-> model ----------------------------------------------------------------------

pub(crate) fn to_value(m: &Tf) -> Value {
    let props = vec![cell_of(m, &m.num), cell_of(m, &m.den), Value::chars(m.variable.text()), Value::num(m.ts)];
    Value::Object(Object { class: tf_class(), props: Rc::new(RefCell::new(props)) })
}

pub(crate) fn from_object(o: &Object) -> R<Tf> {
    let get = |p: &str| o.get(p).unwrap_or_else(Value::empty);
    let (ny, nu, num) = channels(&get("Numerator"))?;
    let (_, _, den) = channels(&get("Denominator"))?;
    let ts = get("Ts").scalar()?;
    let variable = Variable::parse(&get("Variable").text()?).unwrap_or(Variable::default_for(ts));
    Ok(Tf { ny, nu, num, den, variable, ts })
}

pub(crate) fn zpk_value(m: &Zpk) -> Value {
    let props = vec![roots_cell(m, &m.z), roots_cell(m, &m.p), gains(m), Value::chars(m.variable.text()), Value::num(m.ts)];
    Value::Object(Object { class: zpk_class(), props: Rc::new(RefCell::new(props)) })
}

fn zpk_from_object(o: &Object) -> R<Zpk> {
    let get = |p: &str| o.get(p).unwrap_or_else(Value::empty);
    let ts = get("Ts").scalar()?;
    let variable = Variable::parse(&get("Variable").text()?).unwrap_or(Variable::default_for(ts));
    super::construct::from_roots(&get("Z"), &get("P"), &get("K"), variable, ts)
}

pub(crate) fn ss_value(m: &Ss) -> Value {
    let e = m.e.clone().map_or_else(Value::empty, Value::Num);
    let props = [&m.a, &m.b, &m.c, &m.d].into_iter().map(|m| Value::Num(m.clone())).chain([e, Value::num(m.ts)]).collect();
    Value::Object(Object { class: ss_class(), props: Rc::new(RefCell::new(props)) })
}

fn ss_from_object(o: &Object) -> R<Ss> {
    let get = |p: &str| o.get(p).unwrap_or_else(Value::empty);
    super::construct::from_matrices(&get("A"), &get("B"), &get("C"), &get("D"), get("Ts").scalar()?)?.with_e(&get("E"))
}

pub(crate) fn model_value(m: &Model) -> Value {
    match m {
        Model::Tf(m) => to_value(m),
        Model::Zpk(m) => zpk_value(m),
        Model::Ss(m) => ss_value(m),
    }
}

/// The model in an object for which `is_model` holds.
pub(crate) fn model_from(o: &Object) -> R<Model> {
    Ok(match o.class.name.as_str() {
        "zpk" => Model::Zpk(zpk_from_object(o)?),
        "ss" => Model::Ss(ss_from_object(o)?),
        _ => Model::Tf(from_object(o)?),
    })
}

/// The zeros or the poles of every channel, as an ny-by-nu cell array of column vectors.
pub(crate) fn roots_cell(m: &Zpk, roots: &[Vec<C>]) -> Value {
    Value::Cell(CellArray::new(m.ny, m.nu, roots.iter().map(|r| col_value(r)).collect()))
}

/// The ny-by-nu matrix of the gains.
pub(crate) fn gains(m: &Zpk) -> Value {
    matrix_of(m.ny, m.nu, &m.k)
}

pub(crate) fn matrix_of(rows: usize, cols: usize, v: &[C]) -> Value {
    Value::Num(Matrix::complex(vec![rows, cols], v.iter().map(|c| c.re).collect(), v.iter().map(|c| c.im).collect()))
}

/// The coefficients of every channel, as an ny-by-nu cell array of row vectors.
pub(crate) fn cell_of(m: &Tf, polys: &[Poly]) -> Value {
    Value::Cell(CellArray::new(m.ny, m.nu, polys.iter().map(row_of).collect()))
}

fn row_of(p: &Poly) -> Value {
    Value::Num(Matrix::complex(vec![1, p.len()], p.iter().map(|c| c.re).collect(), p.iter().map(|c| c.im).collect()))
}

/// The size and the coefficients in a cell array of row vectors, or in one row vector.
pub(crate) fn channels(v: &Value) -> R<(usize, usize, Vec<Poly>)> {
    match v {
        Value::Cell(c) if c.dims.len() == 2 => Ok((c.rows(), c.cols(), c.data.iter().map(poly_of).collect::<Result<_, _>>()?)),
        Value::Cell(_) => rt("Arrays of models are not supported yet."),
        v => Ok((1, 1, vec![poly_of(v)?])),
    }
}

fn poly_of(v: &Value) -> R<Poly> {
    match v {
        Value::Num(m) if m.kind != Kind::Char && m.is_2d() && m.rows() == 1 && !m.is_empty() => Ok(entries(m)),
        _ => rt_id(
            "Control:ltiobject:tfProperties1",
            "The values of the \"Numerator\" and \"Denominator\" properties must be row vectors or cell arrays of row vectors, where each vector is nonempty and contains numeric data.",
        ),
    }
}

pub(crate) fn entries(m: &Matrix) -> Vec<C> {
    (0..m.numel()).map(|i| C::new(m.data[i], m.im_at(i))).collect()
}

// ---- methods -------------------------------------------------------------------------------

/// `matlivre_lti_method(method, nargout, obj, args...)`: the class methods take their outputs from a cell.
pub fn call(it: &mut Interpreter, _name: &str, a: &[Value], _nargout: usize) -> Ret {
    use super::{access, analysis, channels, freqresp, interconnect, metadata, statespace, timeresp};
    let [which, wanted, args @ ..] = a else {
        return rt("Not enough input arguments.");
    };
    let (which, wanted) = (which.text()?, wanted.as_usize()?);
    if METHODS.contains(&which.as_str()) {
        no_operation(&which)?;
    }
    // In these the model is not always the first argument, or not the only one.
    if interconnect::METHODS.contains(&which.as_str()) {
        check_operands(&which, args)?;
        metadata::common_unit(&args[..args.len().min(2)])?;
        let result = interconnect::method(it, &which, args)?;
        return one(Value::Cell(CellArray::row(result.into_iter().map(|v| metadata::combined(&which, args, v)).collect::<R<_>>()?)));
    }
    if channels::METHODS.contains(&which.as_str()) {
        return one(Value::Cell(CellArray::row(channels::method(args)?)));
    }
    if timeresp::METHODS.contains(&which.as_str()) {
        return one(Value::Cell(CellArray::row(timeresp::method(it, &which, args, wanted)?)));
    }
    if freqresp::METHODS.contains(&which.as_str()) {
        return one(Value::Cell(CellArray::row(freqresp::method(it, &which, args, wanted)?)));
    }
    let [Value::Object(o), rest @ ..] = args else {
        return if which == "evalfr" { errors::not_numeric() } else { rt("The first argument must be a model.") };
    };
    let m = model_from(o)?;
    let rest = without_array_index(&which, rest)?;
    let outputs = match which.as_str() {
        "tfdata" => tfdata(&tf_of(m)?, rest)?,
        "zpkdata" => zpkdata(&zpk_of(m)?, rest)?,
        "disp" => {
            it.emit(OutputKind::Text(super::display::body(o, &m) + "\n"));
            Vec::new()
        }
        "ss2ss" => statespace::method("ss2ss", m, rest)?.into_iter().map(|v| metadata::with_new_states(o, v)).collect(),
        other if statespace::METHODS.contains(&other) => statespace::method(other, m, rest)?,
        other if analysis::METHODS.contains(&other) => analysis::method(it, other, &m, rest, wanted)?,
        other => access::method(it, other, o, &m, rest, wanted)?,
    };
    one(Value::Cell(CellArray::row(outputs)))
}

/// The functions of numbers that have no meaning for a model.
fn no_operation(which: &str) -> R<()> {
    match which {
        "tfdata" | "zpkdata" | "disp" => Ok(()),
        "exp" => rt_id("Control:transformation:exp2", "The input argument of the \"exp\" command must be a transfer function of the form -M*s."),
        "sum" => rt_id("MATLAB:sum:wrongInput", "Invalid data type. First argument must be numeric or logical."),
        "sqrt" => rt_id("MATLAB:math:mustBeFloat", "Invalid data type. Argument must be double or single."),
        _ => errors::not_numeric(),
    }
}

/// Refuses the powers and the divisions that no class of models has.
fn check_operands(which: &str, a: &[Value]) -> R<()> {
    let size = |v: &Value| if let Value::Object(o) = v { super::channels::size(o) } else { v.dims() };
    match (which, a) {
        ("mpower", [base, _]) if !matches!(base, Value::Object(_)) => {
            rt_id("MATLAB:UndefinedFunction", format!("Undefined function 'iosize' for input arguments of type '{}'.", base.class_name()))
        }
        ("mpower", [_, Value::Num(k)]) if k.kind == Kind::Char => errors::wrong_exponent(),
        ("mrdivide", [_, by @ (Value::Object(_) | Value::Num(_))]) if size(by)[0] != size(by)[1] => {
            rt_id("Control:combination:divide2", "In \"SYS1/SYS2\", the model SYS2 must have the same number of inputs as outputs.")
        }
        _ => Ok(()),
    }
}

/// The arguments without those that only choose a model of an array, where a single model is an
/// array of one.
fn without_array_index<'a>(which: &str, rest: &'a [Value]) -> R<&'a [Value]> {
    match which {
        "pole" => as_vectors(rest).map(|_| &rest[..0]),
        // MATLAB ignores the second argument.
        "damp" if rest.len() == 1 => Ok(&[]),
        _ => Ok(rest),
    }
}

/// `[num,den,Ts] = tfdata(G)`; with `'v'`, a model of one channel gives row vectors instead of
/// cell arrays.
fn tfdata(m: &Tf, options: &[Value]) -> R<Vec<Value>> {
    if as_vectors(options)? && m.num.len() == 1 {
        return Ok(vec![row_of(&m.num[0]), row_of(&m.den[0]), Value::num(m.ts)]);
    }
    Ok(vec![cell_of(m, &m.num), cell_of(m, &m.den), Value::num(m.ts)])
}

/// `[z,p,k,Ts] = zpkdata(G)`; with `'v'`, a model of one channel gives column vectors instead of
/// cell arrays.
fn zpkdata(m: &Zpk, options: &[Value]) -> R<Vec<Value>> {
    if as_vectors(options)? && m.k.len() == 1 {
        return Ok(vec![col_value(&m.z[0]), col_value(&m.p[0]), gains(m), Value::num(m.ts)]);
    }
    Ok(vec![roots_cell(m, &m.z), roots_cell(m, &m.p), gains(m), Value::num(m.ts)])
}

/// Whether the option 'v' is given. The others choose a model of an array, and a single model is the
/// first one of an array of one.
fn as_vectors(options: &[Value]) -> R<bool> {
    let is_v = |v: &Value| v.is_text() && v.text().is_ok_and(|t| t.eq_ignore_ascii_case("v"));
    if options.iter().any(|v| !is_v(v) && !matches!(v, Value::Num(k) if k.is_scalar() && k.data[0] == 1.0)) {
        return errors::beyond_array();
    }
    Ok(options.iter().any(is_v))
}
