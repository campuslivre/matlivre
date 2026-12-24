//! What solving, simulating and estimating DSGE models with Dynare needs from the language and
//! the libraries. Found by running Dynare 6.0 and 7.1 in MatLivre and comparing its results with the
//! same runs in Octave 8.4 and in MATLAB R2021b (Dynare 7.2). The expected values were checked in
//! that MATLAB, but for its blank lines between numbers and the files that `print` writes.

use livre_lang::{Interpreter, OutputKind};
use std::path::PathBuf;

/// A fresh folder with `files` (relative paths; `{DIR}` in their text becomes the folder).
fn folder(tag: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("matlivre-dynare-models-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (name, text) in files {
        let p = dir.join(name);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text.replace("{DIR}", &dir.display().to_string())).unwrap();
    }
    dir
}

fn outputs(it: &mut Interpreter) -> String {
    it.take_outputs()
        .into_iter()
        .filter_map(|o| match o.kind {
            OutputKind::Value { text, .. } => Some(format!("{text}\n")),
            OutputKind::Text(t) => Some(t),
            OutputKind::Error(e) => Some(format!("Error: {e}\n")),
            _ => None,
        })
        .collect()
}

/// Runs `src` with the folder of `files` on the search path (never `cd`: the current folder is
/// shared by the tests running in parallel) and returns the command window text.
fn run(tag: &str, files: &[(&str, &str)], src: &str) -> String {
    let dir = folder(tag, files);
    let mut it = Interpreter::new();
    it.set_search_path(vec![dir.clone()]);
    let _ = it.run_source(&src.replace("{DIR}", &dir.display().to_string()));
    let _ = std::fs::remove_dir_all(&dir);
    outputs(&mut it)
}

// ---- linear algebra ----------------------------------------------------------------------

#[test]
fn ordqz_keeps_the_pencil_with_complex_pairs() {
    // Reordering a 2-by-2 block used to drop T's subdiagonal before restoring its triangular
    // form: Q*A*Z = S still held, Q*B*Z = T did not, and the eigenvalues changed.
    let src = "rng(3); worst = 0; wrong = 0; pairs = 0;\n\
        for k = 1:60\n\
          n = 3 + mod(k, 7); A = randn(n); B = randn(n);\n\
          [S, T, Q, Z] = qz(A, B, 'real'); e = ordeig(S, T); stable = abs(e) < 1;\n\
          pairs = pairs + any(imag(e) ~= 0);\n\
          [S, T, Q, Z] = ordqz(S, T, Q, Z, stable); f = ordeig(S, T); m = sum(stable);\n\
          worst = max([worst, norm(Q*A*Z - S), norm(Q*B*Z - T), norm(Q*Q' - eye(n)), norm(Z*Z' - eye(n)), norm(tril(T, -1))]);\n\
          wrong = wrong + ~(all(abs(f(1:m)) < 1) && all(abs(f(m+1:end)) >= 1));\n\
        end\n\
        disp([worst < 1e-10, wrong, pairs > 30])";
    assert_eq!(run("ordqz", &[], src), "     1     0     1\n");
}

#[test]
fn ordqz_solves_a_new_keynesian_model() {
    // Two jump variables (output gap, inflation) and an exogenous state (rho = 0.5) under a
    // Taylor rule: the unstable roots are a complex pair, and the stable one must stay 0.5.
    let src = "s = 1.5; b = 0.99; k = 0.15; pp = 1.5; py = 0.125; rho = 0.5;\n\
        E = [1 0 0; 1 1/s 0; 0 b 0]; E(1, :) = [0 0 1]; E(2, 3) = 0;\n\
        F = [0 0 rho; 1+py/s pp/s -1/s; -k 1 0];\n\
        [S, T, Q, Z] = qz(F, E, 'real'); e = ordeig(S, T);\n\
        [S, T, Q, Z] = ordqz(S, T, Q, Z, abs(e) < 1); f = ordeig(S, T);\n\
        fprintf('%d %.10f %d %d\\n', any(imag(e) ~= 0), f(1), norm(Q*E*Z - T) < 1e-12, max(abs(sort(abs(e)) - sort(abs(f)))) < 1e-12);\n\
        P = Z(1:2, 1)/Z(3, 1); A = [1+py/s-rho, (pp-rho)/s; -k, 1-b*rho];\n\
        disp(norm(P - A\\[1/s; 0]) < 1e-12)";
    assert_eq!(run("nkmodel", &[], src), "1 0.5000000000 1 1\n   1\n");
}

// ---- functions and workspaces ------------------------------------------------------------

#[test]
fn persistent_variables_belong_to_their_function() {
    // They used to be global variables: two functions with a persistent `n` shared it.
    let counter = |name: &str, start: &str| format!("function r = {name}()\npersistent n\nif isempty(n), n = {start}; end\nn = n + 1; r = n;\nend\n");
    let files = [("one.m", counter("one", "0")), ("two.m", counter("two", "100"))];
    let files: Vec<(&str, &str)> = files.iter().map(|(n, t)| (*n, t.as_str())).collect();
    let src = "global n, n = 7;\ndisp([one() one() two() two() one() n])\n\
        addpath('{DIR}/x'); disp(one())\nclear one; disp([one() two()])\nclear functions; disp([one() two()])\ndisp([mine() mine()])\n\
        function r = mine()\npersistent n\nif isempty(n), n = 50; end\nn = n + 1; r = n;\nend";
    assert_eq!(run("persistent", &files, src), "     1     2   101   102     3     7\n     4\n     1   103\n     1   101\n    51    52\n");
}

