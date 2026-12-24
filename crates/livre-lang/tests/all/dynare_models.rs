//! What solving, simulating and estimating DSGE models with Dynare needs from the language and
//! the libraries. Found by running Dynare 6.0 and 7.1 in MatLivre and comparing its results with the
//! same runs in Octave 8.4 and in MATLAB R2021b (Dynare 7.2). The expected values were checked in
//! that MATLAB, but for its blank lines between numbers and the files that `print` writes.

use livre_lang::{ExportFormat, Interpreter, OutputKind};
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

#[test]
fn dmperm_block_triangular_form() {
    // A block-recursive model: {1,2} simultaneous, then 3, then {4,5}, with equations and
    // variables shuffled.
    let src = "B = [1 1 0 0 0; 1 1 0 0 0; 1 0 1 0 0; 0 0 1 1 1; 0 1 0 1 1];\n\
        A = B([4 1 5 3 2], [3 5 1 4 2]);\n\
        [p, q, r, s] = dmperm(A); C = A(p, q); ok = true;\n\
        for k = 1:numel(r)-1, ok = ok && ~any(any(C(r(k+1):end, s(k):s(k+1)-1))); end\n\
        disp(ok), disp(all(diag(C))), disp(sort(diff(r))), disp(isequal(r, s))\n\
        [p, q, r, s] = dmperm([1 1 0; 0 0 1]); disp(size(p)), disp(size(q)), disp(sum(dmperm([1 1; 0 0]) > 0))";
    assert_eq!(run("dmperm", &[], src), "   1\n   1\n     1     2     2\n   1\n     1     2\n     1     3\n     1\n");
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

// ---- classes -----------------------------------------------------------------------------

const HOLDER: &[(&str, &str)] = &[
    (
        "@holder/holder.m",
        "classdef holder\nproperties\ndata\nname\nend\nmethods\nfunction b = holder(d, n)\nb.data = d; b.name = n;\nend\nend\nend\n",
    ),
    (
        "@holder/subsref.m",
        "function v = subsref(b, s)\nswitch s(1).type\ncase '()'\nv = holder(b.data(s(1).subs{:}), b.name);\ncase '{}'\nv = ['item ' s(1).subs{1}];\nreturn\ncase '.'\nif strcmp(s(1).subs, 'twice'), v = twice(b); else, v = b.(s(1).subs); end\nend\nif numel(s) > 1, v = subsref(v, s(2:end)); end\nend\n",
    ),
    ("@holder/subsasgn.m", "function b = subsasgn(b, s, v)\nif strcmp(s(1).type, '{}'), b.name = [s(1).subs{1} '=' num2str(v)];\nelseif numel(s) > 1, b.name = s(1).subs;\nelse, b = builtin('subsasgn', b, s, v); end\nend\n"),
    ("@holder/end.m", "function n = end(b, k, m)\nn = numel(b.data);\nend\n"),
    ("@holder/horzcat.m", "function c = horzcat(a, b)\nc = holder([a.data b.data], [a.name b.name]);\nend\n"),
    ("@holder/vertcat.m", "function c = vertcat(a, b)\nc = holder([a.data; b.data], [a.name '/' b.name]);\nend\n"),
    ("@holder/colon.m", "function c = colon(a, b)\nc = sprintf('%s to %s', a.name, b.name);\nend\n"),
    ("@holder/isempty.m", "function r = isempty(b)\nr = isempty(b.data);\nend\n"),
    ("@holder/private/helper.m", "function r = helper(x)\nr = 2*x;\nend\n"),
    ("@holder/twice.m", "function c = twice(b)\nc = holder(helper(b.data), b.name);\nend\n"),
];

#[test]
fn class_folders_hold_methods_in_their_own_files() {
    // dseries and dates, which hold Dynare's data and results, are written this way.
    let src = "b = holder([1 2 3], 'b'); disp(isempty(b)), disp(isempty(holder([], 'e')))\n\
               c = twice(b); disp(c.data), d = b.twice; disp(d.data)";
    assert_eq!(run("classfolder", HOLDER, src), "   0\n   1\n     2     4     6\n     2     4     6\n");
}

#[test]
fn classes_overload_every_kind_of_indexing() {
    let src = "b = holder([10 20 30], 'b'); s.in = b;\n\
        x = b(2:end); disp(x.data), disp(b{'x'}), disp(b.data(2)), disp(s.in{'y'}), disp(s.in.data(end))\n\
        b{'k'} = 4; disp(b.name), b.data = [7 8]; disp(b.data)\n\
        b.word(2) = 'x'; disp(b.name)\n\
        s.in{'m'} = 1; disp(s.in.name)";
    assert_eq!(run("indexing", HOLDER, src), "    20    30\nitem x\n    20\nitem y\n    30\nk=4\n     7     8\nword\nm=1\n");
}

#[test]
fn classes_overload_concatenation_and_colon() {
    let src = "a = holder([1 2], 'a'); b = holder([3 4], 'b');\n\
        c = [a b]; disp(c.data), d = [a; b]; disp(d.name), disp(a:b)";
    assert_eq!(run("concat", HOLDER, src), "     1     2     3     4\na/b\na to b\n");
}

// ---- functions and the search path ---------------------------------------------------------

#[test]
fn private_folders_serve_only_the_functions_next_to_them() {
    let files = [
        ("lib/outer.m", "function r = outer(x)\nh = @inner;\nr = [inner(x) h(x) cellfun(@inner, {x})];\nend\n"),
        ("lib/private/inner.m", "function r = inner(x)\nr = deeper(x) + 1;\nend\n"),
        ("lib/private/deeper.m", "function r = deeper(x)\nr = 10*x;\nend\n"),
    ];
    let src = "addpath('{DIR}/lib'); disp(outer(2))\ntry, deeper(1), catch, disp('hidden'), end";
    assert_eq!(run("private", &files, src), "    21    21    21\nhidden\n");
}

#[test]
fn nested_functions_share_the_variables_of_the_functions_around_them() {
    let files = [
        ("nest.m", "function nest()\nx = 5; y = 7; k = 0;\nr = own(3); disp([r x y k])\nbump; bump; disp(k)\n\
            h = @addk; k = 100; disp([h(1) k])\ndisp(arrayfun(@(z) addk(z), 1:3)), disp(k)\nouter; disp([k x])\n\
            made = 0; make; disp(made)\ndisp(fact(5))\nfor j = 1:3, bump; end, disp(k)\n\
            \x20 function y = own(x)\n  x = x + 1; y = 2*x;\n  end\n\
            \x20 function bump\n  k = k + 1;\n  end\n\
            \x20 function s = addk(q)\n  k = k + 1; s = q + k;\n  end\n\
            \x20 function outer\n  m = 3; inner; disp(m)\n    function inner\n    m = 2*m; k = k + m; x = 99;\n    end\n  end\n\
            \x20 function make\n  made = 42;\n  end\n\
            \x20 function r = fact(n)\n  if n <= 1, r = 1; else, r = n*fact(n - 1); end\n  end\nend\n"),
        ("counter.m", "function [step, value] = counter(c)\nstep = @up; value = @() c;\n  function r = up()\n  c = c + 1; r = c;\n  end\nend\n"),
        ("fails.m", "function r = fails()\nn = 1;\ntry, bad, catch e, r = sprintf('%d %s', n, e.message); end\n  function bad\n  n = n + 1; error('stop');\n  end\nend\n"),
        ("noend.m", "function r = noend()\nr = twice(4);\n\nfunction r = twice(x)\nif x > 0\n  r = 2*x;\nend\n"),
    ];
    let src = "nest\n[a, v] = counter(0); b = counter(10); disp([a() a() b() a() v()]), disp(func2str(a))\ndisp(fails()), disp(noend())";
    assert_eq!(
        run("nested", &files, src),
        "     8     5     7     0\n     2\n   102   101\n   103   105   107\n   104\n     6\n   110    99\n    42\n   120\n   113\n\
         \x20    1     2    11     3     0\ncounter/up\n2 stop\n     8\n"
    );
}

#[test]
fn a_file_with_a_syntax_error_says_so() {
    // The column is that of the token that does not fit, or of the statement without its `end`.
    let files = [
        ("bad1.m", "function r = bad1(x)\nr = x +* 2;\nend\n"),
        ("bad2.m", "r = 1;\nr = (x + 2;\n"),
        ("bad3.m", "function r = bad3(x)\nif x\nr = 2;\n"),
    ];
    let src = "for n = {'bad1', 'bad2', 'bad3'}, try, feval(n{1}, 1), catch e, t = strsplit(e.message, newline); disp(t{1}), end, end";
    assert_eq!(run("syntax", &files, src), "File: bad1.m Line: 2 Column: 8\nFile: bad2.m Line: 2 Column: 11\nFile: bad3.m Line: 2 Column: 1\n");
}

#[test]
fn subscripts_of_overloaded_indexing_are_evaluated_once() {
    let files = [
        ("holder1.m", "classdef holder1\nproperties\nv = 7\nend\nmethods\nfunction varargout = subsref(o, S)\nvarargout{1} = builtin('subsref', o, S);\nend\nend\nend\n"),
        ("calls.m", "function k = calls(k)\nglobal count\ncount = count + 1;\nend\n"),
    ];
    let src = "global count, count = 0; c = {holder1, struct('q', 5)};\n\
        a = c{calls(1)}; disp(count), b = c{calls(1)}.v; disp([b count]), d = c{calls(2)}.q; disp([d count])";
    assert_eq!(run("once", &files, src), "     1\n     7     2\n     5     3\n");
}

#[test]
fn a_file_on_the_path_comes_before_the_builtin_of_its_name() {
    // Dynare's hessian(f, x, step, ...) is numerical; the Symbolic one took its calls.
    let files = [("lib/hessian.m", "function r = hessian(varargin)\nr = sprintf('mine %d', nargin);\nend\n")];
    let src = "addpath('{DIR}/lib'); disp(hessian(1, 2, 3)); h = @hessian; disp(h(1)); disp(feval('hessian', 1, 2))\n\
               rmpath('{DIR}/lib'); syms x; disp(char(hessian(x^2, x)))";
    assert_eq!(run("override", &files, src), "mine 3\nmine 1\nmine 2\n2\n");
}

#[test]
fn clear_reads_a_rewritten_function_again() {
    // Dynare writes the model's functions again at every run, then clears them.
    let src = "w = @(k) dlmwrite_text('{DIR}/+gen/value.m', k); w(1); rehash, a = gen.value();\n\
        w(2); clear gen.value; b = gen.value(); w(3); clear('+gen/value'); c = gen.value();\n\
        w(4); clear functions; d = gen.value(); disp([a b c d])";
    let files = [
        ("+gen/other.m", "function other()\nend\n"),
        ("dlmwrite_text.m", "function dlmwrite_text(f, k)\nh = fopen(f, 'w'); fprintf(h, 'function r = value()\\nr = %d;\\nend\\n', k); fclose(h);\nend\n"),
    ];
    assert_eq!(run("clear", &files, src), "     1     2     3     4\n");
}

#[test]
fn mfilename_dbstack_and_mexext() {
    let files = [
        ("lib/where.m", "function [a, b, c] = where()\na = mfilename; b = mfilename('fullpath'); c = local();\nend\nfunction c = local()\nc = mfilename;\nend\n"),
        ("lib/calls.m", "function r = calls()\nr = level();\nend\nfunction r = level()\ns = dbstack; r = {s.name};\nend\n"),
        ("lib/myscript.m", "scriptname = mfilename;\n"),
    ];
    let src = "addpath('{DIR}/lib'); [a, b, c] = where(); disp(a), disp(strcmp(b, fullfile('{DIR}/lib', 'where'))), disp(c)\n\
        myscript; disp(scriptname)\n\
        r = calls(); disp(r{1}), disp(r{2})\n\
        disp(any(strcmp(mexext, {'mexa64', 'mexw64', 'mexmaci64', 'mexmaca64'})))";
    assert_eq!(run("whoami", &files, src), "where\n   1\nwhere\nmyscript\nlevel\ncalls\n   1\n");
}

#[cfg(unix)]
#[test]
fn folder_commands_take_absolute_unix_paths() {
    let files = [("lib/found.m", "function found()\ndisp('found')\nend\n")];
    let src = "addpath {DIR}/lib\nfound\naddpath {DIR}/lib -end\ncd = 6; x = cd /2; disp(x)";
    assert_eq!(run("unixpath", &files, src), "found\n     3\n");
}

// ---- arrays and output -----------------------------------------------------------------------

#[test]
fn empty_operands() {
    let src = "nk = []; for j = 1:nk, disp('runs'), end, disp(size(1:nk)), disp(size(nk:3))\n\
        A = ones(3); A([], []) = eye(0); disp(size(A)), A(false(3)) = zeros(0); disp(size(A))\n\
        A(2, :) = []; disp(size(A))\n\
        c = [{}; {'a'}]; disp(size(c)), s.a = 1; t = [struct([]) s]; disp(size(t))\n\
        disp(size(find(0))), disp(size(find([]))), disp(size(zeros([], 3))), disp([1, zeros(0, 1)])";
    assert_eq!(
        run("empty", &[], src),
        "     1     0\n     1     0\n     3     3\n     3     3\n     2     3\n     1     1\n     1     1\n     0     0\n     0     0\n     0     3\n     1\n"
    );
}

#[test]
fn empty_arrays_of_any_size_add_nothing_to_a_concatenation() {
    let src = "s.a = 1; e = {zeros(0, 0), zeros(0, 1), zeros(1, 0), zeros(0, 3), zeros(2, 0)};\n\
        for k = 1:5, z = e{k}; disp([size([1 2 z]), size([z; 1 2]), size([{1, 2}; cell(size(z))]), size([repmat(s, size(z)), s])]), end\n\
        disp([1i zeros(0, 3)]), disp(class(['a', zeros(0, 3)])), try, [struct('b', {}), s]; catch, disp('other fields'), end\n\
        p = {zeros(0, 2), zeros(0, 3); zeros(0, 2), zeros(2, 0); zeros(0, 1), zeros(1, 0); zeros(0, 1), zeros(2, 0); zeros(2, 0), zeros(1, 0)};\n\
        for k = 1:5, a = p{k, 1}; b = p{k, 2}; c = cell(size(a)); d = cell(size(b)); fprintf('%dx%d %dx%d %dx%d %dx%d\\n', size([a, b]), size([a; b]), size([c, d]), size([c; d])), end";
    let rows = "     1     2     1     2     1     2     1     1\n".repeat(5);
    let expected = format!("{rows}   0.0000 + 1.0000i\nchar\nother fields\n0x5 0x3 0x5 0x3\n0x0 0x0 0x0 0x0\n0x0 0x0 0x0 0x0\n2x0 2x0 2x0 2x0\n2x0 3x0 2x0 3x0\n");
    assert_eq!(run("emptycat", &[], src), expected);
}

#[test]
fn an_empty_size_is_an_error() {
    // zeros([]) is not 0-by-0, but zeros([], 3) is 0-by-3.
    let src = "f = {@() zeros([]), @() cell([]), @() rand([]), @() zeros([3; 4]), @() repmat(1, [], 3)};\n\
        for k = 1:5, try, f{k}(), catch e, disp(e.identifier), end, end\n\
        disp([size(zeros([], 3)), size(ones(3, [])), size(zeros([], [])), size(zeros([], 3, 2))])\n\
        disp(mat2str(zeros(1, 0))), disp(mat2str(false(0, 3)))";
    let id = "MATLAB:NonIntegerInput\n".repeat(4);
    let expected = format!("{id}MATLAB:repmat:invalidReplications\n     0     3     3     0     0     0     0     3     2\nzeros(1,0)\nzeros(0,3)\n");
    assert_eq!(run("emptysize", &[], src), expected);
}

#[test]
fn star_field_widths() {
    let src = "fprintf('%*d|%-*s|%.*f|%*.*f\\n', 5, 42, 6, 'ab', 2, pi, 8, 3, pi)";
    assert_eq!(run("star", &[], src), "   42|ab    |3.14|   3.142\n");
}

#[test]
fn legacy_set_functions() {
    // Dynare's dates class sorts and compares periods with 'legacy': the indices are those of
    // the last occurrences, and only two columns give a column.
    let src = "r = [3 1 1 2 3]; [u, i, j] = unique(r, 'legacy'); disp(u), disp(i), disp(j)\n\
        [~, i] = unique(r', 'legacy'); disp(size(i))\n\
        [c, i] = setdiff(r', [3 1], 'legacy'); disp([c i]), disp(size(setdiff(r', [1; 9], 'legacy'))), disp(size(setdiff(r', 1, 'legacy')))\n\
        [c, i, j] = intersect(r, [3 5 3 1], 'legacy'); disp([c; i; j])\n\
        [c, i, j] = union(r, [3 5 3 1], 'legacy'); disp(c), disp(i), disp(j)\n\
        [~, k] = ismember([3 9], [3 1 3], 'legacy'); disp(k)";
    let expected = "     1     2     3\n     3     4     5\n     3     1     1     2     3\n     3     1\n     2     4\n     2     1\n     2     1\n\
        \u{20}    1     3\n     3     5\n     4     3\n     1     2     3     5\n     4\n     4     3     2\n     3     0\n";
    assert_eq!(run("legacy", &[], src), expected);
}

#[test]
fn legacy_set_functions_of_empty_arrays() {
    // The sizes of c and ia: for (e, x) and (x, e), with x a scalar, a row and a column.
    let src = "sz = @(v) sprintf('%dx%d', size(v)); E = {[], zeros(0, 1), zeros(1, 0), {}, cell(1, 0)};\n\
        for k = 1:5\n\
          e = E{k}; x = {1, [1 2], [1; 2]}; if iscell(e), x = {{'a'}, {'a', 'b'}, {'a'; 'b'}}; end\n\
          [u, i] = unique(e, 'legacy'); fprintf('unique %s/%s\\n', sz(u), sz(i));\n\
          for g = {@setdiff, @intersect, @union, @setxor}\n\
            for m = 1:3\n\
              [c, i] = g{1}(e, x{m}, 'legacy'); [d, j] = g{1}(x{m}, e, 'legacy'); fprintf('%s/%s %s/%s ', sz(c), sz(i), sz(d), sz(j));\n\
            end, fprintf('\\n');\n\
          end\n\
        end\n\
        for g = {@setdiff, @intersect, @union, @setxor}, [c, i] = g{1}([], [], 'legacy'); [d, j] = g{1}([], zeros(1, 0), 'legacy'); fprintf('%s/%s %s/%s ', sz(c), sz(i), sz(d), sz(j)); end\n\
        fprintf('\\n%s %s\\n', sz(setdiff(1, [1 2], 'legacy')), sz(union([1; 2], [3 4], 'legacy')));\n\
        t = {'setdiff', {'a'}, {'a'}; 'intersect', {'a'}, {'b'}; 'union', {'a'}, {'b'}; 'setxor', {'a'}, {'b'}; 'setdiff', {'a', 'b'}, {'b', 'a'}; 'setdiff', {'a', 'b'}, {'a'; 'b'}};\n\
        for k = 1:6, [c, i] = feval(t{k, :}, 'legacy'); fprintf('%s/%s ', sz(c), sz(i)); end, fprintf('\\n');\n\
        try, union(ones(2), 1, 'legacy'), catch e, disp(e.message), end";
    let numbers = "0x0/0x0 1x1/1x1 1x0/1x0 1x2/1x2 0x1/0x1 2x1/2x1 \n1x0/1x0 1x0/1x0 1x0/1x0 1x0/1x0 0x1/0x1 0x1/0x1 \n\
        1x1/1x0 1x1/1x1 1x2/1x0 1x2/1x2 2x1/0x1 2x1/2x1 \n1x1/1x0 1x1/1x1 1x2/1x0 1x2/1x2 2x1/0x1 2x1/2x1 \n";
    let vector = numbers.replacen("0x0/0x0", "1x0/1x0", 1);
    let cells = "0x0/0x0 1x1/1x1 0x0/0x0 1x2/1x2 0x0/0x0 2x1/2x1 \n0x0/0x0 0x0/0x0 0x0/0x0 0x0/0x0 0x0/0x0 0x0/0x0 \n\
        1x1/0x0 1x1/1x1 1x2/1x0 1x2/1x2 2x1/0x1 2x1/2x1 \n1x1/0x0 1x1/1x1 1x2/0x0 1x2/1x2 2x1/0x0 2x1/2x1 \n";
    let row_cell = cells.replacen("0x0/0x0 1x", "1x0/1x0 1x", 2).replacen("0x0/0x0 2x", "1x0/1x0 2x", 1);
    let expected = format!(
        "unique 0x0/0x0\n{numbers}unique 0x1/0x1\n{vector}unique 0x1/0x1\n{vector}unique 0x0/0x0\n{cells}unique 0x1/0x1\n{row_cell}\
         0x0/0x0 1x0/1x0 1x0/1x0 1x0/1x0 0x0/0x0 1x0/0x0 0x0/0x0 1x0/1x0 \n0x0 1x4\n\
         0x0/0x1 0x0/0x0 1x2/1x1 2x1/1x1 1x0/1x0 0x1/0x1 \nA and B must be vectors or 'rows' must be specified.\n"
    );
    assert_eq!(run("legacyempty", &[], src), expected);
}

#[test]
fn unique_text_with_indices_and_order() {
    let src = "c = {'b', 'a', 'b', 'c'}; [u, i, j] = unique(c); disp(size(u)), disp([i j(1:3)]), disp(j(4))\n\
        u = unique(c, 'stable'); disp([u{:}]), disp(size(unique(c')))";
    assert_eq!(run("uniquetext", &[], src), "     1     3\n     2     2\n     1     1\n     4     2\n     3\nbac\n     3     1\n");
}

#[test]
fn cellfun_joins_structures_and_complex_numbers() {
    // dates('2000Q1', '2000Q2') collects its periods this way.
    let src = "s = cellfun(@(x) struct('v', x), {1; 2}); disp(size(s)), disp([s.v])\n\
        z = cellfun(@(x) complex(x, x - 1), {1, 2}); disp(isequal(z, [1, 2+1i])), disp(isreal(z))\n\
        d = cellfun(@(x) datetime(2000, 1, x), {1; 2}); disp(class(d)), disp(size(d)), disp(day(d(2)))\n\
        c = arrayfun(@(x) categorical(x), [3 4]); disp(class(c)), disp(size(c))\n\
        set(0, 'DefaultFigureVisible', 'off'); h = arrayfun(@(x) line(x, x), 1:3); disp(size(h))";
    assert_eq!(run("cellfunstruct", &[], src), "     2     1\n     1     2\n   1\n   0\ndatetime\n     2     1\n     2\ncategorical\n     1     2\n     1     3\n");
}

#[test]
fn cellfun_says_why_results_do_not_join() {
    let src = "f = {{@(x) x, {1, [1 2]}}, {@(x) x, {1, 'a'}}, {@(x) @sin, {1}}, {@(x) sparse(x), {1}}, {@(x) table(x), {1}}, {@(x) x, {struct('v', 1), struct('w', 1)}}, {@(x) x, {struct('v', 1), struct('v', 1, 'w', 1)}}};\n\
        for k = 1:7, try, cellfun(f{k}{:}); catch e, disp(e.identifier), disp(e.message), end, end";
    let expected = "MATLAB:cellfun:NotAScalarOutput\nNon-scalar in Uniform output, at index 2, output 1.\nSet 'UniformOutput' to false.\n\
        MATLAB:cellfun:MismatchInOutputTypes\nMismatch in type of outputs, at index 2, output 1 (double versus char).\nSet 'UniformOutput' to false.\n\
        MATLAB:cellfun:UnimplementedOutputArrayType\nfunction_handle output type is not supported. Set 'UniformOutput' to false.\n\
        MATLAB:cellfun:SparseNotSupported\nSparse Arrays are not supported. See SPFUN.\n\
        MATLAB:cellfun:SubsasgnProblem\nUnable to assign into Uniform output array 1 at index 1. Set 'UniformOutput' to false.\n\
        MATLAB:cellfun:structFieldNameMismatch\nAt index 2, output 1, the name of struct field 'w' does not match previous name 'v'. Set 'UniformOutput' to false.\n\
        MATLAB:cellfun:structFieldNumberMismatch\nAt index 2, output 1, the number of struct fields does not match previous number of fields. Set 'UniformOutput' to false.\n";
    assert_eq!(run("cellfunerrors", &[], src), expected);
}

#[test]
fn data_files_with_dates_in_the_first_column() {
    let files = [("a.csv", ",gdp,pi\n1990Q1,1,NaN\n1990Q2,3,4\n"), ("b.csv", "gdp,pi\n1,2\n3,4\n"), ("c.csv", "1990Q1,5\n1990Q2,6\n")];
    let src = "a = importdata('{DIR}/a.csv', ','); disp(a.data), disp(size(a.textdata)), disp([a.textdata{1, 2:3}]), disp(a.textdata{3, 1})\n\
        b = importdata('{DIR}/b.csv', ','); disp(b.data), disp(size(b.textdata)), disp(b.colheaders{2})\n\
        c = importdata('{DIR}/c.csv', ','); disp(c.data), disp(c.textdata{2})\n\
        f = '{DIR}/x.xlsx'; writecell({'gdp', 'pi'; 1, 2; 3, 4}, f); [n, t] = xlsread(f, '', ''); disp(n), disp(size(t))";
    let expected = "     1   NaN\n     3     4\n     3     3\ngdppi\n1990Q2\n     1     2\n     3     4\n     1     2\npi\n\
        \u{20}    5\n     6\n1990Q2\n     1     2\n     3     4\n     1     2\n";
    assert_eq!(run("datafiles", &files, src), expected);
}

#[test]
fn random_stream_state() {
    // Dynare stores the generator's state with every block of Metropolis-Hastings draws.
    let src = "s = RandStream.getGlobalStream(); st = s.State; disp(class(st)), disp(size(st))\n\
        a = [rand(1, 3) randn(1, 3)]; s.State = st; b = [rand(1, 3) randn(1, 3)]; disp(isequal(a, b))\n\
        for v = {1, uint32(1), zeros(625, 1, 'uint32')}, try, s.State = v{1}; catch e, disp(e.identifier), end, end\n\
        f = [tempname '.mat']; o.s = s; save(f, 'o'); a = rand(1, 3); z = load(f); delete(f);\n\
        RandStream.setGlobalStream(z.o.s); disp(isequal(rand(1, 3), a))";
    let expected = "uint32\n   625     1\n   1\nMATLAB:RandStream:set:InvalidStateClass\nMATLAB:RandStream:set:InvalidStateLen\n\
        MATLAB:RandStream:mt19937ar:InvalidState\n   1\n";
    assert_eq!(run("rngstate", &[], src), expected);
}

#[test]
fn save_and_load_nested_objects_handles_and_sparse_matrices() {
    let files = [("point.m", "classdef point\nproperties\nx\nend\nmethods\nfunction p = point(x)\np.x = x;\nend\nend\nend\n")];
    let src = "oo.p = point(3); oo.c = {point(4), @(z) z + 1}; k = 2; oo.f = @(z) k*z; oo.g = @sin;\n\
        S = sparse([1 90 40], [2 80 1], [5 6 7], 100, 100); f = [tempname '.mat']; save(f, 'oo', 'S');\n\
        z = load(f); delete(f);\n\
        disp(z.oo.p.x), disp(z.oo.c{1}.x), disp(z.oo.c{2}(1)), disp(z.oo.f(5)), disp(func2str(z.oo.g))\n\
        disp(issparse(z.S) && isequal(z.S, S))\n\
        T = sparse([1 0 0; 0 0 2]); L = T > 1; save(f, 'T', 'L'); z = load(f); delete(f);\n\
        disp(issparse(z.T) && isequal(z.T, T)), disp(issparse(z.L) && islogical(z.L) && isequal(z.L, L))";
    assert_eq!(run("savenested", &files, src), "     3\n     4\n     2\n    10\nsin\n   1\n   1\n   1\n");
}

#[test]
fn figures_print_as_eps_and_pdf() {
    // stoch_simul prints every graph with -depsc2; graph_format=pdf uses -dpdf.
    let dir = folder("print", &[]);
    let mut it = Interpreter::new();
    it.set_figure_exporter(|_, format, scale| {
        assert_eq!(format, ExportFormat::Png);
        let img = image::RgbImage::from_pixel((56.0 * scale) as u32, (42.0 * scale) as u32, image::Rgb([200, 30, 30]));
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::Png).map_err(|e| e.to_string())?;
        Ok(out.into_inner())
    });
    let src = "h = figure; plot(1:3); print(h, '-depsc2', '{DIR}/a.eps'); print(h, '-dpdf', '{DIR}/b'); saveas(h, '{DIR}/c.pdf')";
    it.run_source(&src.replace("{DIR}", &dir.display().to_string())).unwrap();
    let eps = String::from_utf8(std::fs::read(dir.join("a.eps")).unwrap()).unwrap();
    assert!(eps.starts_with("%!PS-Adobe-3.0 EPSF-3.0\n") && eps.contains("%%BoundingBox: 0 0 42 31\n"), "{}", &eps[..200]);
    for name in ["b.pdf", "c.pdf"] {
        let pdf = std::fs::read(dir.join(name)).unwrap();
        assert!(pdf.starts_with(b"%PDF-1.4") && pdf.ends_with(b"%%EOF\n"));
        // startxref points at the cross-reference table, and each entry at its object.
        let text: String = pdf.iter().map(|&b| b as char).collect();
        let at: usize = text.rsplit("startxref\n").next().unwrap().lines().next().unwrap().parse().unwrap();
        assert!(pdf[at..].starts_with(b"xref\n0 6\n"));
        let table = String::from_utf8(pdf[at..].to_vec()).unwrap();
        for (k, line) in table.lines().skip(3).take(5).enumerate() {
            let offset: usize = line[..10].parse().unwrap();
            assert!(pdf[offset..].starts_with(format!("{} 0 obj", k + 1).as_bytes()));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}
