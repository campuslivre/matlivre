//! Nested functions: which variables they share with the functions around them, and the
//! workspaces that hold those variables while the program runs.
//!
//! A variable that a nested function and a function around it both use is one variable, that of
//! the outermost function using it. A nested function's own inputs and outputs are always its
//! own. The names are resolved when the file is parsed ([`resolve_nested`]).
//!
//! At run time each call of such a function has a [`Scope`]. The shared variables live in the
//! frame of the function that is running: a call of a nested function takes them from the frame
//! that has them, or from the scope once that function has returned (a handle to a nested
//! function keeps it), and puts them back when it returns.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::ast::*;
use crate::value::Value;

/// The workspace of one call of a function that shares variables with others.
#[derive(Debug)]
pub struct Scope {
    pub func: Rc<Function>,
    /// The scope of the call that this function is nested in.
    pub outer: Option<Rc<Scope>>,
    /// The shared variables, once the call has returned.
    pub vars: RefCell<HashMap<String, Value>>,
}

impl Scope {
    pub fn new(func: Rc<Function>, outer: Option<Rc<Scope>>) -> Rc<Scope> {
        Rc::new(Scope { func, outer, vars: RefCell::default() })
    }

    /// The scope `levels` out from this one.
    pub fn out(self: &Rc<Scope>, levels: usize) -> Option<&Rc<Scope>> {
        (0..levels).try_fold(self, |s, _| s.outer.as_ref())
    }

    /// The nested function that a call of `name` reaches from this scope's code, and the scope
    /// it is nested in: a function nested here, or in a function around.
    pub fn find(self: &Rc<Scope>, name: &str) -> Option<(Rc<Function>, Rc<Scope>)> {
        let mut at = Some(self);
        while let Some(s) = at {
            if let Some(f) = s.func.nested.iter().find(|f| f.name == name) {
                return Some((f.clone(), s.clone()));
            }
            at = s.outer.as_ref();
        }
        None
    }
}

/// The variables of a function that functions nested in it (at any depth) use.
pub fn lent_names(f: &Function) -> HashSet<&str> {
    fn walk<'a>(f: &'a Function, depth: usize, out: &mut HashSet<&'a str>) {
        for g in &f.nested {
            out.extend(g.outer_vars.iter().filter(|(_, levels)| *levels == depth).map(|(n, _)| n.as_str()));
            walk(g, depth + 1, out);
        }
    }
    let mut out = HashSet::new();
    walk(f, 1, &mut out);
    out
}

/// Fills in `outer_vars` for the functions nested in `f`.
pub fn resolve_nested(f: &mut Function) {
    if !f.nested.is_empty() {
        resolve(f, &mut Vec::new());
    }
}

/// `around` holds the names that each function around `f` uses, outermost first.
fn resolve(f: &mut Function, around: &mut Vec<HashSet<String>>) {
    let own: HashSet<&String> = f.params.iter().chain(&f.outputs).collect();
    let mut names = Names::default();
    names.block(&f.body);
    f.args.iter().for_each(|d| d.validators.iter().chain(&d.default).for_each(|e| names.expr(e)));
    let depth = around.len();
    let outer = |n: &String| if own.contains(n) { None } else { around.iter().rposition(|used| used.contains(n)).map(|k| depth - k) };
    let mut outer_vars: Vec<(String, usize)> = names.used.iter().filter_map(|n| outer(n).map(|k| (n.clone(), k))).collect();
    outer_vars.sort_unstable();
    // To the functions nested in it, a variable shared with a function around belongs there.
    let mut mine: HashSet<String> = names.used.iter().filter(|n| outer(n).is_none()).cloned().collect();
    mine.extend(own.into_iter().cloned());
    f.outer_vars = outer_vars;
    around.push(mine);
    for g in &mut f.nested {
        resolve(Rc::get_mut(g).expect("just parsed, so not shared yet"), around);
    }
    around.pop();
}

/// The names of the variables (and functions) that code uses.
#[derive(Default)]
struct Names {
    used: HashSet<String>,
    /// The parameters of the anonymous functions around the expression.
    params: Vec<String>,
}

impl Names {
    fn add(&mut self, n: &str) {
        // `nargin` and `nargout` are about the function that asks.
        if !self.params.iter().any(|p| p == n) && !matches!(n, "nargin" | "nargout") {
            self.used.insert(n.to_string());
        }
    }

    fn block(&mut self, stmts: &[Stmt]) {
        for s in stmts {
            match &s.kind {
                StmtKind::Expr { expr, .. } => self.expr(expr),
                StmtKind::Assign { lhs, rhs, .. } => {
                    for l in lhs {
                        let LValue::Target { name, chain } = l else { continue };
                        self.add(name);
                        for a in chain {
                            match a {
                                Accessor::Paren(x) | Accessor::Brace(x) => x.iter().for_each(|e| self.expr(e)),
                                Accessor::DynField(e) => self.expr(e),
                                Accessor::Field(_) => {}
                            }
                        }
                    }
                    self.expr(rhs);
                }
                StmtKind::If { clauses, otherwise } => {
                    for (c, b) in clauses {
                        self.expr(c);
                        self.block(b);
                    }
                    otherwise.iter().for_each(|b| self.block(b));
                }
                StmtKind::For { var, iter, body } => {
                    self.add(var);
                    self.expr(iter);
                    self.block(body);
                }
                StmtKind::While { cond, body } => {
                    self.expr(cond);
                    self.block(body);
                }
                StmtKind::Switch { subject, cases, otherwise } => {
                    self.expr(subject);
                    for (c, b) in cases {
                        self.expr(c);
                        self.block(b);
                    }
                    otherwise.iter().for_each(|b| self.block(b));
                }
                StmtKind::Try { body, catch_var, catch_body } => {
                    self.block(body);
                    catch_var.iter().for_each(|v| self.add(v));
                    self.block(catch_body);
                }
                StmtKind::Global(_) | StmtKind::Persistent(_) | StmtKind::Command { .. } | StmtKind::Break | StmtKind::Continue | StmtKind::Return => {}
            }
        }
    }

    fn expr(&mut self, e: &Expr) {
        match e {
            Expr::Ident(n) => self.add(n),
            Expr::SuperRef { name, .. } => self.add(name),
            Expr::Unary(_, a) | Expr::Field(a, _) | Expr::Paren(a) | Expr::Lit(a, _) => self.expr(a),
            Expr::Binary(_, a, b) | Expr::DynField(a, b) => {
                self.expr(a);
                self.expr(b);
            }
            Expr::Range(a, s, b) => {
                self.expr(a);
                s.iter().for_each(|s| self.expr(s));
                self.expr(b);
            }
            Expr::Index(b, args) | Expr::CellIndex(b, args) => {
                self.expr(b);
                args.iter().for_each(|a| self.expr(a));
            }
            Expr::Matrix(rows) | Expr::Cell(rows) => rows.iter().flatten().for_each(|x| self.expr(x)),
            Expr::AnonFn(f) => {
                let n = self.params.len();
                self.params.extend(f.params.iter().cloned());
                self.expr(&f.body);
                self.params.truncate(n);
            }
            Expr::Num(_) | Expr::Imag(_) | Expr::Chars(_) | Expr::Str(_) | Expr::Colon | Expr::End | Expr::Tilde | Expr::FuncHandle(_) => {}
        }
    }
}