#[test]
fn clear_leaves_the_value_of_a_global_variable() {
    let src = "global g h\ng = 5; h = 6; clear g\ntry, disp(g), catch, disp('not here'), end\nshow()\nglobal g\ndisp(g)\n\
        clear\ntry, disp(g), catch, disp('not here'), end\nshow()\nclear global g\nglobal g h\ndisp([isempty(g) h])\n\
        clear all\nglobal h\ndisp(isempty(h))\nh = 1; clearvars -global\nglobal h\ndisp(isempty(h))\n\
        function show()\nglobal g\ndisp(g + 0.5)\nend";
    assert_eq!(run("clearglobal", &[], src), "not here\n    5.5000\n     5\nnot here\n    5.5000\n     1     6\n   1\n   1\n");
}

#[test]
fn clear_with_a_pattern_takes_global_variables_too() {
    let src = "global g1 g2 k\ng1 = 1; g2 = 2; k = 3; clear g*\ndisp([exist('g1') exist('g2') exist('k')])\nglobal g1 g2\ndisp([g1 g2])\n\
        clear -regexp ^k$\ndisp(exist('k'))\nglobal k\ndisp(k)";
    assert_eq!(run("clearpattern", &[], src), "     0     0     1\n     1     2\n     0\n     3\n");
}

#[test]
fn local_functions_are_seen_by_their_file_only() {
    // After `outer` ran, `helper` meant its local function everywhere.
    let files = [
        ("outer.m", "function [r, h, g] = outer(x)\nr = helper(x); h = @helper; g = @(z) helper(z) + 0.5;\nend\nfunction y = helper(x)\ny = x + 5000;\nend\n"),
        ("helper.m", "function y = helper(x)\ny = x + 1;\nend\n"),
        ("other.m", "function r = other(f)\nr = [f(1) helper(1)];\nend\nfunction y = helper(x)\ny = -x;\nend\n"),
    ];
    let src = "[r, h, g] = outer(1); fprintf('%g ', r, helper(1), h(1), g(1), other(h), other(g))\ndisp(func2str(h)), s = functions(h); disp(s.type)";
    assert_eq!(run("locals", &files, src), "5001 2 5001 5001.5 5001 -1 5001.5 -1 helper\nscopedfunction\n");
}

#[test]
fn a_script_file_may_have_local_functions() {
    // Called by its name, the file used to run as if it were its first local function: no
    // statement of the script ran, and `ans` got that function's value.
    let files = [
        ("work.m", "k = helper(1); h = @helper; disp(k)\nfunction y = helper(x)\ny = x + 100;\nend\n"),
        ("helper.m", "function y = helper(x)\ny = x + 1;\nend\n"),
        ("caller.m", "function r = caller()\nwork\nr = [k helper(1) h(1)];\nend\n"),
        ("usesmine.m", "function r = usesmine(f)\nr = [helper(1) f(1)];\nend\n"),
    ];
    let src = "work, disp([k helper(1) h(1)]), clear k, run('{DIR}/work.m'), disp(k), disp(caller())";
    assert_eq!(run("scriptlocals", &files, src), "   101\n   101     2   101\n   101\n   101\n   101\n   101     2   101\n");
    // The functions of the main script are not seen by the files it calls either.
    let src = "disp([helper(1) usesmine(@helper)])\nfunction y = helper(x)\ny = -x;\nend";
    assert_eq!(run("mainlocals", &files, src), "    -1     2    -1\n");
    let src = "try, work(1), catch e, disp(e.identifier), disp(strrep(e.message, '{DIR}', '')), end";
    let expected = "MATLAB:scriptNotAFunction\nExecution of script work as a function is not supported:\n/work.m\n";
    assert_eq!(run("scriptargs", &files, src).replace('\\', "/"), expected);
}

#[test]
fn end_inside_parentheses_and_text_after_a_command() {
    let src = "x = 1:5; disp(x(1:(end-1))), disp(x((end))), x(2:(end-1)) = 0; disp(x)\ndisp 'two words'\ndisp 'it''s'\ndisp \"q\"\nformat 'short'";
    assert_eq!(run("parens", &[], src), "     1     2     3     4\n     5\n     1     0     0     0     5\ntwo words\nit's\n\"q\"\n");
}

#[test]
fn a_number_after_a_function_name_is_a_command_argument() {
    // dseries runs `from 1950Q2 to 2049Q4 do y(t) = ...`.
    let files = [("lib/words.m", "function words(varargin)\nfprintf('[%s]', varargin{:}); fprintf('\\n')\nend\n")];
    assert_eq!(run("command", &files, "addpath('{DIR}/lib')\nwords 1950Q2 to 2049Q4 do y(t) = y(t-1)\n"), "[1950Q2][to][2049Q4][do][y(t)][=][y(t-1)]\n");
}
