//! Control System Toolbox functions.
//!
//! Not recorded from MATLAB yet: the expected values are the examples of the function reference
//! (mathworks.com/help/releases/R2023b/control) or worked out by hand.

use livre_lang::{Interpreter, OutputKind};

fn shown(src: &str) -> Vec<String> {
    let mut it = Interpreter::new();
    let _ = it.run_source(src);
    it.take_outputs()
        .into_iter()
        .filter_map(|o| match o.kind {
            OutputKind::Value { text, .. } => Some(text),
            OutputKind::Text(t) => Some(t),
            OutputKind::Error(e) => Some(format!("Error: {e}")),
            _ => None,
        })
        .collect()
}

/// Runs a script whose `assert` calls must all hold.
fn holds(src: &str) {
    assert_eq!(shown(src), Vec::<String>::new(), "{src}");
}

/// The poles of the reference pages of `dsort` and `esort`.
const POLES: &str = "p = [-0.2410+0.5573i; -0.2410-0.5573i; 0.1503; -0.0972; -0.2590];\n";

#[test]
fn dsort_orders_by_magnitude() {
    holds(&format!("{POLES}s = dsort(p);\nassert(isequal(s,[-0.2410+0.5573i; -0.2410-0.5573i; -0.2590; 0.1503; -0.0972]))\n"));
    holds(&format!("{POLES}[s,ndx] = dsort(p);\nassert(isequal(ndx,[1;2;5;3;4]) && isequal(s,p(ndx)))\n"));
}

#[test]
fn esort_orders_by_real_part() {
    holds(&format!("{POLES}s = esort(p);\nassert(isequal(s,[0.1503; -0.0972; -0.2410+0.5573i; -0.2410-0.5573i; -0.2590]))\n"));
    holds(&format!("{POLES}[s,ndx] = esort(p);\nassert(isequal(ndx,[3;4;1;2;5]) && isequal(s,p(ndx)))\n"));
}

#[test]
fn pole_sorting_gives_columns_and_keeps_pairs() {
    holds("assert(isequal(esort([1 3 2]),[3;2;1]) && isequal(dsort([1 -3 2]),[-3;2;1]))\n[a,i] = dsort([]); [b,j] = esort(zeros(1,0));\nassert(isequal(size(a),[0 1]) && isequal(size(i),[0 1]) && isequal(size(b),[0 1]) && isequal(size(j),[0 1]))\n");
    // Poles that are not known come last.
    holds("[p,i] = esort([NaN+1i 1 2 NaN]);\nassert(isequaln(p,[2;1;NaN+1i;NaN]) && isequal(i,[3;2;1;4]))\n[p,i] = dsort([Inf NaN -Inf]);\nassert(isequaln(p,[Inf;-Inf;NaN]) && isequal(i,[1;3;2]))\n");
    // Of poles above each other, the nearest to the real axis comes first.
    holds("[p,i] = esort([-1+2i -1-2i -1]);\nassert(isequal(p,[-1;-1+2i;-1-2i]) && isequal(i,[3;1;2]))\n");
    // Two pairs with the same real part: each pole stays next to its conjugate.
    holds("p = [-1+2i; -1-2i; -1+5i; -1-5i; 4];\nassert(isequal(esort(p),[4; p(1:4)]))\n");
}

#[test]
fn pole_sorting_refuses_wrong_input() {
    // The entries of a matrix are taken as a column.
    holds("assert(isequal(dsort(magic(3)),(9:-1:1)'))\n");
    assert_eq!(shown("pole(1)"), ["Error: Undefined function 'pole' for input arguments of type 'double'."]);
    assert_eq!(shown("esort()"), ["Error: Not enough input arguments."]);
    assert_eq!(shown("esort(1,2)"), ["Error: Too many input arguments."]);
}

#[test]
fn ctrb_and_obsv_reference_examples() {
    holds("A = [1 1; 4 -2]; B = [1 -1; 1 -1];\nassert(length(A) - rank(ctrb(A,B)) == 1)\n");
    holds("A = [1 1; 4 -2]; C = [-1 1; 1 -1];\nassert(length(A) - rank(obsv(A,C)) == 1)\n");
    holds("A = [-1.5 -2; 1 0];\nassert(isequal(ctrb(A,[0.5;0]),[0.5 -0.75; 0 0.5]) && isequal(obsv(A,[0 1]),[0 1; 1 0]))\n");
}

#[test]
fn ctrb_and_obsv_by_hand() {
    let a = "A = [0 1 0; 0 0 1; -6 -11 -6];\n";
    holds(&format!("{a}assert(isequal(ctrb(A,[0;0;1]),[0 0 1; 0 1 -6; 1 -6 25]) && isequal(obsv(A,[1 0 0]),eye(3)))\n"));
    // Several inputs and outputs: the blocks come in order.
    holds(&format!("{a}B = [1 2; 0 1; 3 0]; C = [1 0 2; 0 1 0];\nassert(isequal(ctrb(A,B),[B A*B A*A*B]) && isequal(obsv(A,C),[C; C*A; C*A*A]))\n"));
    // Complex matrices are transposed, not conjugated.
    holds("A = [0 1i; 1 0];\nassert(isequal(ctrb(A,[1i;0]),[1i 0; 0 1i]) && isequal(obsv(A,[1 0]),[1 0; 0 1i]))\n");
    holds("assert(isa(ctrb(single(2),3),'single') && isa(obsv(2,3),'double'))\n");
}

#[test]
fn ctrb_and_obsv_refuse_wrong_input() {
    assert_eq!(shown("ctrb([1 2],[1;2])"), ["Error: In the \"ctrb(A,B)\" command, the A matrix must be square with as many rows as B."]);
    assert_eq!(shown("ctrb(eye(2),[1 2 3])"), ["Error: In the \"ctrb(A,B)\" command, the A matrix must be square with as many rows as B."]);
    assert_eq!(shown("obsv(eye(2),[1 2 3])"), ["Error: In the \"obsv(A,C)\" command, the A matrix must be square with as many columns as C."]);
    assert_eq!(shown("ctrb(eye(2))"), ["Error: Not enough input arguments."]);
    assert_eq!(shown("obsv(1,2,3)"), ["Error: Too many input arguments."]);
}

// ---- tf ------------------------------------------------------------------------------------

#[test]
fn tf_display_reference_examples() {
    assert_eq!(shown("sys = tf(1,[2,3,4])"), ["sys =\n \n         1\n  ---------------\n  2 s^2 + 3 s + 4\n \nContinuous-time transfer function."]);
    assert_eq!(
        shown("sys = tf([2,0],[4,0,3,-1],0.1)"),
        ["sys =\n \n        2 z\n  ---------------\n  4 z^3 + 3 z - 1\n \nSample time: 0.1 seconds\nDiscrete-time transfer function."]
    );
    assert_eq!(shown("s = tf('s')"), ["s =\n \n  s\n \nContinuous-time transfer function."]);
    assert_eq!(shown("z = tf('z',0.1)"), ["z =\n \n  z\n \nSample time: 0.1 seconds\nDiscrete-time transfer function."]);
    assert_eq!(
        shown("sys2 = tf([1,0,0],[1,2,3],0.1,'Variable','z^-1')"),
        ["sys2 =\n \n           1\n  -------------------\n  1 + 2 z^-1 + 3 z^-2\n \nSample time: 0.1 seconds\nDiscrete-time transfer function."]
    );
}

#[test]
fn tf_display_of_several_channels() {
    assert_eq!(
        shown("sys = tf({1 [1 0];[-1 2] 3},[1 0.3],0.2)"),
        ["sys =\n \n  From input 1 to output...\n          1\n   1:  -------\n       z + 0.3\n \n       -z + 2\n   2:  -------\n       z + 0.3\n \n  From input 2 to output...\n          z\n   1:  -------\n       z + 0.3\n \n          3\n   2:  -------\n       z + 0.3\n \nSample time: 0.2 seconds\nDiscrete-time transfer function."]
    );
    assert_eq!(
        shown("sys = tf({[1 -1];[1 2]},{[1 1];[1 4 5]})"),
        ["sys =\n \n  From input to output...\n       s - 1\n   1:  -----\n       s + 1\n \n           s + 2\n   2:  -------------\n       s^2 + 4 s + 5\n \nContinuous-time transfer function."]
    );
    assert_eq!(
        shown("sys1 = tf([2,4;3,5])"),
        ["sys1 =\n \n  From input 1 to output...\n   1:  2\n \n   2:  3\n \n  From input 2 to output...\n   1:  4\n \n   2:  5\n \nStatic gain."]
    );
}

/// The lines below the name, without the blanks at the end of each one.
fn body(src: &str) -> Vec<String> {
    shown(&format!("G = {src}"))[0].lines().skip(2).map(|l| l.trim_end().to_string()).collect()
}

// These texts are those of the case `tf_display`, recorded in MATLAB R2026b.
#[test]
fn tf_display_breaks_long_polynomials() {
    assert_eq!(
        body("tf(1:12,13:26)"),
        [
            "",
            "  s^11 + 2 s^10 + 3 s^9 + 4 s^8 + 5 s^7 + 6 s^6 + 7 s^5 + 8 s^4",
            "",
            "                                              + 9 s^3 + 10 s^2 + 11 s + 12",
            "",
            "  ------------------------------------------------------------------------",
            "",
            "  13 s^13 + 14 s^12 + 15 s^11 + 16 s^10 + 17 s^9 + 18 s^8 + 19 s^7",
            "",
            "                  + 20 s^6 + 21 s^5 + 22 s^4 + 23 s^3 + 24 s^2 + 25 s + 26",
            "",
            "",
            "Continuous-time transfer function."
        ]
    );
}

#[test]
fn tf_display_of_coefficients() {
    assert_eq!(body("tf([0.001234567 12345.678],[1 1e-5 1e6])")[..3], ["  0.001235 s + 1.235e04", "  ---------------------", "  s^2 + 1e-05 s + 1e06"]);
    assert_eq!(body("tf([1i 1],[1 2+3i])")[..3], ["  (0+1i) s + 1", "  ------------", "   s + (2+3i)"]);
    // The denominator has no leading minus sign, but the coefficients stay as given.
    assert_eq!(body("tf([-1 0 -1],[-1 1])")[..3], ["  s^2 + 1", "  -------", "   s - 1"]);
    holds("G = tf([-1 0 -1],[-1 1]);\nassert(isequal(G.den,{[0 -1 1]}))\n");
    assert_eq!(body("tf"), ["  Empty transfer function."]);
}

#[test]
fn tf_disp_and_command_window() {
    assert_eq!(shown("G = tf(1,[1 1]);\ndisp(G)"), ["    1\n  -----\n  s + 1\n \nContinuous-time transfer function.\n"]);
    let mut it = Interpreter::new();
    it.command_window = true;
    it.run_source("G = tf(1,[1 1])").unwrap();
    let texts: Vec<String> = it.take_outputs().into_iter().filter_map(|o| if let OutputKind::Value { text, .. } = o.kind { Some(text) } else { None }).collect();
    assert_eq!(texts, ["\nG =\n \n    1\n  -----\n  s + 1\n \nContinuous-time transfer function.\n"]);
}

#[test]
fn tfdata_gives_aligned_coefficients() {
    // The shorter polynomial is padded, and leading zeros both share are dropped.
    holds("[n,d] = tfdata(tf(1,[1 2 3]),'v');\nassert(isequal(n,[0 0 1]) && isequal(d,[1 2 3]))\n");
    holds("[n,d] = tfdata(tf([0 0 3],[0 1 4]),'v');\nassert(isequal(n,[0 3]) && isequal(d,[1 4]))\n");
    // 1 / (1 - 0.5 z^-1) = z / (z - 0.5)
    holds("[n,d,Ts] = tfdata(tf(1,[1 -0.5],0.1,'Variable','z^-1'),'v');\nassert(isequal(n,[1 0]) && isequal(d,[1 -0.5]) && Ts == 0.1)\n");
    holds("[n,d,Ts] = tfdata(tf(1,[1 2]));\nassert(isequal(n,{[0 1]}) && isequal(d,{[1 2]}) && Ts == 0)\n");
    holds("[n,d] = tfdata(tf({1 [1 0]},[1 3]));\nassert(isequal(n,{[0 1] [1 0]}) && isequal(d,{[1 3] [1 3]}))\n");
}

#[test]
fn tf_class_and_properties() {
    holds("G = tf(1,[1 2],0.5);\nassert(strcmp(class(G),'tf') && isa(G,'lti') && isequal(G.Denominator,{[1 2]}) && G.Ts == 0.5 && strcmp(G.Variable,'z'))\n");
    holds("H = tf(tf(1,[1 2]));\nassert(isequal(H.Numerator,{[0 1]}))\nz = tf('z');\nassert(z.Ts == -1)\n");
}

#[test]
fn tf_refuses_wrong_input() {
    for (src, part) in [
        ("tf(1,[0 0])", "must be nonzero vectors"),
        ("tf(1,[])", "row vectors"),
        ("tf([1;2],[1 2])", "row vectors"),
        ("tf({1 2},{1;2})", "arrays of compatible sizes"),
        ("tf('w')", "cannot be a string"),
        ("tf('a',1)", "Type \"help tf\""),
        ("tf('s',0.1)", "\"Variable\" property"),
        ("tf(1,[1 2],'Variable','z')", "\"Variable\" property"),
        ("tf(1,[1 2],'Foo',1)", "matches the identifier \"Foo\""),
        ("tf(1,[1 2],'Ts')", "name/value pairs"),
        ("tf(1,{})", "arrays of compatible sizes"),
        ("tf(1,[1 2],-3)", "\"Ts\" property"),
        ("tf(1,[1 2],'InputName',{'a','b'})", "must specify one name per input channel"),
    ] {
        let out = shown(src);
        assert!(out.len() == 1 && out[0].starts_with("Error: ") && out[0].contains(part), "{src}: {out:?}");
    }
}

#[test]
fn tf_does_not_get_in_the_way() {
    // A variable or a function of the user called tf wins, and digitalFilter keeps its own tf.
    holds("tf = true;\nassert(tf)\n");
    holds("assert(tf(2) == 4)\nfunction y = tf(x)\n  y = 2*x;\nend\n");
    holds("d = designfilt('lowpassfir','FilterOrder',4,'CutoffFrequency',0.3);\n[b,a] = tf(d);\nassert(isnumeric(b) && numel(b) == 5)\n");
}

// ---- get, set and questions about a model ----------------------------------------------------

#[test]
fn tf_properties_by_dot() {
    holds("G = tf(1,[1 2]);\nassert(isequal(G.num,{[0 1]}) && isequal(G.den{1},[1 2]) && G.ts == 0)\n");
    // A longer numerator pads the denominator, and one coefficient list can be changed in place.
    holds("G = tf(1,[1 2]);\nG.Numerator = [1 2 3];\nassert(isequal(G.num{1},[1 2 3]) && isequal(G.den{1},[0 1 2]))\n");
    holds("G = tf(1,[1 2]);\nG.den{1} = [1 5 6];\nassert(isequal(G.num{1},[0 0 1]) && isequal(G.den{1},[1 5 6]))\n");
    // The variable follows the sample time.
    holds("G = tf(1,[1 2]);\nG.Ts = 0.5;\nassert(strcmp(G.Variable,'z'))\nG.Variable = 'z^-1';\nG.num = 1;\nassert(isequal(G.num{1},[1 0]))\n");
    holds("G = tf(1,[1 2]);\nH = G;\nH.Ts = 1;\nassert(G.Ts == 0 && H.Ts == 1)\n");
}

#[test]
fn tf_get() {
    // The list of the case `tf_properties`, recorded in MATLAB R2026b.
    let expected = [
        "       Numerator: {[1 4]}",
        "     Denominator: {[1 5]}",
        "        Variable: 's'",
        "         IODelay: 0",
        "      InputDelay: 0",
        "     OutputDelay: 0",
        "       InputName: {''}",
        "       InputUnit: {''}",
        "      InputGroup: [1x1 struct]",
        "      OutputName: {''}",
        "      OutputUnit: {''}",
        "     OutputGroup: [1x1 struct]",
        "           Notes: [0x1 string]",
        "        UserData: []",
        "            Name: ''",
        "              Ts: 0",
        "        TimeUnit: 'seconds'",
        "    SamplingGrid: [1x1 struct]",
        "\n",
    ];
    assert_eq!(shown("get(tf([1 4],[1 5]))"), [expected.join("\n")]);
    holds("h = tf(1,[1 2],0.1);\ns = get(h);\nassert(isstruct(s) && s.Ts == 0.1 && isequal(get(h,'num'),{[0 1]}))\n");
}

#[test]
fn setfield_changes_a_model() {
    holds("G = tf(1,[1 1]);\nH = setfield(G,'num',2);\nassert(isequal(H.num,{[0 2]}) && isequal(G.num,{[0 1]}))\n");
    let errors = shown("G = tf(1,[1 1]);\nsetfield(G,'foo',1)\n");
    assert!(errors[0].contains("Unrecognized property 'foo' for class 'tf'."), "{errors:?}");
}

#[test]
fn ss_get() {
    // The first lines of the list of the case `ss_conversions`, recorded in MATLAB R2026b.
    let expected = [
        "                A: -1",
        "                B: 2",
        "                C: 3",
        "                D: 4",
        "                E: []",
        "          Offsets: []",
        "           Scaled: 0",
        "        StateName: {''}",
        "        StatePath: {''}",
        "        StateUnit: {''}",
        "    InternalDelay: [0x1 double]",
        "       InputDelay: 0",
    ];
    assert_eq!(shown("get(ss(-1,2,3,4))")[0].lines().take(12).collect::<Vec<_>>(), expected);
}

#[test]
fn models_describe_themselves() {
    // The example of the reference page: Notes keeps the type of text it is given.
    holds("a = tf(1,[1 2]); b = a;\na.Notes = \"sys1 has a string.\";\nb.Notes = 'sys2 has a character vector.';\nassert(isstring(a.Notes) && isequal(b.Notes,{'sys2 has a character vector.'}))\nassert(isstring(tf(1).Notes) && isequal(size(tf(1).Notes),[0 1]))\n");
    holds("G = zpk(1,2,3,'Name','motor','TimeUnit','minutes','UserData',{4});\nassert(strcmp(G.Name,'motor') && strcmp(get(G,'TimeUnit'),'minutes') && isequal(G.UserData,{4}))\nset(G,'Name','','Ts',2);\nassert(isempty(G.Name) && G.Ts == 2 && isequal(G.UserData,{4}))\nG.UserData = [];\nassert(isempty(G.UserData))\n");
    // Changing the data, converting a model and taking one of its channels keep them.
    holds("G = tf({1 2},[1 1],'Name','motor','Notes','x');\nG.num{1} = 5;\nfor H = {G, zpk(G), ss(G), G(1,2)}\n  assert(strcmp(H{1}.Name,'motor') && strcmp(H{1}.Notes,'x'))\nend\n");
    // Operations between models only keep the unit of time.
    holds("G = tf(1,[1 1],'Name','motor','TimeUnit','hours');\nfor H = {G*G, G+1, feedback(G,1), [G G], append(G,2)}\n  assert(isempty(H{1}.Name) && strcmp(H{1}.TimeUnit,'hours'))\nend\n");
    assert!(body("tf(1,[1 1],0.1,'TimeUnit','minutes')").contains(&"Sample time: 0.1 minutes".to_string()));
    // The defaults have the size of the model.
    holds("M = tf(ones(2,3));\nassert(isequal(M.IODelay,zeros(2,3)) && isequal(M.InputDelay,zeros(3,1)) && isequal(M.OutputName,{'';''}) && isequal(ss(-eye(2),[1;1],[1 1],0).StateName,{'';''}))\n");
    // A delay of zero changes nothing.
    holds("G = tf(1,[1 1],'InputDelay',0);\nG.IODelay = 0;\nassert(isequal(G,tf(1,[1 1])))\n");
    for (src, part) in [
        ("G.InputDelay = 2;", "'InputDelay' other than its default are not supported yet"),
        ("tf(1,[1 2],'IODelay',0.5);", "'IODelay' other than its default are not supported yet"),
        ("G.TimeUnit = 'fortnights';", "one of the following: 'nanoseconds'"),
        ("G.Name = 5;", "must be set to a character vector"),
        ("G*tf(1,[1 1],'TimeUnit','hours');", "Time units must agree"),
    ] {
        let out = shown(&format!("G = tf(1,[1 2]);\n{src}"));
        assert!(out.len() == 1 && out[0].starts_with("Error: ") && out[0].contains(part), "{src}: {out:?}");
    }
}

/// Compares the names of the inputs and of the outputs of `G`, given as cell arrays.
const NAMED: &str = "function named(G,in,out)\n  assert(isequal(G.InputName,in(:)) && isequal(G.OutputName,out(:)))\nend\n";

#[test]
fn channels_have_names() {
    // One name for several channels is numbered, and u and y are short forms (reference page of tf).
    holds(&format!("M = tf(ones(2,2));\nM.InputName = 'controls';\nM.y = {{'a','b'}};\nnamed(M,{{'controls(1)','controls(2)'}},{{'a','b'}})\nassert(isequal(M.u,M.InputName))\nM.InputName{{2}} = 'w';\nM.InputUnit = {{'V','m'}};\nassert(isequal(M.InputName,{{'controls(1)';'w'}}) && isequal(M.InputUnit,{{'V';'m'}}))\nM.u = '';\nnamed(M,{{'',''}},{{'a','b'}})\n{NAMED}"));
    holds("M = tf(ones(1,5));\nM.InputGroup.controls = [1 2];\nM.InputGroup.noise = [3 5];\nassert(isequal(M.InputGroup.noise,[3 5]))\nN = M(1,[5 1]);\nassert(isequal(N.InputGroup.noise,1) && isequal(N.InputGroup.controls,2))\n");
    // Other numbers of channels do not have the old names.
    holds(&format!("G = tf(1,[1 1],'InputName','u','OutputName','y');\nG = set(G,'num',{{1 2}},'den',{{[1 1] [1 2]}});\nnamed(G,{{'',''}},{{'y'}})\n{NAMED}"));
}

#[test]
fn get_lists_the_name_of_a_channel() {
    let list = shown("G = tf(1,[1 1],'InputName','u','OutputName','speed');\nget(G)\n").concat();
    assert!(list.contains("   InputName: {'u'}\n") && list.contains("  OutputName: {'speed'}\n") && list.contains("   InputUnit: {''}\n"), "{list}");
}

#[test]
fn channel_names_follow_the_channels() {
    let models = "M = tf({1 2;3 4},[1 1],'InputName',{'p','q'},'OutputName',{'r','s'});\nA = tf(1,[1 1],'InputName','ua','OutputName','ya');\nB = tf(1,[1 2],'InputName','ub','OutputName','yb');\nC = tf(1,[1 3]);\n";
    for (result, inputs, outputs) in [
        ("M(1,2)", "'q'", "'r'"),
        ("M(:,[2 1])", "'q','p'", "'r','s'"),
        ("ss(M)", "'p','q'", "'r','s'"),
        ("[A B]", "'ua','ub'", "''"),
        ("[A C]", "'ua',''", "'ya'"),
        ("[A; A]", "'ua'", "'ya','ya'"),
        ("append(A,zpk(B),2)", "'ua','ub',''", "'ya','yb',''"),
        // The first model is on the right of a product.
        ("A*B", "'ub'", "'ya'"),
        ("A*ss(B)", "'ub'", "'ya'"),
        ("series(A,B)", "'ua'", "'yb'"),
        ("inv(A)", "'ya'", "'ua'"),
        ("A/B", "'yb'", "'ya'"),
        ("A\\B", "'ub'", "'ua'"),
        ("feedback(A,B)", "'ua'", "'ya'"),
        // Names that conflict are not inherited.
        ("A+B", "''", "''"),
        ("A+C", "'ua'", "'ya'"),
        ("1-A", "'ua'", "'ya'"),
        ("2*M/4", "'p','q'", "'r','s'"),
        ("parallel(M,tf(ones(2)),1,2,1,2)", "'q','p',''", "'s','r',''"),
    ] {
        holds(&format!("{models}named({result},{{{inputs}}},{{{outputs}}})\n{NAMED}"));
    }
    holds(&format!("{models}M(3,1) = B;\nnamed(M,{{'p','q'}},{{'r','s','yb'}})\nM(:,1) = [];\nnamed(M,{{'q'}},{{'r','s','yb'}})\n{NAMED}"));
}

#[test]
fn display_of_channel_names() {
    // The example of the reference page of tf.
    let expected = [
        "  From input \"Current\" to output...",
        "                s + 1",
        "   Torque:  -------------",
        "            s^2 + 2 s + 2",
        "",
        "                      1",
        "   Angular Velocity:  -",
        "                      s",
        "",
        "Continuous-time transfer function.",
    ];
    assert_eq!(body("tf({[1 1];1},{[1 2 2];[1 0]},'InputName','Current','OutputName',{'Torque' 'Angular Velocity'})"), expected);
    assert_eq!(body("zpk([],-1,1,'InputName','r','OutputName','y')")[..2], ["  From input \"r\" to output \"y\":", "    1"]);
    // Names take the place of u1, u2... in an ss, and those that are missing are shown as ?.
    assert_eq!(
        body("ss(-1,[1 2],3,0,'InputName',{'force',''},'OutputName','x')")[4..],
        ["  B =", "       force      ?", "   x1      1      2", "", "  C =", "      x1", "   x   3", "", "  D =", "      force      ?", "   x      0      0", "", "Continuous-time state-space model."]
    );
}

#[test]
fn states_have_names() {
    assert_eq!(
        body("ss([0 1;-2 -3],[0;1],[1 0],0,'StateName',{'position','v'})"),
        [
            "  A =",
            "             position         v",
            "   position         0         1",
            "   v               -2        -3",
            "",
            "  B =",
            "             u1",
            "   position   0",
            "   v          1",
            "",
            "  C =",
            "       position         v",
            "   y1         1         0",
            "",
            "  D =",
            "       u1",
            "   y1   0",
            "",
            "Continuous-time state-space model."
        ]
    );
    // The states of a result are those of the models one after the other.
    let models = "S = ss(-1,1,1,0,'StateName','a','StateUnit','m'); T = ss(-2,1,1,1,'StateName','b'); U = ss(-3,1,1,0);\n";
    for (result, states) in [
        ("S+T", "'a';'b'"),
        ("S*T", "'a';'b'"),
        ("series(S,T)", "'b';'a'"),
        ("feedback(S,T)", "'a';'b'"),
        ("[S U T]", "'a';'';'b'"),
        ("append(S,5,T)", "'a';'b'"),
        ("S+tf(1,[1 2 3])", "'a';'';''"),
        ("2*S", "'a'"),
        ("S(1,1)", "'a'"),
        ("ss(S)", "'a'"),
        ("ss2ss(S,3)", "''"),
        ("S'", "'a'"),
        ("T^2", "'b';'b'"),
        ("inv(S)", "'a';''"),
        ("set(U,'A',-eye(2),'B',[1;1],'C',[1 1])", "'';''"),
    ] {
        holds(&format!("{models}R = {result};\nassert(isequal(R.StateName,{{{states}}}))\n"));
    }
    holds(&format!("{models}R = S+T;\nassert(isequal(R.StateUnit,{{'m';''}}))\nassert(isempty(tf(S).Name))\n"));
}

#[test]
fn tf_set() {
    holds("h = tf(1,[1 2]);\nset(h,'num',[1 2],'den',[1 3 4]);\n[n,d] = tfdata(h,'v');\nassert(isequal(n,[0 1 2]) && isequal(d,[1 3 4]))\n");
    holds("h = tf(1,[1 2]);\nk = set(h,'Ts',0.1);\nassert(h.Ts == 0 && k.Ts == 0.1)\n");
    // Inside a function, set changes the function's own variable.
    holds("h = tf(1,[1 2]);\nk = later(h);\nassert(h.Ts == 0 && k.Ts == 2)\nfunction g = later(g)\n  set(g,'Ts',2);\nend\n");
    // The set of graphics objects still works.
    let out = shown("p = plot(1:3);\nset(p,'LineWidth',3);\nassert(p.LineWidth == 3 && get(p,'LineWidth') == 3)\n");
    assert!(!out.iter().any(|t| t.starts_with("Error")), "{out:?}");
}

#[test]
fn tf_size_and_order() {
    assert_eq!(shown("size(tf({1 1;1 1},[1 2]))"), ["Transfer function with 2 outputs and 2 inputs.\n"]);
    holds("M = tf({1 [1 0];[-1 2] 3; 1 1},[1 0.3]);\nassert(isequal(size(M),[3 2]) && size(M,1) == 3 && size(M,2) == 2 && size(M,3) == 1 && ndims(M) == 2)\n[ny,nu] = size(M);\nassert(ny == 3 && nu == 2)\nassert(isequal(zeros(size(M)),zeros(3,2)))\n");
    // The example of the reference page: [1, 1/(s*(s+1)); 1/(s+2), 1/(s*(s+1)*(s+2))].
    holds("h = tf({1 1;1 1},{1 [1 1 0];[1 2] [1 3 2 0]});\nassert(order(h) == 6 && order(tf(1,[1 2 3])) == 2 && order(tf(4)) == 0)\n");
    // Channels with the same poles share states along the rows or the columns: 2 for this tf in MATLAB R2026b.
    holds("M = tf({1 2 3;4 5 6},[1 1]);\nassert(order(M) == 2 && order(zpk(M)) == 2 && order(M.') == 2 && order(ss(M)) == 2)\n");
}

#[test]
fn tf_questions() {
    holds("G = tf(1,[1 2]);\nassert(isct(G) && ~isdt(G) && issiso(G) && ~isstatic(G) && isreal(G) && isfinite(G) && ~isempty(G) && isproper(G))\n");
    holds("D = tf(1,[1 2],0.1);\nassert(~isct(D) && isdt(D))\nK = tf(5);\nassert(isct(K) && isdt(K) && isstatic(K))\n");
    holds("assert(isempty(tf) && ~issiso(tf(ones(2))) && ~isreal(tf([1i 1],[1 2])) && ~isfinite(tf(Inf,[1 2])))\n");
    // The reference page's examples: s is improper, s/(s+1) is proper.
    holds("assert(~isproper(tf([1 0],1)) && isproper(tf([1 0],[1 1])))\n[p,H] = isproper(tf([1 0],[1 1]));\nassert(p && isequal(H.num,{[1 0]}))\n");
    holds("G = tf(1,[1 2]);\nassert(isreal(G,'elem') && islogical(isct(G)))\n");
}

#[test]
fn tf_access_refuses_wrong_input() {
    for (src, part) in [
        ("G.foo", "'foo'"),
        ("G.foo = 1;", "Unrecognized property 'foo' for class 'tf'."),
        ("G.n", "Ambiguous tf property: 'n'."),
        ("G.InputGroup.g = 2;", "Some input channel index is out of range"),
        ("G.OutputUnit = 5;", "must be set to a cell array of char vectors"),
        ("G.Variable = 'z';", "\"Variable\" property"),
        ("G.Ts = -3;", "\"Ts\" property"),
        ("G.den = [0 0];", "must be nonzero vectors"),
        ("set(G,'Ts');", "name/value pairs"),
        ("set(tf(1,[1 2]),'Ts',1);", "variable"),
        ("size(G,0)", "positive integer"),
        ("isct(G,1)", "Too many input"),
    ] {
        let out = shown(&format!("G = tf(1,[1 2]);\n{src}"));
        assert!(out.len() == 1 && out[0].starts_with("Error: ") && out[0].contains(part), "{src}: {out:?}");
    }
}

#[test]
fn tf_methods_leave_other_types_alone() {
    holds("assert(isequal(size(ones(2,3)),[2 3]) && isempty([]) && isreal(1) && ndims(ones(2,2,2)) == 3 && isequal(isfinite([1 Inf]),logical([1 0])))\norder = 3;\nassert(order == 3)\n");
}

// ---- arithmetic and connections --------------------------------------------------------------

/// Checks the coefficients of a model of one channel.
const SAME: &str = "function same(G,num,den)\n  [n,d] = tfdata(G,'v');\n  assert(numel(n) == numel(num) && numel(d) == numel(den) && norm(n-num) < 1e-12 && norm(d-den) < 1e-12)\nend\n";

#[test]
fn tf_arithmetic() {
    holds(&format!("G = tf(1,[1 2]);\nH = tf([1 3],[1 4 5]);\nsame(G*H,[0 0 1 3],[1 6 13 10])\nsame(G+H,[0 2 9 11],[1 6 13 10])\nsame(G-H,[0 0 -1 -1],[1 6 13 10])\nsame(G/H,[1 4 5],[1 5 6])\nsame(H\\G,[1 4 5],[1 5 6])\n{SAME}"));
    // Numbers are static gains.
    holds(&format!("G = tf(1,[1 2]);\nsame(3*G,[0 3],[1 2])\nsame(G/2,[0 1],[2 4])\nsame(G+1,[1 3],[1 2])\nsame(1-G,[1 1],[1 2])\nsame(-G,[0 -1],[1 2])\nsame(+G,[0 1],[1 2])\nsame(0*G,0,1)\nsame(1/G,[1 2],[0 1])\nsame(inv(G),[1 2],[0 1])\n{SAME}"));
    // Expressions in s and z.
    holds(&format!("s = tf('s');\nsame((s+1)/(s^2+3*s+1),[0 1 1],[1 3 1])\nsame(1/(s+1)^3,[0 0 0 1],[1 3 3 1])\nsame(s^0,1,1)\nsame((s+1)^-1,[0 1],[1 1])\nz = tf('z',0.1);\nG = z/(z-0.5);\nsame(G,[1 0],[1 -0.5])\nassert(G.Ts == 0.1)\n{SAME}"));
    // Equal denominators are multiplied too, and a sum equal to zero is a static gain (MATLAB R2026b).
    holds(&format!("G = tf(1,[1 1]);\nsame(G+tf(2,[1 1]),[0 3 3],[1 2 1])\nsame([1 2]*tf({{1;2}},[1 1]),[0 5 5],[1 2 1])\nsame(G-G,0,1)\nassert(isstatic(G-G))\n{SAME}"));
}

#[test]
fn tf_arithmetic_of_several_channels() {
    holds(&format!("M = tf({{1 2;3 4}},{{[1 1] [1 2];[1 3] 1}});\nP = M*[1;1];\nassert(isequal(size(P),[2 1]))\nsame(tf(P.num{{1}},P.den{{1}}),[0 3 4],[1 3 2])\nQ = M*tf(1,[1 5]);\nassert(isequal(size(Q),[2 2]) && isequal(Q.den{{1,1}},[1 6 5]))\nR = M+1;\nassert(isequal(R.num{{2,2}},5) && isequal(R.num{{1,2}},[1 4]))\nT = M.';\nassert(isequal(T.num{{1,2}},[0 3]) && isequal(T.den{{2,1}},[1 2]))\nI = M^0;\nassert(isequal(I.num,{{1 0;0 1}}))\n{SAME}"));
}

#[test]
fn tf_conjugate_transpose() {
    // G(-s) = 1/(-s+2) and G(1/z) = 1/(1/z-0.5).
    holds(&format!("same(tf(1,[1 2])',[0 -1],[1 -2])\nsame(tf([1 0],[1 0 1])',[0 -1 0],[1 0 1])\nG = tf(1,[1 -0.5],0.1);\nassert(abs(evalfr(G',2) - evalfr(G,0.5+0i)) < 1e-12 || isinf(evalfr(G,0.5)))\nassert(abs(evalfr(G',4) - evalfr(G,0.25)) < 1e-12)\n{SAME}"));
}

#[test]
fn tf_arithmetic_sample_time_and_variable() {
    holds("D = tf(1,[1 0.5],0.1);\nE = D*3+tf(2);\nassert(E.Ts == 0.1 && strcmp(E.Variable,'z'))\nU = tf(1,[1 0.5],-1);\nF = U*D;\nassert(F.Ts == 0.1)\nV = tf(1,[1 0.5],0.1,'Variable','z^-1');\nW = D*V;\nassert(strcmp(W.Variable,'z^-1'))\nP = tf(1,[1 1],'Variable','p')*tf(1,[1 1]);\nassert(strcmp(P.Variable,'p'))\n");
    // 1/(1+0.5z^-1) + 1 = (2+0.5z^-1)/(1+0.5z^-1)
    holds("V = tf(1,[1 0.5],0.1,'Variable','z^-1');\nX = V+1;\nassert(isequal(X.num{1},[2 0.5]) && isequal(X.den{1},[1 0.5]))\n");
}

#[test]
fn series_parallel_and_feedback() {
    // The examples of the reference page of feedback.
    holds(&format!("G = tf([2 5 1],[1 2 3]);\nC = tf([5 10],[1 10]);\nsame(feedback(G,C,-1),[2 25 51 10],[11 57 78 40])\nsame(feedback(G,C),[2 25 51 10],[11 57 78 40])\nsame(feedback(G,C,+1),[-2 -25 -51 -10],[9 33 32 -20])\n{SAME}"));
    holds(&format!("G = tf(1,[1 2]);\nH = tf(1,[1 3]);\nsame(feedback(G,1),[0 1],[1 3])\nsame(feedback(1,G),[1 2],[1 3])\nsame(series(G,H),[0 0 1],[1 5 6])\nsame(parallel(G,H),[0 2 5],[1 5 6])\n{SAME}"));
    // Only some channels connected: output 2 of A drives input 1 of B.
    holds("A = tf({1;2},{[1 1];[1 2]});\nB = tf({3 4},{[1 3] [1 4]});\nS = series(A,B,2,1);\nassert(issiso(S) && isequal(S.num{1},[0 0 6]) && isequal(S.den{1},[1 5 6]))\nP = parallel(tf(eye(2)),tf(2*eye(2)),2,1,2,1);\nassert(isequal(P.num,{1 0 0;0 3 0;0 0 2}))\n");
}

#[test]
fn tf_arithmetic_refuses_wrong_input() {
    for (src, part) in [
        ("G*tf(1,[1 2],0.1);", "Sampling times must agree"),
        ("G+tf(ones(2))+tf(ones(3));", "I/O dimensions must agree"),
        ("tf(ones(2))*tf(ones(3));", "I/O dimensions must agree"),
        ("inv(tf(ones(2,3)));", "as many inputs as outputs"),
        ("G^0.5;", "must be a scalar integer"),
        ("G*'a';", "Variables of type \"char\" cannot be combined"),
        ("G*{1};", "Variables of type \"cell\" cannot be combined"),
        ("feedback(tf(-1),1);", "singular algebraic loops"),
        ("feedback(tf(ones(2)),1);", "compatible I/O sizes"),
        ("series(G,G,2,1);", "some index in OUTPUTS1 is out of range"),
    ] {
        let out = shown(&format!("G = tf(1,[1 2]);\n{src}"));
        assert!(out.len() == 1 && out[0].starts_with("Error: ") && out[0].contains(part), "{src}: {out:?}");
    }
}

// ---- poles, zeros and gains ------------------------------------------------------------------

#[test]
fn pole_and_zero() {
    // The examples of the reference pages.
    holds("p = pole(tf([0.04798 0.0464],[1 -1.81 0.9048],0.1));\nassert(max(abs(p-[0.9050+0.2929i;0.9050-0.2929i])) < 5e-5)\nsys = tf([4.2,0.25,-0.004],[1,9.6,17]);\nassert(max(abs(pole(sys)-[-7.2576;-2.3424])) < 5e-5)\n[z,k] = zero(sys);\nassert(max(abs(z-[-0.0726;0.0131])) < 5e-5 && abs(k-4.2) < 1e-12)\n");
    // A denominator that channels share counts once.
    holds("M = tf({1 1;1 1},{[1 1] [1 1];[1 2] [1 3]});\nassert(isequal(pole(M),[-1;-2;-3]))\nassert(isequal(size(pole(tf(5))),[0 1]) && isequal(size(zero(tf(1,[1 2]))),[0 1]))\n");
}

#[test]
fn zeros_of_several_channels() {
    // As recorded from MATLAB in the difftest cases `analysis` and `errors_responses`.
    holds("lastwarn('');\nM = tf({1 2;3 4},{[1 1] [1 0.5 4];[1 2] [1 3]});\nz = [-2.1881;0.5940+1.1166i;0.5940-1.1166i];\nfor G = {M, zpk(M), ss(M)}\n  assert(norm(zero(G{1})-z) < 1e-4)\nend\n[~,id] = lastwarn;\nassert(strcmp(id,'Control:analysis:zero4'))\nz = zero(tf({1 2},[1 1]));\nassert(isequal(size(z),[0 1]))\n");
    // Where the value of the model loses rank, for as many inputs as outputs.
    holds("rng(7);\nfor n = [1 4 7]\n  for d = [0 1]\n    G = ss(randn(n)-n*eye(n),randn(n,2),randn(2,n),d*randn(2));\n    z = zero(G);\n    assert(numel(z) == max(0,n-2+2*d))\n    for x = z.'\n      assert(min(svd(evalfr(G,x))) < 1e-11*norm(evalfr(G,x)))\n    end\n  end\nend\n");
    // More outputs than inputs, or more inputs: a common factor is a zero.
    holds("g = tf([1 3],[1 1]); P = ss(-2,1,[1;2],[1;0]);\nz = zero(P*g); w = zero(g*P.');\nassert(numel(z) == 1 && abs(z+3) < 1e-13 && numel(w) == 1 && abs(w+3) < 1e-13)\n");
    // Blocks on a diagonal keep their own zeros, also with an improper one.
    holds("s = tf('s');\nz = zero(append((s+1)/(s+2),(s-3)*(s+4)/(s+5)^3));\nassert(norm(sort(z)-[-4;-1;3]) < 1e-12)\nz = zero(append((s+1)*(s-6),(s-3)/(s+5)));\nassert(norm(sort(z)-[-1;3;6]) < 1e-11)\nz = zero(ss(1i,1,1,0)*ss(eye(2))*ss(tf([1 -2i],[1 1])));\nassert(numel(z) == 2 && max(abs(z-2i)) < 1e-7)\n");
}

#[test]
fn dcgain_and_evalfr() {
    // The examples of the reference pages.
    holds("H = tf({1 [1 -1];1 [1 2]},{1 [1 1 3];[1 1] [1 -3]});\nassert(max(max(abs(dcgain(H)-[1 -1/3;1 -2/3]))) < 1e-12)\nH = tf([1 -1],[1 1 1],-1);\nassert(abs(evalfr(H,1+1i)-(0.2308+0.1538i)) < 1e-4)\n");
    holds("s = tf('s');\nassert(dcgain(1/s) == Inf && dcgain(-1/s) == -Inf && dcgain(s) == 0 && dcgain(s*3/(s*(s+2))) == 1.5)\nassert(abs(dcgain(tf(1,[1 -0.5],0.1))-2) < 1e-12 && dcgain(tf([1 -1],[1 -1],1)) == 1)\nassert(evalfr(1/(s+1),-1) == Inf && evalfr((2*s+1)/(s+1),Inf) == 2)\n");
}

#[test]
fn isstable_of_tf() {
    holds("assert(isstable(tf(1,[1 2])) && ~isstable(tf(1,[1 -2])) && ~isstable(tf(1,[1 0])) && isstable(tf(5)))\nassert(isstable(tf(1,[1 0.5],1)) && ~isstable(tf(1,[1 2],1)) && islogical(isstable(tf(1),'elem')))\n");
}

#[test]
fn damp_reference_examples() {
    let blank = " ".repeat(71);
    let expected = [
        blank.as_str(),
        "         Pole              Damping       Frequency      Time Constant  ",
        "                                       (rad/seconds)      (seconds)    ",
        blank.as_str(),
        "  1.00e+00                -1.00e+00       1.00e+00        -1.00e+00    ",
        " -5.00e-01 + 1.66e+00i     2.89e-01       1.73e+00         2.00e+00    ",
        " -5.00e-01 - 1.66e+00i     2.89e-01       1.73e+00         2.00e+00    ",
        "\n",
    ];
    assert_eq!(shown("damp(tf([2,5,1],[1,0,2,-3]))"), [expected.join("\n")]);
    let blank = " ".repeat(84);
    let expected = [
        blank.as_str(),
        "         Pole             Magnitude     Damping       Frequency      Time Constant  ",
        "                                                    (rad/seconds)      (seconds)    ",
        blank.as_str(),
        " -3.02e-01 + 8.06e-01i     8.61e-01     7.74e-02       1.93e+02         6.68e-02    ",
        " -3.02e-01 - 8.06e-01i     8.61e-01     7.74e-02       1.93e+02         6.68e-02    ",
        " -5.40e+00                 5.40e+00    -4.73e-01       3.57e+02        -5.93e-03    ",
        "\n",
    ];
    assert_eq!(shown("damp(tf([5 3 1],[1 6 4 4],0.01))"), [expected.join("\n")]);
}

#[test]
fn damp_outputs() {
    // The poles of the zpk example of the reference page.
    holds("[wn,zeta,p] = damp(tf(1,conv([1 -0.3],[1 -0.2 1.01]),0.1));\nassert(max(abs(wn-[12.0397;14.7114;14.7114])) < 5e-5 && max(abs(zeta-[1;-0.0034;-0.0034])) < 5e-5 && abs(p(1)-0.3) < 1e-12)\n");
    // Poles at zero, as the page's version history defines them.
    holds("[wn,zeta] = damp(tf(1,[1 0]));\nassert(wn == 0 && zeta == -1)\n[wn,zeta] = damp(tf(1,[1 0],1));\nassert(wn == Inf && zeta == 1)\n[wn,zeta] = damp(tf(1,[1 -1],1));\nassert(wn == 0 && zeta == -1)\n");
}

// ---- time responses --------------------------------------------------------------------------

#[test]
fn step_against_formulas() {
    holds("t = 0:0.05:5;\n[y,tout] = step(tf(4,[1 2 10]),t);\nassert(isequal(size(y),[101 1]) && isequal(size(tout),[101 1]))\nt = t';\nassert(max(abs(y-0.4*(1-exp(-t).*(cos(3*t)+sin(3*t)/3)))) < 1e-13)\n");
    // A direct term, a double integrator, a gain and fast next to slow poles.
    holds("t = (0:0.1:3)';\nassert(max(abs(step(tf([1 0],[1 1]),t)-exp(-t))) < 1e-13)\nassert(max(abs(step(tf(1,[1 0 0]),t)-t.^2/2)) < 1e-12)\nassert(isequal(step(tf(5),t),5*ones(31,1)))\ny = step(tf(1e4,conv([1 1],[1 1e4])),t);\nassert(max(abs(y-(1-(1e4*exp(-t)-exp(-1e4*t))/9999))) < 1e-12)\n");
    // The input is always applied at t = 0 for a vector, and at the first time for a range.
    holds("G = tf(1,[1 1]);\nt = (2:0.5:6)';\nassert(max(abs(step(G,t)-(1-exp(-t)))) < 1e-13)\n[y,t] = step(G,[2 6]);\nassert(numel(t) == 67 && t(1) == 2 && abs(t(end)-5.96) < 1e-12 && y(1) == 0 && max(abs(y-(1-exp(2-t)))) < 1e-12)\n[~,t] = step(G,3);\nassert(t(1) == 0 && abs(t(end)-3) < 1e-12)\n");
}

#[test]
fn step_automatic_time() {
    holds("[y,t] = step(tf(4,[1 2 10]));\nassert(t(1) == 0 && t(end) > 3 && t(end) < 20 && numel(t) > 50 && abs(y(end)-0.4) < 0.01)\n[y,t] = step(tf(1,[1 -1]));\nassert(y(end) > 10 && all(isfinite(y)))\n[y,t] = step(tf(1,[1 0 1]));\nassert(t(end) > 6)\n");
}

#[test]
fn time_step_follows_the_modes() {
    // Recorded from MATLAB R2026b, except the last one: 92 steps are the PeakTime in the example of
    // stepinfo in the documentation.
    let step = "function dt = first(f,G)\n  [~,t] = f(G);\n  dt = t(2);\nend\n";
    holds(&format!("a = log(100)/100;\nD = [first(@step,tf([1 5],[1 2 10])) first(@impulse,tf(1,[1 1])) first(@step,ss([-1 2;0 -3],[0;1],[1 0],0)) first(@step,tf(1,[1 0.02 1])) first(@step,tf([1 5 5],[1 1.65 5 6.5 2]))];\nassert(max(abs(D./[a a a/1.5 pi/10 8.0530/92]-1)) < 1e-5)\n{step}"));
    // A fast mode counts for an impulse, but not for a step that hardly moves it.
    holds(&format!("a = log(100)/100;\nfor G = {{zpk([],[-1 -100],100) tf(1,[1 101 100]) ss(tf(1,[1 101 100]))}}\n  assert(abs(first(@step,G{{1}})/a-1) < 1e-9 && abs(first(@impulse,G{{1}})/(a/50)-1) < 1e-9)\nend\n{step}"));
    holds("[y,t] = impulse(tf(1,[1 1001 1000]));\nassert(abs(t(2)/9.21034e-05-1) < 1e-5 && y(1) == 0 && y(2) < 0.1*max(y) && abs(max(y)*1000*1000^(1/999)-1) < 1e-3)\n");
    // Several systems share the final time, and a double pole has no part of its own.
    holds("step(tf(1,[1 1]),tf(1,[1 200 10000]));\nx = get(findobj(gca,'Type','line'),'XData');\nassert(max(cellfun(@max,x)) == min(cellfun(@max,x)))\n");
}

#[test]
fn automatic_final_times() {
    // Numbers of samples recorded from MATLAB R2026b.
    holds("F = tf(1,[1 1]); I = tf(1,[1 0]);\nR = {@step F 127;@impulse F 127;@impulse tf([1 5],[1 2 10]) 127;@step zpk([],[-1 -100],100) 127;@step tf(1,[1 1001 1000]) 127;@step tf(3) 50;@impulse tf(3) 50;@step I 90001;@impulse I 21};\nfor r = R'\n  [~,t] = r{1}(r{2});\n  assert(numel(t) == r{3})\nend\n");
    // Final times that no simple rule gives exactly: 57.7028 and 538.155 there.
    holds("[y,t] = step(tf(1,[1 -1]));\nassert(abs(t(end)/57.7028-1) < 0.01 && all(isfinite(y)))\n[~,t] = step(tf(1,[1 0.02 1]));\nassert(abs(t(end)/538.155-1) < 0.1)\n");
    // A plot shows how a response starts to grow, and an integrator follows the other systems.
    holds("step(tf(1,[1 -1]));\nassert(diff(ylim) < 1e4)\nstep(tf(1,[1 1]),tf(1,[1 0]));\nassert(diff(xlim) < 10)\n");
}

#[test]
fn discrete_responses() {
    holds("G = tf(1,[1 -0.5],0.1);\n[y,t] = step(G,1);\nk = (0:10)';\nassert(max(abs(t-0.1*k)) < 1e-12 && max(abs(y-2*(1-0.5.^k))) < 1e-14)\n");
    // A pulse of unit area: height 1/Ts.
    holds("G = tf(1,[1 -0.5],0.1);\ny = impulse(G,0:0.1:0.4);\nassert(max(abs(y-[0;10;5;2.5;1.25])) < 1e-12)\ny = impulse(tf(1,[1 -0.5],-1),0:3);\nassert(isequal(y,[0;1;0.5;0.25]))\ny = step(G,0.3:0.1:0.5);\nassert(max(abs(y-[1.75;1.875;1.9375])) < 1e-12)\n");
}

#[test]
fn impulse_against_formulas() {
    holds("t = (0:0.1:4)';\nassert(max(abs(impulse(tf(4,[1 2 10]),t)-4/3*exp(-t).*sin(3*t))) < 1e-13)\nassert(max(abs(impulse(tf([1 0],[1 1]),t)+exp(-t))) < 1e-13)\n");
}

#[test]
fn responses_of_several_channels() {
    holds("M = tf({1 2;3 4;5 6},[1 1]);\nt = (0:0.1:2)';\ny = step(M,t);\nassert(isequal(size(y),[21 3 2]) && max(abs(y(:,3,2)-6*(1-exp(-t)))) < 1e-13)\nu = [ones(21,1) t];\ny = lsim(M,u,t);\nassert(isequal(size(y),[21 3]) && max(abs(y(:,2)-(3*(1-exp(-t))+4*(t-1+exp(-t))))) < 1e-12)\n");
}

#[test]
fn lsim_against_formulas() {
    // Straight lines between the samples give the exact response to a ramp.
    holds("G = tf(1,[1 1]);\nt = (0:0.1:3)';\n[y,tout] = lsim(G,t,t);\nassert(max(abs(y-(t-1+exp(-t)))) < 1e-13 && isequal(tout,t))\nassert(max(abs(lsim(G,ones(1,31),t)-(1-exp(-t)))) < 1e-13)\n");
    // Held samples: y(k+1) = a y(k) + (1-a) u(k).
    holds("G = tf(1,[1 1]);\nt = 0:0.1:0.3;\na = exp(-0.1);\ny = lsim(G,[1 2 3 4],t,'zoh');\nw = [0;1-a;0;0];\nw(3) = a*w(2)+(1-a)*2;\nw(4) = a*w(3)+(1-a)*3;\nassert(max(abs(y-w)) < 1e-14)\nassert(isequal(lsim(G,[0 0 1 1],t),lsim(G,[0 0 1 1],t,'zoh')) && ~isequal(y,lsim(G,[1 2 3 4],t)))\n");
    holds("G = tf([0.06 0.05],[1 -1.56 0.67],0.05);\nt = 0:0.05:4;\nu = max(0,min(t-1,1));\nassert(isequal(lsim(G,u,t),filter([0 0.06 0.05],[1 -1.56 0.67],u')))\n");
}

#[test]
fn lsim_accepts_a_state_for_any_class() {
    // Recorded from MATLAB R2026b: no error, and an output of this size.
    holds("G = tf(1,[1 2]);\ny = lsim(G,1:3,0:2,5);\nassert(isequal(size(y),[3 1]) && isequal(y,lsim(G,1:3,0:2)))\n");
}

#[test]
fn stepinfo_reference_examples() {
    // The peak and the crossings are read off the same time samples as in MATLAB, so the values of
    // the page are equal to the last digit shown.
    let close = "function close(a,b)\n  assert(abs(a-b) <= 5.1e-5)\nend\n";
    holds(&format!("sys = tf([1 5 5],[1 1.65 5 6.5 2]);\nS = stepinfo(sys);\nclose(S.RiseTime,3.8456)\nclose(S.TransientTime,27.9762)\nclose(S.SettlingTime,27.9762)\nclose(S.SettlingMin,2.0689)\nclose(S.SettlingMax,2.6873)\nclose(S.Overshoot,7.4915)\nclose(S.Undershoot,0)\nclose(S.Peak,2.6873)\nclose(S.PeakTime,8.0530)\nS = stepinfo(sys,'SettlingTimeThreshold',0.005,'RiseTimeThreshold',[0.05 0.95]);\nclose(S.SettlingTime,46.1325)\nclose(S.RiseTime,4.1690)\n{close}"));
    // Entry (2,1) of the discrete-time example, worked out from its state-space matrices.
    holds(&format!("S = stepinfo(tf([0.06 -0.3272 0.1496],[1 -1.36 0.578],0.2));\nclose(S.RiseTime,0.4)\nclose(S.TransientTime,2.8)\nclose(S.SettlingTime,3)\nclose(S.SettlingMin,-0.6724)\nclose(S.SettlingMax,-0.5188)\nclose(S.Overshoot,24.6476)\nclose(S.Undershoot,11.1224)\nclose(S.Peak,0.6724)\nclose(S.PeakTime,1)\n{close}"));
}

#[test]
fn stepinfo_recorded_values() {
    // The displays recorded from MATLAB R2026b.
    holds("G = tf([1 5],[1 2 10]);\nf = @(S) round([S.RiseTime S.SettlingTime S.SettlingMin S.SettlingMax S.Overshoot S.Peak S.PeakTime],4);\nassert(max(abs(f(stepinfo(G))-[0.3235 3.3644 0.4237 0.7174 43.4844 0.7174 0.8289])) < 1e-9)\nassert(max(abs(f(stepinfo(G,'SettlingTimeThreshold',0.05,'RiseTimeLimits',[0.05 0.95]))-[0.3699 3.0467 0.4237 0.7174 43.4844 0.7174 0.8289])) < 1e-9)\n");
    holds("lastwarn('');\nstepinfo(tf(1,[1 -1]));\n[text,id] = lastwarn;\nassert(strcmp(id,'Control:analysis:stepinfo2') && startsWith(text,'Simulation did not reach steady state. '))\nassert(isequal(size(stepinfo(1)),[1 1]) && isequaln(stepinfo([0 0.5 1 1.2 1]),stepinfo([0 0.5 1 1.2 1],1:5)))\n");
}

#[test]
fn stepinfo_against_formulas() {
    // First order, and second order with damping 0.5 and frequency 1.
    // The samples are close together here, because those that stepinfo takes itself, as MATLAB
    // does, leave errors of up to 0.3 %.
    holds("t = 0:1e-3:30;\nS = stepinfo(step(tf(1,[2 1]),t),t,1);\nassert(abs(S.RiseTime-2*log(9)) < 1e-4 && abs(S.SettlingTime-2*log(50)) < 1e-4 && S.Overshoot == 0)\nS = stepinfo(step(tf(1,[1 1 1]),t),t,1);\nassert(abs(S.Overshoot-100*exp(-pi/sqrt(3))) < 1e-3 && abs(S.PeakTime-2*pi/sqrt(3)) < 2e-2 && abs(S.Peak-1-exp(-pi/sqrt(3))) < 1e-5)\n");
}

#[test]
fn stepinfo_of_data_and_channels() {
    holds("S = stepinfo([0 0.5 1 1.2 1],0:4);\nassert(abs(S.RiseTime-1.6) < 1e-12 && abs(S.Overshoot-20) < 1e-12 && S.PeakTime == 3 && S.SettlingMax == 1.2)\nS = stepinfo([1 2 3],0:2,3,1);\nassert(S.Peak == 2 && abs(S.RiseTime-1.6) < 1e-12)\n");
    holds("S = stepinfo(tf({1 2;3 4},[1 1]));\nassert(isequal(size(S),[2 2]) && abs(S(2,1).RiseTime-log(9)) < 1e-3)\nS = stepinfo(tf(1,[1 -1]));\nassert(isnan(S.RiseTime) && S.Peak == Inf && S.PeakTime == Inf)\n");
}

#[test]
fn response_plots() {
    let quiet = |src: &str| {
        let out = shown(src);
        assert!(!out.iter().any(|t| t.starts_with("Error")), "{src}: {out:?}");
    };
    quiet("step(tf(4,[1 2 10]));\nax = gca;\nassert(strcmp(ax.Title.String,'Step Response') && strcmp(ax.XLabel.String,'Time (seconds)') && strcmp(ax.YLabel.String,'Amplitude'))\nassert(numel(ax.Children) == 2)\n");
    quiet("step(tf(1,[1 1]),'r--',tf(1,[1 1],0.1),'b',5);\nlegend('one','two');\nassert(numel(get(gca,'Children')) >= 2)\n");
    quiet("impulse(tf(1,[1 1]),3);\nax = gca;\nassert(strcmp(ax.Title.String,'Impulse Response'))\n");
    quiet("step(tf({1 2;3 4},[1 1]));\nassert(numel(findobj(gcf,'Type','axes')) == 4)\n");
    quiet("t = 0:0.04:8;\nu = max(0,min(t-1,1));\nlsim(tf(3,[1 2 3]),u,t);\nax = gca;\nassert(strcmp(ax.Title.String,'Linear Simulation Results'))\n");
}

#[test]
fn responses_refuse_wrong_input() {
    for (src, part) in [
        ("step(tf([1 0 0],[1 1]));", "improper (non-causal)"),
        ("step(G,[0 1 3]);", "evenly spaced"),
        ("step(G,-1);", "positive scalar"),
        ("step(tf(1,[1 2],0.1),0:0.2:1);", "must match the sample time"),
        ("y = step(G,G);", "operates on a single model"),
        ("step(tf([1i 1],[1 2]));", "complex"),
        ("lsim(G,1:3,0:3);", "as many rows as samples"),
        ("lsim(G);", "T must be specified"),
        ("stepinfo({1});", "needs"),
    ] {
        let out = shown(&format!("G = tf(1,[1 2]);\n{src}"));
        assert!(out.len() == 1 && out[0].starts_with("Error: ") && out[0].contains(part), "{src}: {out:?}");
    }
}

// ---- frequency responses ---------------------------------------------------------------------

#[test]
fn bode_against_formulas() {
    holds("w = [0.1 1 10 100];\n[mag,phase,wout] = bode(tf(1,[1 1]),w);\nassert(isequal(size(mag),[1 1 4]) && isequal(wout,w'))\nassert(max(abs(squeeze(mag)-1./sqrt(1+w'.^2))) < 1e-14 && max(abs(squeeze(phase)+atand(w'))) < 1e-12)\n");
    // The phase goes on below -180 degrees, and integrators and a negative gain start it off.
    holds("f = @(G,w) reshape(nthargout2(G,w),1,[]);\nassert(max(abs(f(tf(1,[1 3 3 1]),[1 100])+3*atand([1 100]))) < 1e-9)\nassert(max(abs(f(tf(1,[1 0 0 0]),[0.1 10])+270)) < 1e-9)\nassert(abs(f(tf(-1,[1 1]),1e-6)-180) < 1e-3 && abs(f(tf(1,[1 -1]),1e-6)+180) < 1e-3)\nassert(max(abs(f(tf(1,[1 0 4]),[1 3])-[0 -180])) < 1e-9)\nfunction p = nthargout2(G,w)\n  [~,p] = bode(G,w);\nend\n");
    // Discrete time: z = e^(jwT).
    holds("G = tf([0.04798 0.0464],[1 -1.81 0.9048],0.1);\nw = [1 5 20 31];\nz = exp(1i*w*0.1);\nh = (0.04798*z+0.0464)./(z.^2-1.81*z+0.9048);\n[m,p] = bode(G,w);\nassert(max(abs(squeeze(m).'-abs(h))) < 1e-12 && max(abs(exp(1i*pi/180*squeeze(p).')-h./abs(h))) < 1e-12)\n[~,p,w] = bode(G);\nassert(abs(w(end)-10*pi) < 1e-9 && max(abs(diff(squeeze(p)))) < 90 && abs(p(1)) < 5)\n");
}

#[test]
fn bode_frequencies() {
    holds("H = tf([1 0.1 7.5],[1 0.12 9 0 0]);\n[mag,phase,w] = bode(H);\nassert(issorted(w) && w(1) == 1 && w(end) == 10 && isequal(size(mag),[1 1 numel(w)]) && all(isfinite(phase(:))))\n[~,~,w] = bode(H,{1,100});\nassert(w(1) == 1 && w(end) == 100)\n");
    // The resonance of 1/(s^2+2*z*s+1) is on the grid: its peak is 1/(2 z sqrt(1-z^2)).
    holds("for z = [1e-3 1e-2]\n  m = bode(tf(1,[1 2*z 1]));\n  assert(abs(max(m(:))*2*z*sqrt(1-z^2)-1) < 1e-3)\nend\n");
    // Ranges recorded from MATLAB R2026b.
    holds("R = {tf(1,[1 1]) [0.01 100];tf([1 5],[1 2 10]) [0.1 100];tf(1,[1 0.02 1]) [0.1 10];tf([0.06 0.05],[1 -1.56 0.67],0.05) [0.1 20*pi];tf(1,[1 2 1 0]) [0.01 100];ss([-1 2;0 -3],[0;1],[1 0],0) [0.01 100];tf(3) [0.1 10]};\nfor r = R'\n  [~,~,w] = bode(r{1});\n  assert(max(abs([w(1) w(end)]./r{2}-1)) < 1e-12)\nend\n");
    holds("M = tf({1 2 3;4 5 6},[1 1]);\nw = logspace(0,1,20);\n[mag,phase] = bode(M,w);\nassert(isequal(size(mag),[2 3 20]) && isequal(size(phase),[2 3 20]) && abs(mag(2,3,1)-6/sqrt(2)) < 1e-14)\n");
}

#[test]
fn nyquist_against_formulas() {
    holds("w = [0.5 1 2];\n[re,im,wout] = nyquist(tf([2 5 1],[1 2 3]),w);\ns = 1i*w;\nh = (2*s.^2+5*s+1)./(s.^2+2*s+3);\nassert(isequal(size(re),[1 1 3]) && isequal(wout,w') && max(abs(squeeze(re).'+1i*squeeze(im).'-h)) < 1e-14)\n[re,im] = nyquist(tf(1,[1 1]),-1);\nassert(abs(re-0.5) < 1e-15 && abs(im-0.5) < 1e-15)\n");
}

#[test]
fn nyquist_goes_from_zero_to_infinity() {
    // Ends recorded from MATLAB R2026b.
    holds("R = {tf(1,[1 1]) [0 1e20];tf([1 5],[1 2 10]) [0 1e20];tf([0.06 0.05],[1 -1.56 0.67],0.05) [0 20*pi];tf(1,[1 2 1 0]) [0.01 1e20];ss([-1 2;0 -3],[0;1],[1 0],0) [0 1e20];tf(3) [0.1 10]};\nfor r = R'\n  [re,im,w] = nyquist(r{1});\n  assert(max(abs([w(1) w(end)]-r{2})) <= 1e-12*r{2}(2) && all(isfinite(re)) && all(isfinite(im)))\nend\n");
    // Powers that overflow at the last frequency.
    holds("[re,im] = nyquist(tf([1 zeros(1,20)],poly(-ones(1,20))));\nassert(abs(re(end)-1) < 1e-15 && abs(im(end)) < 1e-15)\n[re,im] = nyquist(zpk([],-ones(1,20),1));\nassert(re(1) == 1 && re(end) == 0 && im(end) == 0)\n");
    // The ends do not stretch the plot.
    holds("nyquist(tf(1,[1 1]));\nassert(diff(xlim) < 10)\nnyquist(tf([1 2 0],[1 1]));\nassert(diff(xlim) < 1e4)\nnyquist(tf(1,[1 1 0]));\nassert(isequal(xlim,[-2 2]))\n");
}

#[test]
fn bandwidth_reference_examples() {
    holds("assert(abs(bandwidth(tf(1,[1 1]))-0.9976) < 5e-5)\n% The state-space example as a transfer function.\nassert(abs(bandwidth(tf([1 3 3],[1 2 1]),-3.5)-0.8348) < 5e-5)\ndoc = [1.2712 1.9991 2.5298 2.9678 3.3493];\nfor m = 1:5\n  assert(abs(bandwidth(tf(m,[1 1 m]))-doc(m)) < 5e-5)\nend\n");
    holds("% (s+2)/(s+1): |H|^2 = 4 r where r = 10^-0.3, so w^2 = 4 (1-r)/(4 r-1).\nr = 10^-0.3;\nassert(abs(bandwidth(tf([1 2],[1 1]))-sqrt(4*(1-r)/(4*r-1))) < 1e-12)\nassert(bandwidth(tf([2 1],[1 1])) == Inf && isnan(bandwidth(tf(1,[1 0]))))\n% First order with a pole at 1e6.\nassert(abs(bandwidth(tf(1,[1e-6 1]))/1e6-0.99763) < 1e-5)\n");
}

#[test]
fn bandwidth_warns_of_an_infinite_gain() {
    // The text recorded from MATLAB R2026b.
    holds("bandwidth(tf(1,[1 0]));\nassert(strcmp(lastwarn,'The \"bandwidth\" command returns NaN for models with infinite DC gain.'))\n");
}

#[test]
fn margin_reference_example() {
    // The numbers of the page are up to 0.06 % away from the exact margins of these coefficients,
    // which the second part checks on the response itself.
    holds("[Gm,Pm,Wcg,Wcp] = margin(tf([0.04798 0.0464],[1 -1.81 0.9048],0.1));\nassert(max(abs([Gm Pm Wcg Wcp]./[2.0518 13.5634 5.4375 4.3547]-1)) < 1e-3)\nz = exp(0.1i*[Wcg Wcp]);\nh = (0.04798*z+0.0464)./(z.^2-1.81*z+0.9048);\nassert(abs(h(1)+1/Gm) < 1e-13 && abs(h(2)+exp(1i*pi/180*Pm)) < 1e-12)\n");
}

#[test]
fn margin_against_formulas() {
    // 1/(s(s+1)^2): the phase is -180 at w = 1, where the gain is 1/2.
    holds("[Gm,Pm,Wcg,Wcp] = margin(tf(1,[1 2 1 0]));\nassert(abs(Gm-2) < 1e-12 && abs(Wcg-1) < 1e-12)\nassert(abs(Wcp*(Wcp^2+1)-1) < 1e-12 && abs(Pm-(90-2*atand(Wcp))) < 1e-10)\n");
    // No crossings; a crossover far above the pole; the gain margin at the Nyquist frequency.
    holds("[Gm,Pm,Wcg,Wcp] = margin(tf(0.5,[1 1]));\nassert(Gm == Inf && Pm == Inf && isnan(Wcg) && isnan(Wcp))\n[~,Pm,~,Wcp] = margin(tf(1e6,[1 1]));\nassert(abs(Wcp/1e6-1) < 1e-9 && abs(Pm-90) < 1e-3)\n[Gm,~,Wcg] = margin(tf(1,[1 -0.5],0.1));\nassert(abs(Gm-1.5) < 1e-12 && abs(Wcg-10*pi) < 1e-9)\n");
    // An unstable plant, whose margin at w = 0 is less than 1.
    holds("[Gm,~,Wcg] = margin(tf(2,[1 -1]));\nassert(Gm == 0.5 && Wcg == 0)\n");
}

#[test]
fn margin_of_data() {
    holds("G = tf(1,[1 2 1 0]);\nw = logspace(-1,1,400);\n[m,p] = bode(G,w);\n[Gm,Pm,Wcg,Wcp] = margin(m,p,w);\n[a,b,c,d] = margin(G);\nassert(max(abs([Gm Pm Wcg Wcp]-[a b c d])) < 1e-2)\n[~,Pm] = margin([0.5 0.1],[-10 -20],[1 2]);\nassert(Pm == Inf)\n");
    // Without frequencies.
    holds("assert(margin(1,2) == Inf)\n[a,b,c,d] = margin([2 0.5],[-90 -200]);\n[e,f,g,h] = margin([2 0.5],[-90 -200],1:2);\nassert(isequal([a b c d],[e f g h]))\n");
}

#[test]
fn margin_warns_of_an_unstable_loop() {
    holds("[a,b] = margin(tf(10,[1 2 1 0]));\n[~,id] = lastwarn;\nassert(strcmp(id,'Control:analysis:MarginUnstable'))\n");
    let mut it = Interpreter::new();
    it.run_source("[a,b] = margin(tf(10,[1 2 1 0]));").unwrap();
    assert!(it.take_outputs().iter().any(|o| matches!(&o.kind, OutputKind::Warning(w) if w == "The closed-loop system is unstable.")));
}

#[test]
fn frequency_plots() {
    let quiet = |src: &str| {
        let out = shown(src);
        assert!(!out.iter().any(|t| t.starts_with("Error")), "{src}: {out:?}");
    };
    quiet("bode(tf(1,[1 1]));\nax = gca;\nassert(strcmp(ax.XScale,'log') && strcmp(ax.YLabel.String,'Phase (deg)') && isequal(ax.YTick,[-90 -45 0]))\nassert(numel(findobj(gcf,'Type','axes')) == 2)\nax = subplot(2,1,1);\nassert(strcmp(ax.Title.String,'Bode Diagram') && strcmp(ax.YLabel.String,'Magnitude (dB)'))\n");
    quiet("bode(tf(1,[1 1]),'r',tf(1,[1 -0.5],0.1),'b--',{0.1,100});\nlegend('one','two')\n");
    quiet("bode(tf({1 2;3 4},[1 1]));\nassert(numel(findobj(gcf,'Type','axes')) == 8)\n");
    quiet("nyquist(tf([2 5 1],[1 2 3]));\nax = gca;\nassert(strcmp(ax.Title.String,'Nyquist Diagram') && strcmp(ax.XLabel.String,'Real Axis') && numel(ax.Children) == 2)\n");
    quiet("nyquist(tf(1,[1 1 0]));\nassert(isequal(xlim,[-2 2]))\n");
    quiet("margin(tf(1,[1 2 1 0]));\nax = subplot(2,1,1);\nassert(strcmp(ax.Title.String,'Bode Diagram') && strcmp(ax.Subtitle.String,'Gm = 6.02 dB (at 1 rad/s) ,  Pm = 21.4 deg (at 0.682 rad/s)'))\n");
}

#[test]
fn frequency_functions_refuse_wrong_input() {
    for (src, part) in [
        ("bode(G,{10,1});", "0<=WMIN<WMAX<=Inf"),
        ("bode(G,'r',1i);", "vector of real numbers"),
        ("m = bode(G,G);", "operates on a single model"),
        ("bode(G,1,2);", "Only one frequency"),
        ("bandwidth(G,3);", "negative value expressed in dB"),
        ("bandwidth(tf(ones(2)));", "must be a SISO model"),
        ("margin(tf(ones(2)));", "requires a SISO model"),
        ("margin('a');", "Not enough input arguments."),
        ("margin([1 2],[1 2],1);", "same number of entries"),
    ] {
        let out = shown(&format!("G = tf(1,[1 2]);\n{src}"));
        assert!(out.len() == 1 && out[0].starts_with("Error: ") && out[0].contains(part), "{src}: {out:?}");
    }
}

// ---- zpk -----------------------------------------------------------------------------------

#[test]
fn zpk_display_reference_examples() {
    let continuous = "\n \nContinuous-time zero/pole/gain model.";
    let discrete = "\n \nSample time: 0.1 seconds\nDiscrete-time zero/pole/gain model.";
    for (src, text) in [
        ("zpk(0,[1-1i 1+1i 2],-2)", "          -2 s\n  --------------------\n  (s-2) (s^2 - 2s + 2)"),
        ("zpk(1,-1,1)", "  (s-1)\n  -----\n  (s+1)"),
        ("zpk(-2,[-2+1i -2-1i],1)", "      (s+2)\n  --------------\n  (s^2 + 4s + 5)"),
        ("zpk(0,[0;-8],2)", "    2 s\n  -------\n  s (s+8)"),
        ("zpk(1,[-3,5],0.8)", "   0.8 (s-1)\n  -----------\n  (s+3) (s-5)"),
        ("zpk([],[-0.25+0.2i;-0.25-0.2i],1)", "            1\n  ---------------------\n  (s^2 + 0.5s + 0.1025)"),
        ("zpk('s')", "  s"),
        ("zpk(tf([1 0],[1 2 10]))", "         s\n  ---------------\n  (s^2 + 2s + 10)"),
    ] {
        assert_eq!(shown(&format!("sys = {src}")), [format!("sys =\n \n{text}{continuous}")], "{src}");
    }
    for (src, text) in [
        ("zpk([1 2 3],[6 5 4],7,0.1)", "  7 (z-1) (z-2) (z-3)\n  -------------------\n   (z-6) (z-5) (z-4)"),
        ("zpk('z',0.1)", "  z"),
        ("zpk(tf([1 -1],[1 -1.85 0.9],0.1))", "         (z-1)\n  -------------------\n  (z^2 - 1.85z + 0.9)"),
    ] {
        assert_eq!(shown(&format!("sys = {src}")), [format!("sys =\n \n{text}{discrete}")], "{src}");
    }
}

#[test]
fn zpk_display_of_several_channels() {
    assert_eq!(
        shown("sys = zpk({[] 0;2 []},{-0.3 -0.3;-0.3 -0.3},[1 1;-1 3],0.2)"),
        ["sys =\n \n  From input 1 to output...\n          1\n   1:  -------\n       (z+0.3)\n \n       - (z-2)\n   2:  -------\n       (z+0.3)\n \n  From input 2 to output...\n          z\n   1:  -------\n       (z+0.3)\n \n          3\n   2:  -------\n       (z+0.3)\n \nSample time: 0.2 seconds\nDiscrete-time zero/pole/gain model."]
    );
    assert_eq!(
        shown("m = zpk([2,4;3,5])"),
        ["m =\n \n  From input 1 to output...\n   1:  2\n \n   2:  3\n \n  From input 2 to output...\n   1:  4\n \n   2:  5\n \nStatic gain."]
    );
}

#[test]
fn zpk_display_of_factors() {
    let first_lines = |src: &str| shown(&format!("G = {src}"))[0].lines().skip(2).take(3).map(|l| l.trim().to_string()).collect::<Vec<_>>();
    // Equal roots are one factor with an exponent, and a term equal to zero is left out.
    assert_eq!(first_lines("zpk([0 0 -1],[-2 -3 -2 2i -2i 2i -2i],3)"), ["3 s^2 (s+1)", &"-".repeat(25), "(s+2)^2 (s+3) (s^2 + 4)^2"]);
    // In z^-1 the roots at the origin only change the delay.
    assert_eq!(first_lines("zpk(1.374,[0.8789 0.6958],-0.14256,0.04,'Variable','z^-1')")[0], "-0.14256 z^-1 (1-1.374z^-1)");
    assert_eq!(first_lines("zpk([],[0.0301+0.4482i 0.0301-0.4482i 0],1,1,'Variable','z^-1')")[2], "(1 - 0.0602z^-1 + 0.2018z^-2)");
    // A complex root without its conjugate.
    assert_eq!(first_lines("zpk([],[1+2i -3],1)")[2], "(s+3) (s-(1+2i))");
}

// The warnings of the cases `tf_display` and `zpk_display`, recorded in MATLAB R2026b.
#[test]
fn complex_coefficients_give_a_warning() {
    let warnings = |src: &str| {
        let mut it = Interpreter::new();
        it.run_source(src).unwrap();
        it.take_outputs().into_iter().filter_map(|o| if let OutputKind::Warning(w) = o.kind { Some(w) } else { None }).collect::<Vec<_>>()
    };
    let last = |src: &str, id: &str| holds(&format!("warning('off','all');\n{src};\n[~,id] = lastwarn;\nassert(strcmp(id,'{id}'))\n"));
    assert_eq!(warnings("G = tf([1i 1],[1 2+3i]);"), ["The numerator or denominator of this transfer function has complex-valued coefficients."]);
    assert_eq!(warnings("G = zpk(1i,[-1 -2i],1);"), ["This zpk model has a complex gain or some complex zeros or poles that do not come in conjugate pairs."]);
    last("G = tf(1i,1)", "Control:ltiobject:TFComplex");
    last("G = zpk([],[],1i)", "Control:ltiobject:ZPKComplex");
    // Conjugate pairs have real coefficients.
    assert!(warnings("G = zpk([1i -1i],-1,1); H = tf(G); K = tf(1,[1 2]);").is_empty());
}

// These texts are those of the cases `zpk_display` and `zpk_properties`, recorded in MATLAB R2026b.
#[test]
fn zpk_display_of_complex_roots_and_zero_gains() {
    assert_eq!(body("zpk(1i,[-1 -2i],1)")[..3], ["     (s-i)", "  ------------", "  (s+1) (s+2i)"]);
    assert_eq!(body("zpk([1 2],3,0)"), ["  0", "", "Static gain."]);
    assert_eq!(body("zpk"), ["  Empty zero-pole-gain model."]);
}

#[test]
fn zpk_order_of_the_roots() {
    let lines = |expression: &str| shown(&format!("Z = zpk(-3,[-1 -2],4);\nG = {expression}"))[0].lines().skip(2).take(3).map(|l| l.trim().to_string()).collect::<Vec<_>>();
    assert_eq!(lines("-Z'"), ["4 (s-3)", "-----------", "(s-2) (s-1)"]);
    assert_eq!(lines("inv(Z)"), ["0.25 (s+1) (s+2)", "----------------", "(s+3)"]);
}

#[test]
fn zpkdata_reference_example() {
    let h = "H = zpk({[0];[-0.5]},{[0.3];[0.1+i 0.1-i]},[1;2],-1);\n";
    holds(&format!("{h}[z,p,k,Ts] = zpkdata(H);\nassert(isequal(z,{{0;-0.5}}) && isequal(p,{{0.3;[0.1+1i;0.1-1i]}}) && isequal(k,[1;2]) && Ts == -1)\n"));
    // With 'v', vectors for one channel.
    holds("[z,p,k] = zpkdata(zpk([1 2],[],3),'v');\nassert(isequal(z,[1;2]) && isempty(p) && isnumeric(p) && k == 3)\n");
    // Of a tf, and tfdata of a zpk.
    holds("[z,p,k] = zpkdata(tf([2 -2],[1 5 6]),'v');\nassert(isequal(z,1) && norm(sort(p)-[-3;-2]) < 1e-12 && k == 2)\n");
    holds("[n,d,Ts] = tfdata(zpk(1,[-2 -3],2,0.5),'v');\nassert(isequal(n,[0 2 -2]) && isequal(d,[1 5 6]) && Ts == 0.5)\n");
}

// The forms of the reference page of zpk; how MATLAB writes them is not recorded.
#[test]
fn zpk_display_formats() {
    let lines = |src: &str| body(src)[..3].iter().map(|l| l.trim().to_string()).collect::<Vec<_>>();
    // 3 (s+1) / (s (s+2) (s+5)) = 0.3 (1+s) / (s (1+s/2) (1+s/5))
    let poles = "zpk(-1,[0 -2 -5],3,'DisplayFormat',";
    assert_eq!(lines(&format!("{poles}'frequency')")), ["0.3 (1+s)", "-----------------", "s (1+s/2) (1+s/5)"]);
    assert_eq!(lines(&format!("{poles}'time constant')")), ["0.3 (1+s)", "-------------------", "s (1+0.5s) (1+0.2s)"]);
    // s^2 + 2 s + 4, with frequency 2 and damping 0.5, and s^2 + 9 without damping.
    let pair = "zpk([],[-1+sqrt(3)*1i -1-sqrt(3)*1i 3i -3i],36,'DisplayFormat',";
    assert_eq!(lines(&format!("{pair}'frequency')")), ["1", &"-".repeat(35), "(1 + (s/2) + (s/2)^2) (1 + (s/3)^2)"]);
    // 2 (z-0.5) / (z-0.75) = 4 (1+w/4) / (1+w/2) with w = (z-1)/0.125
    assert_eq!(lines("zpk(0.5,0.75,2,0.125,'DisplayFormat','frequency')"), ["4 (1+w/4)", "---------", "(1+w/2)"]);
    // The model itself does not change.
    holds("G = zpk(-1,[0 -2 -5],3);\nH = G;\nH.DisplayFormat = 'frequency';\nassert(H.K == 3 && isequal(H.P,G.P) && strcmp(H.DisplayFormat,'frequency') && strcmp(H(1,1).DisplayFormat,'frequency'))\n");
}

#[test]
fn a_model_is_an_array_of_one() {
    holds("G = zpk(1,2,3);\nassert(isequal(zpkdata(G,1),{1}))\n[z,p,k] = zpkdata(G,1,'v');\nassert(isequal([z p k],[1 2 3]))\nassert(isequal(tfdata(tf(1,[1 2]),1),{[0 1]}))\n");
}

#[test]
fn zpk_and_tf_conversions() {
    // By hand: 2 (s-1) / ((s+3) (s^2 + 2 s + 5)).
    holds("G = tf(zpk(1,[-1+2i -3 -1-2i],2));\nassert(strcmp(class(G),'tf') && isequal(G.num,{[0 0 2 -2]}) && isequal(G.den,{[1 5 11 15]}))\n");
    // More zeros than poles.
    holds("G = tf(zpk([-1 -2],-3,4));\nassert(isequal(G.num,{[4 12 8]}) && isequal(G.den,{[0 1 3]}))\n");
    // A complex root without its conjugate.
    holds("G = tf(zpk([],1i,1));\nassert(isequal(G.den,{[1 -1i]}))\n");
    // The gain is the quotient of the leading coefficients, and a root at the origin is exact.
    holds("H = zpk(tf([4 8],[2 6 0]));\nassert(isequal(H.Z,{-2}) && isequal(H.P,{[0;-3]}) && H.K == 2)\n");
    // z^-1 / (1 - 0.5 z^-1) = 1 / (z - 0.5): the roots are those in z, there and back.
    holds("H = zpk(tf([0 1],[1 -0.5],0.1,'Variable','z^-1'));\nassert(isempty(H.Z{1}) && isequal(H.P,{0.5}) && H.K == 1 && H.Ts == 0.1 && strcmp(H.Variable,'z^-1'))\nG = tf(H);\nassert(isequal(G.num,{[0 1]}) && isequal(G.den,{[1 -0.5]}))\n");
    // Several channels, with denominators in common.
    holds("G = tf({1 [1 0];[2 4] 3},{[1 3 2] [1 4];[1 4] [1 3 2]});\nB = tf(zpk(G));\nfor k = 1:4\n  assert(norm(B.num{k}-G.num{k}) < 1e-12 && norm(B.den{k}-G.den{k}) < 1e-12)\nend\n");
    holds("H = zpk(zpk(1,2,3));\nassert(isequal(H.Z,{1}) && isequal(H.P,{2}) && H.K == 3)\n");
}

#[test]
fn zpk_class_and_properties() {
    holds("H = zpk([1 2],[],3);\nassert(strcmp(class(H),'zpk') && isa(H,'lti') && ~isa(H,'tf') && isequal(H.z,{[1;2]}) && isequal(size(H.p{1}),[0 1]) && H.k == 3)\n");
    holds("H = zpk(1,-2,3);\nH.K = 5;\nH.P{1} = [-1 -4];\nassert(H.K == 5 && isequal(H.P,{[-1;-4]}) && isequal(H.Z,{1}))\n");
    // The roots are not changed by the sample time or the variable.
    holds("H = zpk(1,-2,3);\nset(H,'Ts',0.1);\nassert(H.Ts == 0.1 && strcmp(H.Variable,'z') && isequal(H.P,{-2}))\nH.Variable = 'z^-1';\nassert(isequal(H.Z,{1}))\n");
    // One vector or one gain for every channel.
    holds("H = zpk({1 2},-3,4);\nassert(isequal(H.P,{-3 -3}) && isequal(H.K,[4 4]))\nH = zpk([],-3,[1 2]);\nassert(isequal(size(H),[1 2]) && isequal(H.P,{-3 -3}))\n");
    let list = &shown("get(zpk(5,[7+1i 7-1i -3],1))")[0];
    assert!(list.starts_with("                Z: {[5]}\n                P: {[3x1 double]}\n                K: 1\n    DisplayFormat: 'roots'\n         Variable: 's'\n          IODelay: 0\n"), "{list}");
}

#[test]
fn zpk_questions() {
    holds("H = zpk(1,[-2 -3],1);\nassert(isct(H) && ~isdt(H) && issiso(H) && ~isstatic(H) && isreal(H) && isfinite(H) && ~isempty(H) && isproper(H) && order(H) == 2 && ndims(H) == 2)\n");
    holds("assert(~isreal(zpk(1i,-1,1)) && isreal(zpk([],[1i -1i],1)) && ~isreal(zpk([],-1,1i)) && isempty(zpk) && isstatic(zpk(4)) && isdt(zpk(4)))\n");
    // Improper models count as the equal tf does.
    holds("H = zpk([-1 -2],-3,1);\nassert(~isproper(H) && order(H) == order(tf(H)))\n");
    assert_eq!(shown("size(zpk([1 2;3 4]))"), ["Zero/pole/gain model with 2 outputs and 2 inputs.\n"]);
}

#[test]
fn zpk_analysis() {
    let h = "H = zpk([1 -4],[-1+2i -3 -1-2i],2);\n";
    // The poles and zeros are the ones given, not roots of the expanded polynomials.
    holds(&format!("{h}[z,k] = zero(H);\nassert(isequal(pole(H),[-1+2i;-3;-1-2i]) && isequal(z,[1;-4]) && k == 2)\n"));
    // 2 (-1)(4) / (3 * 5); at s = 1i, against the quotient worked out.
    holds(&format!("{h}s = 1i;\nassert(abs(dcgain(H)+8/15) < 1e-15 && isreal(dcgain(H)) && isreal(evalfr(H,2)) && abs(evalfr(H,s)-2*(s-1)*(s+4)/((s+3)*(s^2+2*s+5))) < 1e-15)\n"));
    holds("assert(dcgain(zpk([],[0 -1],1)) == Inf && dcgain(zpk(0,-1,1)) == 0 && dcgain(zpk(0,[0 -2],3)) == 1.5 && dcgain(zpk([],0.5,1,0.1)) == 2)\n");
    holds("assert(evalfr(zpk(1,2,3),Inf) == 3 && evalfr(zpk([],2,3),Inf) == 0 && evalfr(zpk([1 2],3,1),Inf) == Inf)\n");
    holds("assert(isstable(zpk([],-1,1)) && ~isstable(zpk([],1,1)) && isstable(zpk([],0.5,1,1)))\n");
    holds("[wn,zeta,p] = damp(zpk([],[-10 -1+2i -1-2i],1));\nassert(norm(wn-[sqrt(5);sqrt(5);10]) < 1e-14 && norm(zeta-[1/sqrt(5);1/sqrt(5);1]) < 1e-15 && p(3) == -10)\n");
    // Channels with the same poles have them once, like a tf.
    holds("assert(isequal(pole(zpk({1 2},{-3 -3},[1 1])),-3))\n");
}

#[test]
fn zpk_refuses_wrong_input() {
    for (src, part) in [
        ("zpk(1,2)", "Type \"help zpk\""),
        ("zpk({1},{1 2},1)", "compatible sizes"),
        ("zpk(1,2,'a')", "Type \"help zpk\""),
        ("zpk(magic(3),1,1)", "must be vectors or cell arrays"),
        ("zpk('w')", "cannot be a string"),
        ("zpk(1,2,3,'InputDelay',1)", "not supported yet"),
        ("zpk(NaN,1,1)", "without Inf or NaN"),
        ("zpk({1},{[2 Inf]},1)", "without Inf or NaN"),
        ("G.P = NaN;", "without Inf or NaN"),
        ("G.foo", "class 'zpk'"),
        ("G.DisplayFormat = 'Foo';", "'roots', 'time constant' or 'frequency'"),
        ("G = zpk(1,2,3,0.1,'Variable','z^-1','DisplayFormat','frequency');", "is incompatible with the \"Variable\" property"),
        ("zpkdata(G,2)", "exceeds the system array dimensions"),
        ("zpkdata(G,'w')", "exceeds the system array dimensions"),
        ("G+zpk(1,2,3,0.1)", "Sampling times must agree"),
        ("zpk(ones(2))+zpk(ones(3))", "I/O dimensions must agree"),
        ("zpk(ones(2))*zpk(ones(3))", "I/O dimensions must agree"),
        ("G^0.5", "must be a scalar integer"),
        ("inv(zpk(ones(2,3)))", "as many inputs as outputs"),
        ("feedback(G,zpk(ones(2)))", "compatible I/O sizes"),
        ("series(G,G,1)", "all I/O names of all systems"),
        ("G+'a'", "Variables of type \"char\" cannot be combined"),
        ("step(zpk([1 2],3,1))", "improper (non-causal)"),
        ("step(zpk([],1i,1))", "complex coefficients"),
        ("bandwidth(zpk(ones(2)))", "must be a SISO model"),
        ("margin(zpk(ones(2)))", "requires a SISO model"),
    ] {
        let out = shown(&format!("G = zpk(1,2,3);\n{src}"));
        assert!(out.len() == 1 && out[0].starts_with("Error: ") && out[0].contains(part), "{src}: {out:?}");
    }
}

#[test]
fn zpk_does_not_get_in_the_way() {
    holds("zpk = 3;\nassert(zpk == 3)\n");
    holds("assert(zpk(2) == 4)\nfunction y = zpk(x)\n  y = 2*x;\nend\n");
}

// ---- arithmetic and responses of zpk ---------------------------------------------------------

/// Two models as a zpk (`G`, `H`) and as the equal tf (`g`, `h`), and a check that a zpk and a tf
/// are the same function. The coefficients of the tf lose some digits near its poles.
const PAIR: &str = "G = zpk(-3,[-1 -2+1i -2-1i],2); H = zpk([-5 1],[-2+1i -4 -2-1i],0.5);\ng = tf(G); h = tf(H);\n";
const EQUAL: &str = "function equal(Z,t)\n  assert(strcmp(class(Z),'zpk') && strcmp(class(t),'tf'))\n  for x = [0.3 2i -1.5+0.7i 4-1i]\n    a = evalfr(Z,x); b = evalfr(t,x);\n    assert(norm(a-b) <= 1e-11*norm(b))\n  end\nend\n";

#[test]
fn zpk_arithmetic_equals_that_of_tf() {
    for op in ["#+@", "#-@", "#*@", "#/@", "#\\@", "#^3", "#^-2", "#^0", "-#", "+#", "inv(#)", "#.'", "#'", "2*#", "#*2", "#+1", "1-#", "3/#", "series(#,@)", "parallel(#,@)", "feedback(#,@)", "feedback(#,@,1)", "feedback(#,1)", "feedback(1,#)"] {
        let (z, t) = (op.replace('#', "G").replace('@', "H"), op.replace('#', "g").replace('@', "h"));
        holds(&format!("{PAIR}equal({z},{t})\n{EQUAL}"));
        // Discrete time.
        holds(&format!("G = zpk([-0.3 0],[0.5 0.1+0.2i 0.1-0.2i],2,0.1); H = zpk([],[0.5 -0.4],1,0.1);\ng = tf(G); h = tf(H);\nequal({z},{t})\n{EQUAL}"));
    }
    // A tf and a zpk give a zpk, in either order.
    holds(&format!("{PAIR}equal(g*H,g*h)\nequal(G+h,g+h)\nequal(feedback(g,H),feedback(g,h))\n{EQUAL}"));
}

#[test]
fn zpk_arithmetic_keeps_the_factors() {
    // Joined, never computed again.
    holds("P = zpk([1 2],-3,4)*zpk(5,[-6 -7],0.5);\nassert(isequal(P.Z,{[1;2;5]}) && isequal(P.P,{[-3;-6;-7]}) && P.K == 2)\n");
    holds("P = zpk(1,[-0.1 -0.1],3)^2;\nassert(isequal(P.Z,{[1;1]}) && isequal(P.P,{-0.1*ones(4,1)}) && P.K == 9)\n");
    holds("P = inv(zpk(1,[-2 -3],4));\nassert(isequal(P.Z,{[-2;-3]}) && isequal(P.P,{1}) && P.K == 0.25)\n");
    // 1/((s+1)(s+2)) + 1/((s+1)(s+3)) = 2 (s+2.5) / ((s+1)(s+2)(s+3)): as in MATLAB the common pole
    // stays twice, with a zero on it.
    holds("S = zpk([],[-1 -2],1) + zpk([],[-1 -3],1);\nassert(isequal(S.P,{[-1;-2;-1;-3]}) && S.Z{1}(1) == -1 && abs(S.Z{1}(2)+2.5) < 1e-14 && S.K == 2)\n");
    holds("G = zpk([],[-1 -2],1);\nS = G - G;\nassert(S.K == 0 && order(S) == 0)\nS = G + 0;\nassert(isequal(S.P,G.P))\n");
    // Against the value worked out, close to the poles.
    holds("G = zpk(-3,[-1 -2+1i -2-1i],2)^3; x = -1.5+0.7i;\nassert(abs(evalfr(G,x)/(2*(x+3)/((x+1)*((x+2)^2+1)))^3-1) < 1e-14)\n");
    // 4/(s (s+4)) in a loop: s^2 + 4 s + 4.
    holds("T = feedback(zpk([],[0 -4],4),1);\nassert(isempty(T.Z{1}) && norm(T.P{1}+2) < 1e-7 && T.K == 4)\n");
    // The zeros of the loop are the zeros of G and the poles of K, and a factor of both terms is exact.
    holds("T = feedback(zpk(-1,-2,3),zpk(-2,-5,1));\nassert(isequal(T.Z,{[-1;-5]}) && any(T.P{1} == -2))\nT = feedback(zpk(1,[2 3],4),0);\nassert(isequal(T.P,{[2;3]}))\n");
    // G(-s) and G(1/z) by hand: (z-0.5)/z becomes (1/z-0.5) z = -0.5 (z-2).
    holds("T = zpk(-1,[-2 -3],4)';\nassert(isequal(T.Z,{1}) && isequal(T.P,{[3;2]}) && T.K == -4)\nT = zpk(0.5,0,1,1)';\nassert(isequal(T.Z,{2}) && isempty(T.P{1}) && T.K == -0.5)\n");
}

#[test]
fn zpk_rational_expression_reference_examples() {
    assert_eq!(shown("s = zpk('s');\nsys = s/(s^2 + 2*s + 10)"), ["sys =\n \n         s\n  ---------------\n  (s^2 + 2s + 10)\n \nContinuous-time zero/pole/gain model."]);
    assert_eq!(
        shown("z = zpk('z',0.1);\nsys = (z - 1) / (z^2 - 1.85*z + 0.9)"),
        ["sys =\n \n         (z-1)\n  -------------------\n  (z^2 - 1.85z + 0.9)\n \nSample time: 0.1 seconds\nDiscrete-time zero/pole/gain model."]
    );
    let channel = |k: usize| format!("           {k} s\n   {}:  -----------\n       (s+1) (s-7)\n \n", if k % 2 == 0 { 1 } else { 2 });
    assert_eq!(
        shown("sys = series(zpk([2,4;3,5]),zpk(0,[-1 7],1))"),
        [format!("sys =\n \n  From input 1 to output...\n{}{}  From input 2 to output...\n{}{}Continuous-time zero/pole/gain model.", channel(2), channel(3), channel(4), channel(5))]
    );
}

#[test]
fn zpk_arithmetic_of_several_channels() {
    let models = "G = zpk({-3 [];1 []},{[-1 -2] -4;-5 [-1+1i -1-1i]},[1 2;3 4]); H = zpk({[] 2;[] []},{-1 -6;[] -2},[2 1;0 1]);\ng = tf(G); h = tf(H);\n";
    for op in ["#*@", "#+@", "#-@", "#^2", "#.'", "#'", "#*[1;2]", "zpk(-1,-2,3)*#", "series(#,@,2,1)", "parallel(#,@,1,2,2,1)"] {
        let (z, t) = (op.replace('#', "G").replace('@', "H"), op.replace('#', "g").replace('@', "h"));
        let t = t.replace("zpk(", "tf(").replace("tf(-1,-2,3)", "tf([3 3],[1 2])");
        holds(&format!("{models}equal({z},{t})\n{EQUAL}"));
    }
}

#[test]
fn zpk_responses_equal_those_of_tf() {
    // The same samples and values, and for the automatic times, the same final time.
    holds(&format!("{PAIR}for w = {{@step @impulse}}\n  [y,t] = w{{1}}(G); [v,r] = w{{1}}(g);\n  assert(numel(t) == numel(r) && norm(t-r) < 1e-10 && norm(y-v) < 1e-9)\nend\n"));
    holds(&format!("{PAIR}t = (0:0.01:3)'; u = sin(t);\nassert(norm(lsim(G,u,t)-lsim(g,u,t)) < 1e-12)\na = stepinfo(G); b = stepinfo(g);\nassert(abs(a.RiseTime-b.RiseTime) < 1e-9 && abs(a.SettlingTime-b.SettlingTime) < 1e-9)\n"));
    holds(&format!("{PAIR}w = logspace(-2,2,50);\n[m,p] = bode(G,w); [n,q] = bode(g,w);\nassert(max(abs(m(:)./n(:)-1)) < 1e-12 && max(abs(p(:)-q(:))) < 1e-10)\n[a,b] = nyquist(G,w); [c,d] = nyquist(g,w);\nassert(max(abs(a(:)-c(:))) < 1e-12 && max(abs(b(:)-d(:))) < 1e-12)\n"));
    holds(&format!("{PAIR}assert(abs(bandwidth(G)-bandwidth(g)) < 1e-12)\nL = zpk([],[0 -1 -1],1);\n[a,b,c,d] = margin(L); [e,f,k,l] = margin(tf(1,[1 2 1 0]));\nassert(norm([a b c d]-[e f k l]) < 1e-9 && abs(a-2) < 1e-12)\n"));
    // Discrete time, and several channels.
    holds("G = zpk(0.2,[0.5 0.8],1,0.1); g = tf(G);\nassert(norm(step(G)-step(g)) < 1e-12 && abs(bandwidth(G)-bandwidth(g)) < 1e-10)\nM = zpk({[] -1},{-2 [-3 -4]},[1 2]);\ny = step(M,0:0.1:1);\nassert(isequal(size(y),[11 1 2]) && norm(y(:,1,1)-(1-exp(-2*(0:0.1:1)'))/2) < 1e-14)\n");
}

#[test]
fn zpk_responses_use_the_given_roots() {
    // Eight equal poles, which are not found exactly from the coefficients: w and phase by hand.
    holds("G = zpk([],-ones(1,8),1);\n[m,p] = bode(G,[1 2]);\nassert(max(abs(squeeze(m)-[2;5].^-4)) < 1e-16 && max(abs(squeeze(p)+8*atand([1;2]))) < 1e-10)\n");
    holds("w = bandwidth(zpk([],-ones(1,8),1));\nassert(abs(w-sqrt(10^(3/80)-1)) < 1e-12)\n");
}

#[test]
fn zpk_plots() {
    // Together with a tf, and without an error.
    for plot in ["step(G,'r',tf(1,[1 2]))", "impulse(tf(1,[1 2]),G)", "lsim(G,ones(11,1),0:0.1:1)", "bode(G,tf(1,[1 2]))", "nyquist(G)", "margin(G)"] {
        let out = shown(&format!("G = zpk(-3,[-1 -2+1i -2-1i],2);\n{plot};"));
        assert!(out.is_empty(), "{plot}: {out:?}");
    }
}

// ---- state space -----------------------------------------------------------------------------

/// A model with two inputs, two outputs and a real, badly scaled A, and a check that a model has
/// the values of C (x I - A)^-1 B + D.
const STATES: &str = "A = [-1 200 0;0 -3 0.01;0 -50 -2]; B = [1 0;0 2;1 1]; C = [1 0 3;0 1 0]; D = [0 1;0 0];\nG = ss(A,B,C,D);\n";
const SAME_VALUES: &str = "function same(H,A,B,C,D,tol)\n  for x = [0.3 2i -1.5+0.7i 40-10i]\n    v = C*((x*eye(size(A,1))-A)\\B)+D;\n    assert(norm(evalfr(H,x)-v) <= tol*norm(v))\n  end\nend\n";

#[test]
fn ss_display_reference_examples() {
    assert_eq!(
        shown("sys = ss([-1.5,-2;1,0],[0.5;0],[0,1],0)"),
        ["sys =\n \n  A = \n         x1    x2\n   x1  -1.5    -2\n   x2     1     0\n \n  B = \n        u1\n   x1  0.5\n   x2    0\n \n  C = \n       x1  x2\n   y1   0   1\n \n  D = \n       u1\n   y1   0\n \nContinuous-time state-space model."]
    );
    assert_eq!(
        shown("sys = ss([-7,0;0,-10],[5,0;0,2],[1,-4;-4,0.5],[0,-2;2,0],0.2)"),
        ["sys =\n \n  A = \n        x1   x2\n   x1   -7    0\n   x2    0  -10\n \n  B = \n       u1  u2\n   x1   5   0\n   x2   0   2\n \n  C = \n        x1   x2\n   y1    1   -4\n   y2   -4  0.5\n \n  D = \n       u1  u2\n   y1   0  -2\n   y2   2   0\n \nSample time: 0.2 seconds\nDiscrete-time state-space model."]
    );
    assert_eq!(shown("sys1 = ss([2,4;3,5])"), ["sys1 =\n \n  D = \n       u1  u2\n   y1   2   4\n   y2   3   5\n \nStatic gain."]);
    // Four significant digits, and D = 0 stands for a matrix of zeros.
    let out = shown("J = [8 -3 -3; -3 8 -3; -3 -3 8]; sys = ss(-J\\(0.2*eye(3)),inv(J),eye(3),0)");
    assert!(out[0].contains("  A = \n             x1        x2        x3\n   x1  -0.04545  -0.02727  -0.02727\n"), "{out:?}");
    assert!(out[0].contains("  D = \n       u1  u2  u3\n   y1   0   0   0\n   y2   0   0   0\n   y3   0   0   0\n"), "{out:?}");
}

#[test]
fn ss_display_of_wide_and_empty_models() {
    let out = shown("G = ss(-eye(12),ones(12,1),123.25*ones(1,12),0)");
    assert!(out[0].lines().all(|l| l.len() <= 80), "{out:?}");
    // The columns that do not fit follow below, and the names have the width of the longest.
    let c = out[0].split("  C = \n").nth(1).unwrap();
    let row = "  123.2";
    let expected = format!("     {}    x10\n   y1{}\n \n         x11    x12\n   y1{}\n", (1..=9).map(|i| format!("     x{i}")).collect::<String>(), row.repeat(10), row.repeat(2));
    assert!(c.starts_with(&expected), "{c}");
    assert!(out[0].contains("\n   x9    1\n   x10   1\n"), "{out:?}");
    assert_eq!(shown("G = ss()"), ["G =\n \n  Empty state-space model."]);
    // As in the case `ss_display`, recorded in MATLAB R2026b.
    let out = shown("G = ss(1+2i,1,1,0)");
    assert!(out[0].contains("         x1\n   x1  1+2i\n"), "{out:?}");
}

#[test]
fn ss_class_and_properties() {
    holds("G = ss([0 1;-5 -2],[0;3],[0 1],0,0.25);\nassert(strcmp(class(G),'ss') && isa(G,'lti') && ~isa(G,'tf') && isequal(G.A,[0 1;-5 -2]) && isequal(G.b,[0;3]) && isequal(G.C,[0 1]) && G.d == 0 && G.Ts == 0.25)\n");
    holds("[a,b,c,d,Ts] = ssdata(ss(1,2,3,4,'Ts',0.5));\nassert(isequal([a b c d Ts],[1 2 3 4 0.5]))\n");
    holds("G = ss(-1,1,1,0);\nG.A = -3;\nset(G,'B',5,'Ts',0.1);\nassert(G.A == -3 && G.B == 5 && G.Ts == 0.1 && get(G,'c') == 1)\n");
    // The number of states can change when all the matrices are given together.
    holds("G = set(ss(-1,1,1,0),'A',-eye(2),'B',[1;1],'C',[1 1]);\nassert(order(G) == 2)\n");
    holds("G = ss(ones(2,3));\nassert(isstatic(G) && isequal(size(G),[2 3]) && isequal(size(G.A),[0 0]) && isequal(size(G.B),[0 3]) && isequal(size(G.C),[2 0]))\n");
    holds("G = ss(-1,1,1,0);\nassert(isproper(G) && issiso(G) && isreal(G) && isfinite(G) && isct(G) && ~isdt(G) && ~isstatic(G) && ~isempty(G) && isempty(ss()))\nassert(~isreal(ss(1i,1,1,0)) && ~isfinite(inv(ss(0))))\n");
    assert_eq!(shown("size(ss(-eye(5),ones(5,1),ones(2,5),0))"), ["State-space model with 2 outputs, 1 inputs, and 5 states.\n"]);
}

#[test]
fn ss_from_tf_reference_examples() {
    // The realizations that the reference pages of c2d and the guide on time delays print.
    holds("G = ss(tf([1,2],[1,4,2]));\nassert(isequal(G.A,[-4 -2;1 0]) && isequal(G.B,[2;0]) && isequal(G.C,[0.5 1]) && G.D == 0)\n");
    holds("G = ss(tf(2,[1 -0.95],0.1));\nassert(G.A == 0.95 && G.B == 2 && G.C == 1 && G.D == 0 && G.Ts == 0.1)\n");
    // Five states for two outputs with different denominators.
    holds("H = tf({[1 1];[1 0 3]},{[1 3 3 2];[1 1 1]});\nassert(order(ss(H)) == 5)\n");
    // The guide on conversions between model types.
    holds("[num,den] = tfdata(ss(0,1,1,0));\nassert(isequal(num,{[0 1]}) && isequal(den,{[1 0]}))\nassert(isequal(ssdata(ss(tf(ss(0,1,1,0)))),0))\n");
}

/// The matrices recorded from MATLAB in the difftest case `ss_conversions`.
#[test]
fn ss_from_tf_and_zpk_as_recorded() {
    for (model, a, b, c, d) in [
        ("tf([1 2],[1 3 4 5])", "[-3 -2 -1.25;2 0 0;0 2 0]", "[1;0;0]", "[0 0.5 0.5]", "0"),
        ("tf([1 0.5],[1 -1.2 0.5],0.1)", "[1.2 -0.5;1 0]", "[1;0]", "[1 0.5]", "0"),
        ("tf([2 3 4],[1 5 6])", "[-5 -3;2 0]", "[4;0]", "[-1.75 -1]", "2"),
        ("zpk(-3,[-1 -2],4)", "[-1 sqrt(2);0 -2]", "[0;4]", "[sqrt(2) 1]", "0"),
        ("zpk([],[-1+2i -1-2i -3],5)", "[-1 2 0;-2 -1 sqrt(0.5);0 0 -3]", "[0;0;2]", "[2.5*sqrt(0.5) 0 0]", "0"),
        ("tf({1;[1 2]},{[1 1];[1 3 2]})", "[-1 0 0;0 -3 -2;0 1 0]", "[1;2;0]", "[1 0 0;0 0.5 1]", "[0;0]"),
        ("tf({1 [1 2]},{[1 1] [1 3 2]})", "[-1 0 0;0 -3 -2;0 1 0]", "[1 0;0 2;0 0]", "[1 0.5 1]", "[0 0]"),
    ] {
        holds(&format!("G = ss({model});\nassert(norm(G.A-{a}) < 1e-15 && norm(G.B-{b}) < 1e-15 && norm(G.C-{c}) < 1e-15 && isequal(G.D,{d}))\n"));
    }
}

/// Compares what a script prints with what MATLAB R2026b printed for it: both files are in
/// `tests/data/control`. Numbers may differ by rounding errors.
fn prints_as_recorded(script: &str, recorded: &str) {
    let words = |line: &str| line.split_inclusive([' ', ',', ';', '[', ']', '(', ')']).map(str::to_string).collect::<Vec<_>>();
    let number = |word: &str| word.trim_end_matches([' ', ',', ';', '[', ']', '(', ')']).parse::<f64>().ok();
    let same = |x: &str, y: &str| {
        let (x, y) = (words(x), words(y));
        x.len() == y.len()
            && x.iter().zip(&y).all(|(x, y)| match (number(x), number(y)) {
                _ if x == y => true,
                (Some(x), Some(y)) => (x - y).abs() <= 1e-12 * (1.0 + x.abs().max(y.abs())),
                _ => false,
            })
    };
    let printed = shown(script).concat();
    let (ours, theirs): (Vec<&str>, Vec<&str>) = (printed.lines().collect(), recorded.lines().collect());
    let mut block = "";
    for (ours, theirs) in ours.iter().zip(&theirs) {
        block = if theirs.starts_with("===") { theirs } else { block };
        assert!(same(ours, theirs), "{block}\n  MatLivre {ours}\n  MATLAB   {theirs}");
    }
    assert_eq!(ours.len(), theirs.len());
}

#[test]
fn ss_realizations_as_recorded() {
    // Not there: zpk(-1,-1,1), where MATLAB gives B = C = 2^-27 instead of an exact zero.
    prints_as_recorded(include_str!("../data/control/ss_realizations.m"), include_str!("../data/control/ss_realizations.txt"));
}

#[test]
fn ss_channels_as_recorded() {
    prints_as_recorded(include_str!("../data/control/ss_channels.m"), include_str!("../data/control/ss_channels.txt"));
}

#[test]
fn ss_descriptor_models_as_recorded() {
    prints_as_recorded(include_str!("../data/control/ss_descriptor.m"), include_str!("../data/control/ss_descriptor.txt"));
    // Two dynamic models in an algebraic loop: the outputs of both are states.
    holds("warning('off','all');\nG = feedback(ss(-1,1,1,1),ss(-2,1,1,-1));\nassert(isequal(G.A,[-1 0 0 -1;0 -2 1 0;1 0 -1 -1;0 1 -1 -1]) && isequal(G.B,[1;0;1;0]) && isequal(G.C,[1 0 0 -1]) && G.D == 1 && isequal(G.E,diag([1 1 0 0])))\n");
}

#[test]
fn ss_conversions_keep_the_function() {
    // Real and complex zeros and poles, repeated, at the origin, large and small.
    for z in ["zpk([-1 -2+3i -2-3i],[-1+1i -1-1i -4 -5],3)", "zpk([-1 -2],[1i -1i],-2)", "zpk([1+1i 1-1i],[-3 -3 0],5)", "zpk([],[-1e5 -2e5 -1e5+3e5i -1e5-3e5i],1e18)", "zpk(-1,[-0.5+2i -0.5-2i],7)", "zpk([2i -2i -4 -5],[-1 -2 -6+1i -6-1i],1)", "zpk([1 2i],[3i -1+1i],2-1i)"] {
        holds(&format!("Z = {z};\nG = ss(Z); H = ss(tf(Z)); w = max(1,max(abs(Z.P{{1}})));\nassert(order(G) == numel(Z.P{{1}}) && order(H) == order(G))\nfor x = [0.3 2i -1.5+0.7i 4-1i]*w\n  v = evalfr(Z,x);\n  for r = [evalfr(G,x) evalfr(H,x) evalfr(zpk(G),x) evalfr(tf(G),x)]\n    assert(abs(r-v) <= 1e-11*abs(v))\n  end\nend\n"));
    }
    // The poles of a chain are those that were given.
    holds("p = [-1+1i;-1-1i;-4;-5;-5;-5];\nassert(norm(esort(pole(ss(zpk(-1,p,2))))-esort(p)) < 1e-14)\n");
    // Several channels.
    holds(&format!("{STATES}same(G,A,B,C,D,1e-14)\nsame(zpk(G),A,B,C,D,1e-11)\nsame(tf(G),A,B,C,D,1e-11)\nsame(ss(zpk(G)),A,B,C,D,1e-10)\nsame(ss(tf(G)),A,B,C,D,1e-10)\n{SAME_VALUES}"));
}

#[test]
fn ss_zeros_with_little_or_no_feedthrough() {
    holds("[z,k] = zero(ss(tf([2 -4],[1 5 6 7])));\nassert(abs(z-2) < 1e-13 && abs(k-2) < 1e-13)\n");
    // By hand: 1/(s+1) + d is zero at -1-1/d.
    holds("[z,k] = zero(ss(-1,1,1,1e-9));\nassert(abs(z+1+1e9) < 1e-3 && k == 1e-9)\n");
    // One zero is very far away, and the others keep their digits.
    holds("G = zpk([-1 -2 -3],[-4 -5 -6 -7],1); g = ss(G); g.D = 1e-9;\nz = zero(g);\nassert(numel(z) == 4 && norm(sort(z(abs(z) < 10))-[-3;-2;-1]) < 1e-6 && abs(max(abs(z))-1e9) < 100)\n");
    // A channel that is zero has no zeros or poles.
    holds("Z = zpk(ss(-1,[1 0],1,0));\nassert(isequal(Z.K,[1 0]) && isempty(Z.P{2}) && isequal(Z.P{1},-1))\n[z,k] = zero(ss(-1,0,1,0));\nassert(isempty(z) && k == 0)\n");
    // States that a channel does not see are not poles of it.
    holds("H = tf(ss(tf({1 1},{[1 1] [1 2]})));\nassert(isequal(H.den,{[1 1] [1 2]}) && isequal(H.num,{[0 1] [0 1]}))\n");
}

#[test]
fn ss_shares_states_between_channels() {
    // The same poles along a column, along a row, or in one channel only.
    for (den, states) in [("{[1 3 2];[1 3 2]}", 2), ("{[1 3 2] [1 3 2]}", 2), ("{[1 3 2] [1 4]}", 3), ("{[1 3 2] [1 3 2];[1 4] [1 4]}", 3), ("{[1 3 2] [1 4];[1 3 2] [1 4]}", 3)] {
        holds(&format!("den = {den}; num = cell(size(den));\nfor k = 1:numel(den), num{{k}} = [k 1]; end\nG = tf(num,den);\nfor g = {{ss(G), ss(zpk(G))}}\n  assert(order(g{{1}}) == {states})\n  for x = [0.3 2i 4-1i]\n    assert(norm(evalfr(g{{1}},x)-evalfr(G,x)) < 1e-13)\n  end\nend\n"));
    }
    holds("assert(order(ss(tf({0 1},{[1 1] 1}))) == 0)\n");
}

#[test]
fn ss_analysis() {
    holds("G = ss([0 1;-5 -2],[0;3],[1 0],0);\nassert(norm(pole(G)-[-1+2i;-1-2i]) < 1e-14 && abs(dcgain(G)-0.6) < 1e-15 && isstable(G))\n[wn,zeta] = damp(G);\nassert(norm(wn-sqrt(5)) < 1e-14 && norm(zeta-1/sqrt(5)) < 1e-14)\n");
    // At a pole: infinite, unless a zero cancels it or the channel does not have it.
    holds("assert(dcgain(ss(0,1,1,0)) == Inf && dcgain(ss(0,-1,1,0)) == -Inf && evalfr(ss(2,1,1,0),2) == Inf)\nassert(abs(dcgain(ss(tf([1 0],[1 1 0])))-1) < 1e-14)\nassert(isequal(dcgain(ss(tf({1 1},{[1 0] [1 2]}))),[Inf 0.5]))\n");
    holds("G = ss(0.5,1,1,0,0.1);\nassert(dcgain(G) == 2 && isstable(G) && ~isstable(ss(1.5,1,1,0,0.1)) && evalfr(G,Inf) == 0)\n");
    holds("assert(isequal(evalfr(ss([1 2;3 4]),5),[1 2;3 4]))\n");
}

#[test]
fn ss2ss_changes_the_states() {
    holds("T = [1 -2;3 5]; A = [0 1;-5 -2]; B = [0;3]; C = [1 0];\nG = ss2ss(ss(A,B,C,7,0.1),T);\nassert(norm(G.A-T*A/T) < 1e-14 && isequal(G.B,T*B) && norm(G.C-C/T) < 1e-15 && G.D == 7 && G.Ts == 0.1)\n");
    // Complex matrices, as in the reference page.
    holds("rng(0); A = randn(5)+1i*randn(5); B = randn(5,3); C = randn(2,5)+1i*randn(2,5);\nG = ss2ss(ss(A,B,C,0,.1),randn(5)+1i*randn(5));\nsame(G,A,B,C,0,1e-11)\nsame(zpk(G),A,B,C,0,1e-10)\nfunction same(H,A,B,C,D,tol)\n  for x = [0.3 2i 4-1i]\n    v = C*((x*eye(5)-A)\\B)+D;\n    assert(norm(evalfr(H,x)-v) <= tol*norm(v))\n  end\nend\n");
}

#[test]
fn ctrb_and_obsv_of_ss() {
    holds("A = [1 1; 4 -2]; B = [1 -1; 1 -1]; C = [-1 1; 1 -1];\nG = ss(A,B,C,0);\nassert(isequal(ctrb(G),ctrb(A,B)) && isequal(obsv(G),obsv(A,C)))\n");
}

#[test]
fn ss_refuses_wrong_input() {
    for (src, part) in [
        ("ss(1,2)", "Type \"help ss\""),
        ("ss([1 2],1,1,0)", "The \"A\" matrix must be square"),
        ("ss(eye(2),1,[1 1],0)", "\"A\" and \"B\" matrices must have the same number of rows"),
        ("ss(eye(2),[1;1],1,0)", "\"A\" and \"C\" matrices must have the same number of columns"),
        ("ss(1,1,1,[1 2])", "\"B\" and \"D\" matrices must have the same number of columns"),
        ("ss(1,1,1,[1;2])", "\"C\" and \"D\" matrices must have the same number of rows"),
        ("ss('a',1,1,0)", "Type \"help ss\""),
        ("ss({1})", "The \"D\" matrix must be a numeric array"),
        ("ss(1,1,1,0,-2)", "\"Ts\" property"),
        ("ss(1,1,1,0,'Variable','s')", "matches the identifier \"Variable\""),
        ("ss(1,1,1,0,'StateName',{'x','v'})", "must match the number of states"),
        ("ss(tf(1,[1 1]),'min')", "not supported yet"),
        ("G.foo", "class 'ss'"),
        ("G.Variable", "class 'ss'"),
        ("G.E = [1 2]", "must be square"),
        ("ssdata(ss(tf([1 0],1)))", "Improper state-space models"),
        ("ctrb(ss(tf([1 0],1)))", "Improper state-space models"),
        ("G.A = [1 2]", "must be square"),
        ("ss2ss(G,0)", "singular to working precision"),
        ("ss2ss(G,[1 2])", "square invertible matrix"),
        ("ss2ss(tf(1,[1 1]),1)", "cannot be used for models of class \"tf\""),
        ("ctrb(tf(1,[1 1]))", "cannot be used for models of class \"tf\""),
        ("ssdata(G,'cell')", "not supported yet"),
        ("ss(NaN,1,1,0)", "The \"A\" matrix must be a numeric array without Inf or NaN"),
        ("G.B = Inf", "The \"B\" matrix must be a numeric array without Inf or NaN"),
    ] {
        let out = shown(&format!("G = ss(-1,1,1,0);\n{src}"));
        assert!(out.len() == 1 && out[0].starts_with("Error: ") && out[0].contains(part), "{src}: {out:?}");
    }
}

#[test]
fn ss_does_not_get_in_the_way() {
    holds("ss = 3;\nassert(ss == 3)\n");
    holds("assert(ss(2) == 4)\nfunction y = ss(x)\n  y = 2*x;\nend\n");
}

#[test]
fn ss_arithmetic_puts_the_matrices_together() {
    // By hand, with the states of the first model first.
    let g = "G = ss(-1,2,3,4); H = ss(-5,6,7,8);\n";
    holds(&format!("{g}S = G+H;\nassert(isequal(S.A,[-1 0;0 -5]) && isequal(S.B,[2;6]) && isequal(S.C,[3 7]) && S.D == 12)\nS = G-H;\nassert(isequal(S.C,[3 -7]) && S.D == -4)\n"));
    holds(&format!("{g}P = G*H;\nassert(isequal(P.A,[-1 14;0 -5]) && isequal(P.B,[16;6]) && isequal(P.C,[3 28]) && P.D == 32)\nassert(isequal(ssdata(series(H,G)),P.A))\n"));
    holds(&format!("{g}I = inv(G);\nassert(isequal(I.A,[-1 2;3 4]) && isequal(I.B,[0;-1]) && isequal(I.C,[0 1]) && I.D == 0 && isequal(I.E,[1 0;0 0]))\nD = 1/G;\nassert(isequal(D.A,I.A) && isequal(D.B,I.B) && isequal(D.C,I.C) && D.D == 0 && isequal(D.E,I.E))\nT = G.';\nassert(isequal([T.A T.B T.C T.D],[-1 3 2 4]))\nT = G';\nassert(isequal([T.A T.B T.C T.D],[1 -3 2 4]))\nN = -G;\nassert(isequal([N.A N.B N.C N.D],[-1 2 -3 -4]))\n"));
    // x' = -x + u - 2 y and y = x.
    holds("F = feedback(ss(-1,1,1,0),2);\nassert(isequal([F.A F.B F.C F.D],[-3 1 1 0]))\nF = feedback(ss(-1,1,1,0),2,+1);\nassert(F.A == 1)\nF = feedback(ss(-1,1,1,0),ss(-2,1,1,0));\nassert(isequal(F.A,[-1 -1;1 -2]) && isequal(F.B,[1;0]) && isequal(F.C,[1 0]))\n");
    // A gain adds no states, and no zero is shown as -0.
    holds("G = 2*ss(-1,1,1,0)+3;\nassert(order(G) == 1 && G.C == 2 && G.D == 3)\nG = -ss(-1,1,[1 0]',0);\nassert(all(1./G.C ~= -Inf) && all(1./G.D ~= -Inf))\n");
}

#[test]
fn inverse_of_several_channels() {
    for class in ["tf", "zpk"] {
        // Four significant figures of the inverse, against the inverse of the values.
        holds(&format!("M = {class}(tf({{1 2;3 4}},{{[1 1] [1 0.5 4];[1 2] [1 3]}}));\nH = inv(M);\nassert(isa(H,'{class}') && isequal(size(H),[2 2]))\nfor x = [0.3 2i -1.5+0.7i 4-1i]\n  v = inv(evalfr(M,x));\n  assert(norm(evalfr(H,x)-v) < 1e-10*norm(v))\nend\nassert(norm(evalfr(H*M,1i)-eye(2)) < 1e-10)\n"));
        holds(&format!("H = inv({class}([1 2;3 4]));\nassert(isstatic(H) && norm(dcgain(H)-inv([1 2;3 4])) < 1e-15)\nassert(isequal(dcgain(inv({class}(eye(2)))),eye(2)))\n"));
        // Without an inverse, with the warning recorded from MATLAB.
        for m in ["tf(ones(2))", "zpk([],{-1 -1;-1 -1},ones(2))", "tf(0)"] {
            holds(&format!("lastwarn('');\nM = {class}({m}); H = inv(M);\n[~,id] = lastwarn;\nassert(strcmp(id,'Control:transformation:inv2') && isequal(size(H),size(M)) && all(all(isnan(evalfr(H,1)))))\n"));
        }
    }
    for (m, id) in [("1/tf(0)", "SingularRightDivision"), ("tf(1,[1 1])/zpk([],[],0)", "SingularRightDivision"), ("tf(0)\\1", "SingularLeftDivision"), ("[1 2;3 4]/tf(ones(2))", "SingularRightDivision")] {
        holds(&format!("lastwarn('');\nH = {m};\n[~,id] = lastwarn;\nassert(strcmp(id,'Control:combination:{id}') && all(all(isnan(evalfr(H,1)))))\n"));
    }
    for m in ["tf(0)^-1", "tf(ones(2))^-1", "zpk(1,2,0)^-2"] {
        holds(&format!("lastwarn('');\nH = {m};\n[~,id] = lastwarn;\nassert(strcmp(id,'Control:transformation:inv2') && all(all(isnan(evalfr(H,1)))))\n"));
    }
    holds("lastwarn('');\nH = feedback(zpk(-1),1);\nassert(~isempty(lastwarn) && H.K == Inf && isreal(H))\n");
    for m in ["1/ss(0)"] {
        holds(&format!("lastwarn('');\nH = {m};\nassert(~isempty(lastwarn) && isequal(abs(dcgain(H)),Inf(size(H))) && isreal(dcgain(H)))\n"));
    }
    holds("G = inv(tf([1 2],[1 3 4],0.1,'Variable','z^-1')*eye(2));\nassert(strcmp(G.Variable,'z^-1') && G.Ts == 0.1 && abs(evalfr(G(1,1),2)-(4+6+4)/(4+4)) < 1e-12)\n");
}

/// Defines `same(m,v)`, which checks the function `v(x)` of a model, and random models: G with
/// two outputs and three inputs, H to its right, F like G, K to close a loop around G, a square S
/// and g of one channel.
const RANDOM: &str = "rng(3); r = @(n,p,m) ss(randn(n)-n*eye(n),randn(n,m),randn(p,n),randn(p,m),TS);\nG = r(3,2,3); H = r(2,3,2); F = r(4,2,3); K = r(2,3,2); S = r(3,3,3); g = r(2,1,1);\nv = @(m) @(x) evalfr(m,x);\nG_ = v(G); H_ = v(H); F_ = v(F); K_ = v(K); S_ = v(S); g_ = v(g);\n";
const SAME_FUNCTION: &str = "function same(m,f)\n  assert(isa(m,'ss'))\n  for x = [0.3+0.1i 2i -1.5+0.7i 4-1i]\n    assert(norm(evalfr(m,x)-f(x)) <= 1e-10*max(1,norm(f(x))))\n  end\nend\n";

#[test]
fn ss_arithmetic_of_several_channels() {
    for ts in ["0", "0.1"] {
        for body in [
            "same(G+F,@(x) G_(x)+F_(x)); same(G-F,@(x) G_(x)-F_(x)); same(G+1,@(x) G_(x)+1); same(g+G,@(x) g_(x)+G_(x));",
            "same(G*H,@(x) G_(x)*H_(x)); same(g*G,@(x) g_(x)*G_(x)); same(G*g,@(x) g_(x)*G_(x)); same(H*g,@(x) g_(x)*H_(x)); same([1 2;3 4]*G,@(x) [1 2;3 4]*G_(x));",
            "same(inv(S),@(x) inv(S_(x))); same(G/S,@(x) G_(x)/S_(x)); same(S\\H,@(x) S_(x)\\H_(x));",
            "same(S^3,@(x) S_(x)^3); same(S^-2,@(x) inv(S_(x))^2); same(S^0,@(x) eye(3)); same(S^1,S_);\nassert(order(S^3) == 9)",
            "same(feedback(G,K),@(x) (eye(2)+G_(x)*K_(x))\\G_(x)); same(feedback(G,K,1),@(x) (eye(2)-G_(x)*K_(x))\\G_(x)); same(feedback(G,ones(3,2)),@(x) (eye(2)+G_(x)*ones(3,2))\\G_(x));",
            "same(G.',@(x) G_(x).');\nif G.Ts == 0, same(G',@(x) G_(-conj(x))'); else, same(G',@(x) G_(1/conj(x))'); end",
            "e = @(n,k) double((1:n)' == k);\nsame(series(H,G,[3 1],[2 1]),@(x) G_(x)*(e(3,2)*e(3,3)'+e(3,1)*e(3,1)')*H_(x));",
            "P = parallel(G,F,1,2,2,1);\nassert(isequal(size(P),[3 5]))\nsame(P,@(x) [subsref(G_(x),substruct('()',{[1 2],[2 3 1]})) zeros(2,2);zeros(1,5)]+[zeros(1,5);zeros(2,2) subsref(F_(x),substruct('()',{[1 2],[2 1 3]}))]);",
        ] {
            holds(&format!("{}{body}\n{SAME_FUNCTION}", RANDOM.replace("TS", ts)));
        }
    }
}

#[test]
fn ss_arithmetic_with_other_classes() {
    holds("s = ss(-1,1,1,0);\nfor m = {tf(1,[1 2]), zpk([],-2,1)}\n  for r = {s*m{1}, m{1}*s, s+m{1}, m{1}-s, feedback(m{1},s), series(m{1},s), parallel(s,m{1})}\n    assert(isa(r{1},'ss') && order(r{1}) == 2)\n  end\nend\nassert(order(s/tf([1 2],[1 3])) == 3)\nassert(abs(dcgain(s*tf(1,[1 2]))-0.5) < 1e-15)\n");
    // Sample times are those of the dynamic model, as for tf.
    holds("G = ss(0.5,1,1,0,0.1);\na = 2*G; b = G+ss(3); c = G*ss(0.5,1,1,0,-1);\nassert(a.Ts == 0.1 && b.Ts == 0.1 && c.Ts == 0.1)\n");
}

#[test]
fn ss_time_responses_against_formulas() {
    holds("t = 0:0.05:5;\n[y,tout,x] = step(ss([0 1;-10 -2],[0;4],[1 0],0),t);\nassert(isequal(size(y),[101 1]) && isequal(size(x),[101 2]) && isequal(tout,t'))\nt = t';\ny1 = 0.4*(1-exp(-t).*(cos(3*t)+sin(3*t)/3));\nassert(max(abs(y-y1)) < 1e-13 && max(abs(x(:,1)-y1)) < 1e-13 && max(abs(x(:,2)-4/3*exp(-t).*sin(3*t))) < 1e-13)\n");
    // The states of an impulse start at B, and those of several inputs are pages.
    holds("t = (0:0.1:2)';\n[y,~,x] = impulse(ss(-1,[1 2],[3;4],5*ones(2)),t);\nassert(isequal(size(y),[21 2 2]) && isequal(size(x),[21 1 2]) && x(1,1,2) == 2 && max(abs(y(:,2,2)-8*exp(-t))) < 1e-13)\n");
    holds("t = (0:0.1:2)';\ny = step(ss([1 2;3 4]),t);\nassert(isequal(y(:,2,1),3*ones(21,1)))\n[y,t,x] = step(ss(5),0:2);\nassert(isequal(y,[5;5;5]) && isequal(size(x),[3 0]))\n");
    // The input is applied at t = 0 for a vector, and at the first time for a range.
    holds("G = ss(-1,1,1,0);\nt = (2:0.5:6)';\nassert(max(abs(step(G,t)-(1-exp(-t)))) < 1e-13 && max(abs(impulse(G,t)-exp(-t))) < 1e-13)\n[y,t] = step(G,[2 6]);\nassert(t(1) == 2 && y(1) == 0 && max(abs(y-(1-exp(2-t)))) < 1e-12)\n");
    // Inputs, states and poles of very different sizes.
    holds("t = (0:0.1:4)';\ny = squeeze(step(ss(-1,[1e12 1e-9],1,0),t));\nassert(max(max(abs(y./[1e12 1e-9]-(1-exp(-t))))) < 1e-14)\nG = ss2ss(ss([0 1;-10 -2],[0;4],[1 0],0),diag([1e8 1e-6]));\nassert(max(abs(step(G,t)-0.4*(1-exp(-t).*(cos(3*t)+sin(3*t)/3)))) < 1e-13)\ny = step(ss(-1,1,1,0)*ss(-2,1e15,1e-3,0),t);\nassert(max(abs(y/1e12-(0.5-exp(-t)+exp(-2*t)/2))) < 1e-11)\n");
}

#[test]
fn ss_discrete_responses() {
    holds("G = ss(0.5,1,1,0,0.1);\n[y,t] = step(G,1);\nk = (0:10)';\nassert(max(abs(t-0.1*k)) < 1e-12 && max(abs(y-2*(1-0.5.^k))) < 1e-14)\n");
    holds("G = ss(0.5,1,1,0,0.1);\nassert(max(abs(impulse(G,0:0.1:0.4)-[0;10;5;2.5;1.25])) < 1e-12 && max(abs(step(G,0.3:0.1:0.5)-[1.75;1.875;1.9375])) < 1e-12)\nassert(isequal(initial(ss(0.5,1,3,0,1),2,0:3),[6;3;1.5;0.75]) && isequal(initial(ss(0.5,1,3,0,1),2,2:4),[1.5;0.75;0.375]))\n");
}

#[test]
fn initial_against_formulas() {
    // The response of the state itself, e^(A t) x0.
    holds("A = [-0.5572 -0.7814;0.7814 0]; C = [1.9691 6.4493]; x0 = [1;0];\n[y,t,x] = initial(ss(A,[],C,[]),x0);\nassert(isequal(size(y),[numel(t) 1]) && isequal(size(x),[numel(t) 2]) && t(1) == 0 && isequal(x(1,:),x0'))\nfor k = [2 50 numel(t)]\n  w = expm(A*t(k))*x0;\n  assert(norm(x(k,:)'-w) < 1e-12 && abs(y(k)-C*w) < 1e-11)\nend\n");
    // D and B do not matter, there is one page, and the state is that at t = 0 for a vector.
    holds("t = (1:0.5:4)';\ny = initial(ss(-2,[1 2 3],[1;5],ones(2,3)),3,t);\nassert(isequal(size(y),[7 2]) && max(abs(y(:,2)-15*exp(-2*t))) < 1e-13)\n[y,t] = initial(ss(-1,1,1,0),2,[1 3]);\nassert(y(1) == 2 && t(1) == 1 && abs(t(end)-2.98) < 1e-12 && abs(y(end)-2*exp(-1.98)) < 1e-13)\n[~,t] = initial(ss(-1,1,1,0),2,3);\nassert(t(1) == 0 && abs(t(end)-3) < 1e-12)\n");
}

#[test]
fn ss_lsim() {
    holds("G = ss(-1,1,1,0);\nt = (0:0.1:3)';\n[y,tout,x] = lsim(G,t,t,2);\nassert(max(abs(y-(t-1+3*exp(-t)))) < 1e-13 && isequal(x,y) && isequal(tout,t))\nassert(isequal(lsim(G,t,t),lsim(G,t,t,0)) && max(abs(lsim(G,ones(1,31),t,1,'zoh')-1)) < 1e-14)\n");
    // One input with jumps, which is held, next to a smooth one.
    holds("G = ss(-1,[1 1],1,[0 2]);\nt = (0:0.1:3)'; u = [t t >= 1];\ny = lsim(G,u,t);\nassert(max(abs(y-lsim(tf(G),u,t))) < 1e-13)\nw = 1-exp(-(t-1)); w(t < 1) = 0;\nassert(max(abs(y-(t-1+exp(-t))-w-2*(t >= 1))) < 1e-12)\n");
    holds("A = [0.5 0.1;-0.2 0.8]; B = [1;2]; C = [1 -1]; x = [1;1]; u = [1 0 2 -1];\n[y,~,xs] = lsim(ss(A,B,C,3,0.1),u,0:0.1:0.3,x);\nfor k = 1:4\n  assert(abs(y(k)-C*x-3*u(k)) < 1e-14 && norm(xs(k,:)'-x) < 1e-14)\n  x = A*x+B*u(k);\nend\n");
}

#[test]
fn ss_stepinfo() {
    holds("T = tf({[1 5 5] 1;[2 1] 4},{[1 1.65 5 6.5 2] [1 1];[1 1 3] [1 2 5]});\na = stepinfo(ss(T)); b = stepinfo(T);\nassert(isequal(size(a),[2 2]))\nfor k = 1:4\n  assert(abs(a(k).RiseTime-b(k).RiseTime) < 1e-2 && abs(a(k).Peak-b(k).Peak) < 1e-3 && abs(a(k).SettlingTime-b(k).SettlingTime) < 0.05)\nend\n");
}

#[test]
fn ss_frequency_responses() {
    holds("w = [0 0.1 1 10 100];\n[mag,phase,wout] = bode(ss(-1,1,1,0),w);\nassert(isequal(size(mag),[1 1 5]) && isequal(wout,w') && max(abs(squeeze(mag)-1./sqrt(1+w'.^2))) < 1e-15 && max(abs(squeeze(phase)+atand(w'))) < 1e-12)\n");
    // Several channels against the matrices, also with complex ones.
    for z in ["0", "1i"] {
        holds(&format!("rng(5); n = 7; A = randn(n)+{z}*randn(n)-2*eye(n); B = randn(n,2); C = randn(3,n)+{z}*randn(3,n); D = randn(3,2);\nw = [0 0.3 2 50];\n[re,im] = nyquist(ss(A,B,C,D),w);\nfor k = 1:4\n  assert(norm(re(:,:,k)+1i*im(:,:,k)-C*((1i*w(k)*eye(n)-A)\\B)-D) < 1e-12)\nend\n"));
    }
    // On a pole: infinite, except for a channel that does not have it.
    holds("m = squeeze(bode(ss([0 1;-4 0],[0;1],[1 0],0),[1 2 3]))';\nassert(max(abs(m([1 3])-[1/3 0.2])) < 1e-15 && m(2) == Inf)\n[m,p] = bode(ss([-1 0;0 0],[1;1],[1 0;0 1],0),[0 1]);\nassert(m(1,1,1) == 1 && m(2,1,1) == Inf && abs(p(2,1,2)+90) < 1e-12)\n");
    // The turn of the phase, and discrete time up to the Nyquist frequency.
    holds("T = tf(1,[1 6 11 6]);\n[~,p] = bode(ss(T),[1 1000]); [~,q] = bode(T,[1 1000]);\nassert(max(abs(p-q)) < 1e-9 && p(2) < -260)\nT = tf([0.04798 0.0464],[1 -1.81 0.9048],0.1);\n[m,p,w] = bode(ss(T)); [m2,p2] = bode(T,w);\nassert(abs(w(end)-10*pi) < 1e-9 && max(abs(m-m2)./m2) < 1e-10 && max(abs(p-p2)) < 1e-8)\n");
    holds("assert(abs(bandwidth(ss(-1,1,1,0))-sqrt(10^0.3-1)) < 1e-12 && bandwidth(ss(3)) == Inf)\n");
}

#[test]
fn ss_margins() {
    holds("[gm,pm,wg,wp] = margin(ss(tf(10,[1 6 11 6]))*2);\n[g2,p2,v,q] = margin(tf(20,[1 6 11 6]));\nassert(max(abs([gm pm wg wp]-[g2 p2 v q])) < 1e-9 && abs(gm-3) < 1e-9)\n");
    // The closed loop is unstable, and one whose loop is algebraic.
    assert_eq!(shown("margin(ss(tf(100,[1 6 11 6])));").len(), shown("margin(tf(100,[1 6 11 6]));").len());
    holds("[gm,pm] = margin(ss(-1,2,1,-1));\n[g2,p2] = margin(tf([-1 1],[1 1]));\nassert(isequaln(gm,g2) && isequaln(pm,p2))\n");
}

#[test]
fn ss_plots() {
    for plot in ["step(G,'r',tf(1,[1 2]),zpk([],-1,1))", "impulse(tf(1,[1 2]),G)", "lsim(G,ones(11,1),0:0.1:1,[1;1])", "bode(G,tf(1,[1 2]))", "nyquist(G)", "nyquist(ss(-1+1i,1,1,0))", "margin(G)", "step(ss(G.A,eye(2),eye(2),0))"] {
        let out = shown(&format!("G = ss([0 1;-5 -2],[0;3],[1 0],0);\n{plot};"));
        assert!(out.is_empty(), "{plot}: {out:?}");
    }
    let out = shown("G = ss([0 1;-5 -2],[0;3],[1 0],0);\ninitial(G,'r--',ss(-eye(2),[],[1 1],[]),'b',[1;0],4);\nax = gca;\nassert(strcmp(ax.Title.String,'Response to Initial Conditions') && strcmp(ax.XLabel.String,'Time (seconds)') && numel(ax.Children) == 4)\ninitial(ss(-1,[1 1],[1;2],0),1);\nassert(numel(findobj(gcf,'Type','axes')) == 2)\n");
    assert!(out.is_empty(), "{out:?}");
}

#[test]
fn ss_arithmetic_and_responses_refuse_wrong_input() {
    for (src, part) in [
        ("G+ss(ones(2))+ss(ones(3))", "I/O dimensions must agree"),
        ("ss(ones(2,3))*ss(ones(2,3))", "I/O dimensions must agree"),
        ("G+ss(1,1,1,0,0.1)", "Sampling times must agree"),
        ("G+'a'", "Variables of type \"char\" cannot be combined"),
        ("inv(ss([1 2]))", "as many inputs as outputs"),
        ("G^0.5", "must be a scalar integer"),
        ("G^1e6", "too large"),
        ("ss([1 2])^2", "same number of inputs and outputs"),
        ("step(G+tf([1 0 0],[1 1]),1)", "improper (non-causal)"),
        ("lsim(ss(tf([1 0],1)),0:2,0:2)", "improper (non-causal)"),
        ("initial(ss(tf([1 0],1))*G*G,[1 2 3 4],1)", "E matrix is invertible"),
        ("feedback(G,ss(ones(2)))", "compatible I/O sizes"),
        ("feedback(G,1,1,1)", "not supported yet"),
        ("initial(G)", "XINIT is required"),
        ("initial(G,[1 2])", "match the number of states"),
        ("initial(tf(1,[1 1]),1)", "state-space models"),
        ("lsim(G,0:2,0:2,[1 2])", "match the number of states"),
        ("step(ss(1i,1,1,0))", "complex"),
        ("step(ss(NaN,1,1,0),1)", "without Inf or NaN"),
        ("bode(ss(NaN,1,1,0))", "without Inf or NaN"),
        ("step(ss(0.5,1,1,0,0.1),0:0.2:1)", "must match the sample time"),
        ("bandwidth(ss(ones(2)))", "must be a SISO model"),
        ("zero(ss(-1,[NaN 1],1,[0 0]))", "without Inf or NaN"),
        ("margin(ss(ones(2)))", "requires a SISO model"),
    ] {
        let out = shown(&format!("G = ss(-1,1,1,0);\n{src};"));
        assert!(out.len() == 1 && out[0].starts_with("Error: ") && out[0].contains(part), "{src}: {out:?}");
    }
}

/// The values of a model at some points, and what they must be.
const AT: &str = "function at(H,f)\n  for x = [0.3+0.1i 2i -1.5+0.7i 4-1i]\n    assert(norm(evalfr(H,x)-f(x)) <= 1e-11*max(1,norm(f(x))))\n  end\nend\n";

#[test]
fn descriptor_display_as_recorded() {
    let out = shown("si = inv(ss(-2,1,1,1))");
    assert!(out[0].contains("  A = \n       x1  x2\n   x1  -2   1\n   x2   1   1\n \n  B = \n       u1\n   x1   0\n   x2  -1\n"), "{out:?}");
    assert!(out[0].contains("  D = \n       u1\n   y1   0\n \n  E = \n       x1  x2\n   x1   1   0\n   x2   0   0\n \nContinuous-time"), "{out:?}");
}

#[test]
fn improper_models_in_state_space() {
    // Every way to ask for the values, the zeros and the poles.
    for z in ["zpk([1 2],3,1)", "zpk([-1 -2+3i -2-3i 5],[-3 -4],-2)", "zpk([0 0 0],[],4)", "zpk([-1 -2 -3],[1i -1i],3,0.1)", "zpk([1i 2 3],1+1i,2-1i)", "zpk(-3,[],2)"] {
        holds(&format!("Z = {z};\nfor g = {{ss(Z), ss(tf(Z))}}\n  G = g{{1}};\n  assert(order(G) == numel(Z.Z{{1}})+1 && ~isproper(G) && ~isempty(G.E))\n  f = @(x) evalfr(Z,x);\n  at(G,f); at(zpk(G),f); at(tf(G),f);\n  assert(norm(esort(pole(G))-esort(Z.P{{1}}(:))) < 1e-12 && abs(evalfr(G,Inf)) == Inf)\n  [z,k] = zero(G);\n  assert(numel(z) == numel(Z.Z{{1}}) && norm(poly(z)-poly(Z.Z{{1}})) < 1e-10 && abs(k-Z.K) < 1e-13)\nend\n{AT}"));
    }
    // One channel is a derivative, and the others keep their own states.
    holds(&format!("M = tf({{[1 0] 1;0 [1 2]}},{{1 [1 1];1 [1 3]}});\nG = ss(M);\nassert(order(G) == 4 && ~isproper(G))\nat(G,@(x) evalfr(M,x))\nZ = zpk(G);\nassert(isequal(Z.P,{{zeros(0,1) -1;zeros(0,1) -3}}) && isequal(Z.K,[1 1;0 1]))\nassert(norm(dcgain(G)-[0 1;0 2/3]) < 1e-15 && isequal(evalfr(G,Inf),Inf(2)))\n{AT}"));
}

#[test]
fn descriptor_models_combine() {
    let g = "s = ss(tf([1 0],1)); G = ss([-1 2;0 -3],[1;1],[1 1],0); g = @(x) evalfr(G,x);\n";
    for (model, value) in [
        ("G+tf([1 0 0],[1 1])", "g(x)+x^2/(x+1)"),
        ("inv(G)", "1/g(x)"),
        ("s*G", "x*g(x)"),
        ("G*s-3", "x*g(x)-3"),
        ("s^3", "x^3"),
        ("G/G", "1"),
        ("inv(inv(G))", "g(x)"),
        ("s.'", "x"),
        ("(s*s*G)'", "x^2*g(-x)"),
        ("feedback(s*G,2)", "x*g(x)/(1+2*x*g(x))"),
        ("feedback(G,s)", "g(x)/(1+x*g(x))"),
        ("feedback(ss(-1,1,1,1),-1)", "-(x+2)"),
        ("feedback(ss(-1,1,1,1),1,1)", "-(x+2)"),
        ("series(s,G)+parallel(s,G)", "x*g(x)+x+g(x)"),
        ("ss2ss(s,[1 2;3 4])", "x"),
        ("[s G]", "[x g(x)]"),
        ("append(G,s)", "[g(x) 0;0 x]"),
        ("changed(append(G,s),G)", "[g(x) g(x);0 x]"),
        ("changed(append(G,G),s)", "[g(x) x;0 g(x)]"),
        ("s*[G;1]*[1 s]", "x*[g(x);1]*[1 x]"),
    ] {
        holds(&format!("{g}at({model},@(x) {value})\nfunction M = changed(M,H)\n  M(1,2) = H;\nend\n{AT}"));
    }
    // A delay of one sample, whose conjugate is an advance.
    holds(&format!("G = ss(0,1,1,0,0.1);\nat(G',@(x) x)\nat(G*G',@(x) 1)\nat((G*ss(0.5,1,2,1,0.1))',@(x) x*(1+2/(1/x-0.5)))\nassert(isproper(G*G') && isempty(pole(G')))\n{AT}"));
}

#[test]
fn proper_descriptor_models_respond() {
    // E can be inverted: the states are the same.
    holds("G = ss([0 1;-10 -2],[0;4],[1 0],0);\nE = [2 1;1 3];\nH = ss(E*G.A,E*G.B,G.C,0); H.E = E;\nt = (0:0.1:3)';\n[y,~,x] = step(G,t); [yh,~,xh] = step(H,t);\nassert(max(abs(y-yh)) < 1e-13 && max(max(abs(x-xh))) < 1e-13)\nassert(max(abs(initial(G,[1;2],t)-initial(H,[1;2],t))) < 1e-13)\n[a,b,c,d] = ssdata(H);\nassert(norm(a-G.A) < 1e-14 && norm(b-G.B) < 1e-14 && norm(ctrb(H)-ctrb(G)) < 1e-13)\nassert(norm(pole(H)-pole(G)) < 1e-13)\n");
    // E is singular, but the derivatives cancel.
    holds("G = ss(-1,2,3,4); H = inv(inv(G)); t = (0:0.1:3)';\nassert(order(H) == 3 && isproper(H) && isstable(H) && norm(pole(H)+1) < 1e-15)\nassert(max(abs(step(G,t)-step(H,t))) < 1e-14 && max(abs(lsim(G,sin(t),t)-lsim(H,sin(t),t))) < 1e-14)\nassert(norm(squeeze(bode(G,[0.1 1 10])-bode(H,[0.1 1 10]))) < 1e-14)\n");
    // The frequency response of a derivative.
    holds("[m,p] = bode(ss(tf([1 0 0],[1 1])),[0.5 2 30]);\nw = [0.5;2;30];\nassert(max(abs(squeeze(m)-w.^2./sqrt(1+w.^2))) < 1e-13 && max(abs(squeeze(p)-(180-atand(w)))) < 1e-12)\n");
    // Properties.
    holds("G = ss(-1,1,1,0);\nassert(isempty(G.E) && isempty(get(G,'E')))\nG.E = 2;\nassert(G.E == 2 && dcgain(G) == 1 && pole(G) == -0.5)\nG.E = 1;\nassert(G.E == 1 && pole(G) == -1)\n");
}

#[test]
fn warnings_of_descriptor_models() {
    holds("lastwarn('');\nG = inv(ss(-1,1,1,0));\nassert(isempty(lastwarn))\n");
    for (model, id) in [("inv(ss([1 2;2 4]))", "Control:transformation:inv2"), ("feedback(ss(-1,1,1,1),-1)", "Control:combination:SingularAlgebraicLoop"), ("feedback(ss(-1),1)", "Control:combination:SingularAlgebraicLoop")] {
        holds(&format!("warning('off','all'); lastwarn('');\nG = {model};\n[~,id] = lastwarn;\nassert(strcmp(id,'{id}'))\n")) ;
    }
}

// ---- channels --------------------------------------------------------------------------------

/// A model with two outputs and three inputs in each of the classes, and `same(m,v)`, which checks
/// the values of a model against the matrix function `v(x)`.
const CHANNELS: &str = "M = tf({1 [1 3] 2;[1 0] 5 [2 1]},{[1 1] [1 0.5 4] 1;[1 2] [1 3 2] [1 2]});\nmodels = {M, zpk(M), ss(M)};\nM_ = @(x) evalfr(M,x);\n";
const SAME_CHANNELS: &str = "function same(m,f)\n  for x = [0.3+0.1i 2i -1.5+0.7i 4-1i]\n    v = f(x);\n    assert(isequal(size(m),size(v)) && norm(evalfr(m,x)-v) <= 1e-12*max(1,norm(v)))\n  end\nend\nfunction v = part(v,i,j)\n  v = v(i,j);\nend\n";

#[test]
fn channels_are_read_by_output_and_input() {
    for (subscripts, wanted) in [
        ("1,1", "1,1"),
        ("1,2", "1,2"),
        ("2,3", "2,3"),
        ("end,1", "2,1"),
        ("end,end", "2,3"),
        ("1,end-1", "1,2"),
        (":,2", "1:2,2"),
        ("2,:", "2,1:3"),
        (":,:", "1:2,1:3"),
        ("[2 1],[3 1]", "[2 1],[3 1]"),
        ("1,[2 2]", "1,[2 2]"),
        ("logical([0 1]),logical([1 0 1])", "2,[1 3]"),
        ("1,2,1", "1,2"),
    ] {
        holds(&format!("{CHANNELS}for k = 1:3\n  G = models{{k}};\n  P = G({subscripts});\n  assert(strcmp(class(P),class(G)))\n  same(P,@(x) part(M_(x),{wanted}))\nend\n{SAME_CHANNELS}"));
    }
}

#[test]
fn channels_keep_the_rest_of_the_model() {
    holds("M = tf({1 2},{[1 -0.5] [1 0.1 0]},0.1,'Variable','z^-1');\nP = M(1,2);\nassert(P.Ts == 0.1 && strcmp(P.Variable,'z^-1') && isequal(M(1,2).Denominator,M.Denominator(2)))\nassert(isequal(size(M),[1 2]) && order(M(1,1)) == 1)\n");
    // An ss keeps all its states.
    holds("G = ss([1 2;3 4],[5 6;7 8],[1 0;0 1],[9 10;11 12],0.5);\nP = G(2,1);\nassert(isequal(P.A,G.A) && isequal(P.B,[5;7]) && isequal(P.C,[0 1]) && P.D == 11 && P.Ts == 0.5)\nassert(isequal(subsref(G,substruct('()',{2,1})).B,[5;7]))\n");
    // One subscript is enough for one channel, and none gives the whole model.
    holds("G = tf(1,[1 2]);\nassert(isequal(G(1).den,G.den) && isequal(G(1,1).den,G.den) && isequal(G(end).den,G.den) && isequal(G().den,G.den))\n");
    // Without channels.
    holds("M = tf({1 2},[1 1]);\nfor m = {M, zpk(M), ss(M)}\n  P = m{1}(1,[]);\n  assert(isequal(size(P),[1 0]) && isempty(P))\nend\n");
}

#[test]
fn models_side_by_side_and_one_above_the_other() {
    let cases = [
        ("[G G]", "[M_(x) M_(x)]"),
        ("[G; G]", "[M_(x); M_(x)]"),
        ("[G(:,1) [3;4] G]", "[part(M_(x),1:2,1) [3;4] M_(x)]"),
        ("[G(1,:); 1 2 3; G]", "[part(M_(x),1,1:3); 1 2 3; M_(x)]"),
        ("[G(1,1) G(1,2); G(2,1) G(2,2)]", "part(M_(x),1:2,1:2)"),
        ("[[] G []]", "M_(x)"),
        ("[G; []]", "M_(x)"),
        ("horzcat(G,G,G)", "[M_(x) M_(x) M_(x)]"),
        ("vertcat(G,G)", "[M_(x); M_(x)]"),
        ("cat(1,G,G)", "[M_(x); M_(x)]"),
    ];
    for (joined, wanted) in cases {
        holds(&format!("{CHANNELS}for k = 1:3\n  G = models{{k}};\n  P = {joined};\n  assert(strcmp(class(P),class(G)))\n  same(P,@(x) {wanted})\nend\n{SAME_CHANNELS}"));
    }
}

#[test]
fn concatenation_puts_the_matrices_together() {
    let g = "G = ss(-1,2,3,4); H = ss(-5,6,7,8);\n";
    holds(&format!("{g}P = [G H];\nassert(isequal(P.A,[-1 0;0 -5]) && isequal(P.B,[2 0;0 6]) && isequal(P.C,[3 7]) && isequal(P.D,[4 8]))\n"));
    holds(&format!("{g}P = [G; H];\nassert(isequal(P.A,[-1 0;0 -5]) && isequal(P.B,[2;6]) && isequal(P.C,[3 0;0 7]) && isequal(P.D,[4;8]))\n"));
    holds(&format!("{g}P = [G 1i; 9 H];\nassert(order(P) == 2 && isequal(P.D,[4 1i;9 8]) && isequal(P.B,[2 0;0 6]))\n"));
    // The coefficients and the roots are taken as they are.
    holds("P = [tf([1 2],[1 3 4]) 5; tf(1,[1 0]) 6];\nassert(isequal(P.num,{[0 1 2] 5;[0 1] 6}) && isequal(P.den,{[1 3 4] 1;[1 0] 1}))\n");
    holds("P = [zpk(1,[2 3],4); zpk([],5,6)];\nassert(isequal(P.Z,{1;zeros(0,1)}) && isequal(P.P,{[2;3];5}) && isequal(P.K,[4;6]))\n");
}

#[test]
fn concatenation_of_different_classes() {
    holds("t = tf(1,[1 1]); z = zpk([],-2,1); s = ss(-3,1,1,0);\nassert(isa([t z],'zpk') && isa([z;t],'zpk') && isa([t s],'ss') && isa([s;z],'ss') && isa([t z s],'ss') && isa([t 1],'tf'))\nP = [t z s 7];\nassert(order(P) == 3 && norm(dcgain(P)-[1 1/2 1/3 7]) < 1e-15)\n");
    // The sample time and the variable are those of the dynamic models.
    holds("D = tf(1,[1 0.5],0.1);\na = [3 D]; b = [D; tf(1,[1 2],-1)]; c = [1 2 zpk(D)]; d = [ss(1) ss(D)];\nassert(a.Ts == 0.1 && b.Ts == 0.1 && c.Ts == 0.1 && d.Ts == 0.1 && strcmp(a.Variable,'z'))\ne = [D tf(1,[1 2],0.1,'Variable','z^-1')];\nassert(strcmp(e.Variable,'z^-1'))\n");
    // Like `[]`, a model without inputs and outputs fits anywhere, and its class counts (MATLAB R2026b).
    holds("G = tf({1 2;3 4},[1 1]);\nfor e = {tf, zpk, ss}\n  for P = {[e{1} G], [G e{1}], [e{1}; G], [G; e{1}]}\n    assert(strcmp(class(P{1}),class(e{1})) && isequal(size(P{1}),[2 2]) && norm(dcgain(P{1})-[1 2;3 4]) < 1e-14)\n  end\nend\nassert(isequal(size([tf tf]),[0 0]))\n");
    // Cell arrays still take models as elements.
    holds("t = tf(1,[1 1]);\nc = {t, 2; 3, t};\nassert(iscell(c) && isa(c{2,2},'tf') && isequal(size([c; {t t}]),[3 2]))\n");
}

#[test]
fn channels_refuse_wrong_input() {
    for model in ["M", "zpk(M)", "ss(M)"] {
        for (src, part) in [
            ("G(3,1)", "Subscript no. 1 is out of range"),
            ("G(1,4)", "Subscript no. 2 is out of range"),
            ("G(0,1)", "Subscript no. 1 is out of range"),
            ("G(1.5,1)", "Index in position 1 is invalid"),
            ("G('a',1)", "The name \"a\" does not match any channel or group"),
            ("G{1}", "Brace indexing is not supported for variables of type"),
            ("G==G", "Argument must be numeric, char, or logical"),
            ("abs(G)", "Argument must be numeric, char, or logical"),
            ("G(1)", "Use two or more subscripts to index into MIMO models"),
            ("G(:)", "Use two or more subscripts to select or delete all elements"),
            ("G(1,1,2)", "Subscript no. 3 is out of range"),
            ("[G G(1,:)]", "same number of outputs/rows"),
            ("[G; G(:,1)]", "same number of inputs/columns"),
            ("[G 1]", "same number of outputs"),
            ("[G 'ab']", "Variables of type \"char\" cannot be combined"),
            ("[G {1}]", "Variables of type \"cell\" cannot be combined"),
            ("[{1}; G]", "Variables of type \"cell\" cannot be combined"),
            ("[G [tf(1,[1 1],0.1); 1]]", "Sampling times must agree"),
            ("cat(3,G,G)", "Arrays of models"),
        ] {
            let out = shown(&format!("M = tf({{1 [1 3] 2;[1 0] 5 [2 1]}},{{[1 1] [1 0.5 4] 1;[1 2] [1 3 2] [1 2]}});\nG = {model};\nP = {src};"));
            assert!(out.len() == 1 && out[0].starts_with("Error: ") && out[0].contains(part), "{model}, {src}: {out:?}");
        }
    }
}

#[test]
fn append_and_blkdiag() {
    for name in ["append", "blkdiag"] {
        for (args, wanted) in [
            ("G", "M_(x)"),
            ("G,G", "blkdiag(M_(x),M_(x))"),
            ("G,[7 8;9 10;11 12],G(1,2)", "blkdiag(M_(x),[7 8;9 10;11 12],part(M_(x),1,2))"),
            ("3,G", "blkdiag(3,M_(x))"),
        ] {
            holds(&format!("{CHANNELS}for k = 1:3\n  G = models{{k}};\n  P = {name}({args});\n  assert(strcmp(class(P),class(G)))\n  same(P,@(x) {wanted})\nend\n{SAME_CHANNELS}"));
        }
    }
    // By hand, with the states of the first model first.
    holds("P = append(ss(-1,2,3,4),ss(-5,6,7,8));\nassert(isequal(P.A,[-1 0;0 -5]) && isequal(P.B,[2 0;0 6]) && isequal(P.C,[3 0;0 7]) && isequal(P.D,[4 0;0 8]))\n");
    holds("P = append(tf(1,[1 2]),5);\nassert(isequal(P.num,{[0 1] 0;0 5}) && isequal(P.den,{[1 2] 1;1 1}))\nP = append(zpk(1,2,3),tf(4));\nassert(isa(P,'zpk') && isequal(P.K,[3 0;0 4]) && isempty(P.P{2,1}))\nassert(isa(append(tf(1,[1 1]),zpk([],-1,1),ss(1)),'ss'))\n");
    // A model without inputs or outputs still takes its place.
    holds("G = tf({1 2},[1 1]);\nP = append(G(1,[]),3);\nassert(isequal(size(P),[2 1]) && isequal(dcgain(P),[0;3]))\n");
    // Text and numeric matrices keep their own functions.
    holds("assert(strcmp(append('ab','cd'),'abcd') && isequal(blkdiag(1,[2 3]),[1 0 0;0 2 3]))\n");
}

#[test]
fn channels_can_be_assigned() {
    // The same assignment is done on the model and on its values.
    for (assignment, change) in [
        ("G(1,2) = H", "v(1,2) = h"),
        ("G(2,:) = H", "v(2,:) = h"),
        ("G(:,1) = [H; 2*H]", "v(:,1) = [h; 2*h]"),
        ("G(2,3) = 5", "v(2,3) = 5"),
        ("G(:,[3 1]) = [1 2; 3 4]", "v(:,[3 1]) = [1 2; 3 4]"),
        ("G(end,end) = H", "v(2,3) = h"),
        ("G(end+1,2) = H", "v(3,2) = h"),
        ("G(4,5) = H", "v(4,5) = h"),
        ("G(:,:) = G([2 1],:)", "v = v([2 1],:)"),
        ("G(1,:) = []", "v(1,:) = []"),
        ("G(:,[1 3]) = []", "v(:,[1 3]) = []"),
        ("G(:,end) = []", "v(:,3) = []"),
        ("G(:,logical([1 0 1])) = []", "v(:,[1 3]) = []"),
        ("G(1,2) = zpk(H)", "v(1,2) = h"),
        ("G(1,2) = ss(H)", "v(1,2) = h"),
    ] {
        holds(&format!("{CHANNELS}H = tf([1 2],[1 4 5]);\nfor k = 1:3\n  G = models{{k}}; was = G;\n  {assignment};\n  assert(strcmp(class(G),class(was)))\n  for x = [0.3+0.1i 2i -1.5+0.7i 4-1i]\n    v = M_(x); h = evalfr(H,x);\n    {change};\n    assert(isequal(size(G),size(v)) && norm(evalfr(G,x)-v) <= 1e-12*max(1,norm(v)))\n    assert(norm(evalfr(was,x)-M_(x)) <= 1e-12*norm(M_(x)))\n  end\nend\n"));
    }
}

#[test]
fn channels_of_ss_can_be_assigned() {
    // As recorded from MATLAB in the difftest case `channels_assign`.
    holds("S = ss(-1,1,1,0);\nS(2,2) = ss(-3,1,1,0);\nassert(isequal(S.A,[-1 0;0 -3]) && isequal(S.B,eye(2)) && isequal(S.C,eye(2)) && isequal(S.D,zeros(2)))\nS(1,1) = 5;\nassert(isequal(S.A,-3) && isequal(S.B,[0 1]) && isequal(S.C,[0;1]) && isequal(S.D,[5 0;0 0]))\nS(:,2) = [];\nassert(isequal(S.A,-3) && isequal(S.B,0) && isequal(S.C,[0;1]) && isequal(S.D,[5;0]))\n");
    // A state is only repeated when the channels that stay need it.
    holds("G = ss([-1 1;0 -2],eye(2),eye(2),0);\nP = G; P(1,2) = 7;\nassert(isequal(P.A,[-2 0;0 -1]) && isequal(P.D,[0 7;0 0]))\nP = G; P(1,1) = 5;\nassert(isequal(P.A,G.A) && isequal(P.B,[0 0;0 1]) && isequal(P.C,eye(2)))\nP = G; P(1,:) = [1 2];\nassert(isequal(P.A,-2) && isequal(P.D,[1 2;0 0]))\nP = G; P(2,1) = ss(-9,1,1,0);\nassert(isequal(P.A,[-1 1 0 0;0 -2 0 0;0 0 -2 0;0 0 0 -9]) && isequal(P.B,[1 0;0 1;0 1;1 0]) && isequal(P.C,[1 0 0 0;0 0 1 1]))\n");
    holds(&format!("{}for i = 1:2\n  for j = 1:3\n    P = G; P(i,j) = g;\n    assert(order(P) <= 8)\n    same(P,@(x) set_entry(G_(x),i,j,g_(x)))\n  end\nend\nP = G; P(1:2,[3 1]) = g;\nsame(P,@(x) set_entry(G_(x),1:2,[3 1],g_(x)))\nP = G; P(:,[1 3]) = F(:,2:3);\nsame(P,@(x) set_entry(G_(x),1:2,[1 3],subsref(F_(x),substruct('()',{{':',2:3}}))))\nfunction v = set_entry(v,i,j,w)\n  v(i,j) = w;\nend\n{SAME_FUNCTION}", RANDOM.replace("TS", "0")));
}

#[test]
fn all_the_inputs_or_outputs_can_be_removed() {
    holds("for G = {tf({1 2;3 4},[1 5]), zpk({1 2;3 4},{5 6;7 8},ones(2)), ss([1 2;3 4],[5 6;7 8],eye(2),0)}\n  P = G{1}; P(:,1:2) = [];\n  assert(isequal(size(P),[2 0]) && isa(P,class(G{1})))\n  P = G{1}; P([2 1],:) = [];\n  assert(isequal(size(P),[0 2]))\n  P = G{1}(1,1); P(:,1) = [];\n  assert(isequal(size(P),[1 0]))\nend\n");
}

#[test]
fn channels_of_ss_can_be_removed() {
    holds("G = ss([1 2;3 4],[5 6;7 8],[1 0;0 1],[9 10;11 12]);\nP = G; P(:,1) = [];\nassert(isequal(P.A,G.A) && isequal(P.B,[6;8]) && isequal(P.C,G.C) && isequal(P.D,[10;12]))\nP = G; P(2,:) = [];\nassert(isequal(P.B,G.B) && isequal(P.C,[1 0]) && isequal(P.D,[9 10]) && isequal(size(G),[2 2]))\n");
    holds("K = ss([1 2;3 4]);\nK(1,:) = [];\nassert(isequal(K.D,[3 4]) && order(K) == 0)\n");
    holds("M = tf({1 2;3 4},[1 1]);\nfor m = {M, zpk(M), ss(M)}\n  P = m{1}; P(:,:) = [];\n  assert(isequal(size(P),[0 2]))\nend\n");
}

#[test]
fn models_built_channel_by_channel() {
    holds("H(2,1) = tf(1,[1 2]);\nH(1,2) = tf(3,[1 4],'Variable','p');\nassert(isa(H,'tf') && isequal(H.num,{0 [0 3];[0 1] 0}) && isequal(H.den,{1 [1 4];[1 2] 1}) && strcmp(H.Variable,'p'))\n");
    holds("H(1,2) = zpk(1,2,3);\nassert(isa(H,'zpk') && isequal(H.K,[0 3]) && isequal(H.P,{zeros(0,1) 2}))\n");
    holds("H(1,1) = tf(1,[1 0.5],0.1);\nH(2,2) = 7;\nassert(H.Ts == 0.1 && isequal(H.num{2,2},7))\nK(1) = ss(-1,1,1,0);\nK(1,1) = tf(2);\nassert(isa(K,'ss') && K.D == 2)\n");
    // Inside a structure and a cell array, and each copy on its own.
    holds("s.G = tf({1 2},[1 1]); c = {s.G};\ns.G(1,2) = 5; c{1}(1,1) = 6;\nassert(isequal(dcgain(s.G),[1 5]) && isequal(dcgain(c{1}),[6 2]))\n");
    // The properties of some of the channels.
    holds("G = tf({1 2;3 4},[1 1]);\nG(1,2).num = 9;\nG(end,1).den = [1 5];\nassert(isequal(dcgain(G),[1 9;3/5 4]))\nG = zpk({1 2},{3 4},[5 6]);\nG(1,1).K = 7;\nassert(isequal(G.K,[7 6]))\n");
}

#[test]
fn changing_channels_refuses_wrong_input() {
    for (src, part) in [
        ("G(1) = 5", "Use two or more subscripts to index into MIMO models"),
        ("H(2) = 5", "Arrays of models"),
        ("E = []; E(1,2) = H", "value of type 'tf' is not convertible to 'double'"),
        ("G(1,1,2) = 5", "Arrays of models"),
        ("G(1,1) = 'a'", "model of class \"char\" into a model of class \"tf\""),
        ("G(1,1) = {1}", "model of class \"cell\" into a model of class \"tf\""),
        ("G(1,:) = [1 2 3]", "Unable to perform assignment"),
        ("G(1,1) = tf(1,[1 1],0.1)", "Sampling times must agree"),
        ("G(1,1).Ts = 0.1", "Sampling times must agree"),
        ("G(1,2) = []", "only one noncolon index"),
        ("G(3,:) = []", "out of range for deletion"),
        ("S(1,:) = [1 2 3]", "Unable to perform assignment"),
        ("S(1,:) = [1;2]", "the number of elements in I and the number of outputs in RHS must be the same"),
        ("S(1,1) = tf(1,[1 1],0.1)", "Sampling times must agree"),
        ("append(G,'a')", "Variables of type \"char\" cannot be combined"),
        ("append(G,{1})", "Variables of type \"cell\" cannot be combined"),
        ("append(G,tf(1,[1 1],0.1))", "Sampling times must agree"),
    ] {
        let out = shown(&format!("G = tf({{1 2;3 4}},[1 1]); H = tf(1,[1 1]); S = ss(G);\n{src};"));
        assert!(out.len() == 1 && out[0].starts_with("Error: ") && out[0].contains(part), "{src}: {out:?}");
    }
    // The model is left as it was.
    holds("G = tf({1 2;3 4},[1 1]);\ntry\n  G(1,1) = tf(1,[1 1],0.1);\ncatch\nend\nassert(isequal(dcgain(G),[1 2;3 4]))\n");
}

// Times and frequencies

#[test]
fn automatic_frequencies_recorded() {
    // The model and its numbers of frequencies in bode and nyquist, from MATLAB R2026b.
    holds("R = {tf(1,[1 1]) 55 114;tf(1,[1 2]) 48 108;tf(1,[1 7]) 56 114;tf(1,conv([1 1],[1 10])) 72 118;tf(1,[1 0.02 1]) 52 155;tf(1,[1 2 1 0]) 55 90;tf([1 0.1 7.5],[1 0.12 9 0 0]) 41 141;tf(3) 41 61;ss([-1 2;0 -3],[0;1],[1 0],0) 61 115;ss([-1 0;0 -100],[1;0],[1 1],0) 55 114;tf({1 1},{[1 1] [1 10]}) 72 118;tf([0.06 0.05],[1 -1.56 0.67],0.05) 53 127};\nfor r = R'\n  [~,~,w] = bode(r{1}); [~,~,v] = nyquist(r{1});\n  assert(isequal([numel(w) numel(v)],[r{2:3}]) && issorted(w) && issorted(v))\nend\n");
    holds("[~,~,w] = bode(tf(1,[1 1]));\nassert(max(abs(w(1:5)'./[0.01 0.02 0.023387769008569224 0.027349386959909551 0.03198205723721699]-1)) < 1e-12)\n[~,~,w] = nyquist(tf(1,[1 2 1 0]));\nassert(max(abs(w(1:4)'./[0.01 0.02 0.022737040231208289 0.025848649923779207]-1)) < 1e-12)\n");
}

#[test]
fn automatic_times_recorded() {
    // The model and its numbers of samples in step and impulse, from MATLAB R2026b.
    holds("R = {tf(1,[1 0.01]) 127 127;tf(1,conv([1 1],[1 20])) 127 [];tf(1,[1 0.6 1]) 115 127;tf(1,[1 0.2 1]) 173 173;tf(1,[1 0.1 1]) 346 346;tf(1,[1 0 1]) 90001 90001;tf(1,[1 1 0]) 90001 [];tf([1 0],[1 1 0]) 127 127;tf([1 1000],conv([1 1],[1 1001])) 127 127;tf(0,[1 1]) 21 21;tf(1,[1 0.5],0.1) 21 21;tf(1,[1 -0.9],0.1) 58 58;tf([0.06 0.05],[1 -1.56 0.67],0.05) 35 35;tf(1,[1 -1],0.1) 900001 21;tf(2,1,0.1) 11 11;ss([-1 0;0 2],[1;0],[1 1],0) 127 127;ss([-1 0;0 -100],[1;1],[1 1e-3],0) 127 127};\nfor r = R'\n  [~,t] = step(r{1}); [~,v] = impulse(r{1});\n  assert(numel(t) == r{2} && (isempty(r{3}) || numel(v) == r{3}))\nend\n");
    // Unstable responses stop after about 25 decades.
    holds("R = {tf(1,[1 -1]) 1254;tf(1000,[1 -1]) 1217;tf(1,[1 -10]) 1267;tf(1,[1 -0.01]) 1229;tf(1,[1 -0.2 1]) 1837;tf(1,[1 -1.1],0.1) 602};\nfor r = R'\n  [~,t] = step(r{1});\n  assert(numel(t) == r{2})\nend\n");
    holds("G = ss([-1 0;0 -100],[1;1],[1 1],0);\n[~,t] = initial(G,[1;0]); [~,v] = initial(G,[0;1]); [~,z] = initial(G,[0;0]);\nassert(numel(t) == 127 && numel(v) == 127 && abs(t(2)/v(2)-100) < 1e-6 && numel(z) == 21)\n");
    // With a final time, the slowest mode does not choose the step.
    holds("R = {tf(1,[1 1]) 10 110;tf(1,[1 1]) 1000 10858;tf(1,[1 0.02 1]) 100 319;tf(1,[1 1001 1000]) 20 218;tf(1,[1 0]) 3 101;tf(3) 2 101;tf([1 5],[1 2 10]) 50 544};\nfor r = R'\n  [~,t] = step(r{1:2});\n  assert(numel(t) == r{3} && abs(t(end)/r{2}-1) < 1e-12)\nend\n");
}

#[test]
fn stepinfo_corner_cases_recorded() {
    holds("S = stepinfo(tf(1,[1 1]));\nassert(abs(S.SettlingMin-0.9045007413978059) < 1e-12 && abs(S.SettlingMax-0.99933930655199021) < 1e-12 && abs(S.PeakTime-7.3222205957194406) < 1e-10 && 1/S.Undershoot == -Inf)\nassert(isequaln(stepinfo(tf(1,[1 1]),1),S))\nS = stepinfo(tf(1,[1 1]),'SettlingTimeThreshold',1e-4);\nassert(isnan(S.SettlingTime) && isnan(S.TransientTime))\n");
    holds("S = stepinfo(tf([1 0],[1 1]));\nassert(S.RiseTime == 0 && isnan(S.SettlingTime) && abs(S.SettlingMin-6.6069344800978591e-4) < 1e-12 && S.Overshoot == Inf && S.Undershoot == Inf)\nS = stepinfo('a');\nassert(S.Peak == 97 && S.SettlingTime == 0 && S.PeakTime == 1)\n");
}

#[test]
fn stepinfo_waits_for_slow_tails() {
    // A part that is too small to choose the step still counts; from MATLAB R2026b.
    holds("R = [.1 3.8056 32.189;.05 2.7099 18.326;.04 2.5822 13.864;.03 2.4694 8.3419;.01 2.279 4.4145];\nfor r = R'\n  q = stepinfo(tf(1-r(1),[1 1])+tf(r(1)*.05,[1 .05]));\n  assert(abs(q.RiseTime/r(2)-1) < 1e-4 && abs(q.SettlingTime/r(3)-1) < 1e-4)\nend\n");
    // How many steps it looks at: the time of the peak of a response that rises all the time.
    holds("R = {tf(1,[1 1]) 159;tf(1,[1 1])+tf(-.8,[1 2]) 169;zpk([],-ones(1,5),1) 349;tf(.05,[1 -.95],1) 149;tf(.1,[1 -.9],1) 99;tf(.2,[1 -.8],1) 79};\nfor r = R'\n  [~,t] = step(r{1}); q = stepinfo(r{1});\n  assert(round(q.PeakTime/t(2)) == r{2})\nend\n");
    // One that goes on for too long has no settling time.
    holds("q = stepinfo(feedback(tf([20 2],[1 0])*tf(1,[1 1]),1));\nassert(isnan(q.SettlingTime))\n");
    // One beside two fast modes that are close to each other, whose parts nearly cancel.
    holds("for p = [1 1.1 1.3 2]\n  q = stepinfo(zpk([],[-1 -p],p)+zpk([],-1e-3,.5e-3));\n  assert(abs(q.SettlingTime/2813.4-1) < 1e-4)\nend\n");
    // A high peak hides how near the small final value is.
    holds("R = [60 10.322;80 10.646;100 10.895;120 11.097;200 11.661];\nfor r = R'\n  q = stepinfo(tf([r(1) 1],[1 2 1]));\n  assert(abs(q.SettlingTime/r(2)-1) < 1e-4)\nend\n");
    // An unstable mode that a zero nearly cancels is not a slow one.
    holds("G = zpk(3+1e-14,[3 -1],1); q = stepinfo(G);\nassert(numel(step(G)) == 127 && numel(impulse(G)) == 127 && abs(q.SettlingTime-3.9121) < 1e-4 && abs(q.Peak-.9993) < 1e-4)\n");
}

#[test]
fn stepinfo_of_oscillations_with_a_high_peak() {
    // The exact settling times. The samples end while the oscillation crosses the final value.
    holds("R = {[20 1],[1 .1 1],137.189;[160 1],[1 .1 1],178.128;[240 1],[1 .4 1],46.8146;[500 1],[1 1.2 1],16.9599};\nfor r = R'\n  q = stepinfo(tf(r{1},r{2}));\n  assert(abs(q.SettlingTime/r{3}-1) < 1e-3)\nend\n");
}

#[test]
fn ss_responses_with_slow_poles() {
    // From the exact solution, x2' = x1 - 3e-6 x2 with x1 = 1e6 exp(-2e-6 t).
    holds("p = [-2e-6 -3e-6]; S = ss([p(1) 0;1 p(2)],[1e6;0],[0 1e6],0); t = (0:4)'*4e5;\nx = 1e12*(exp(p(1)*t)-exp(p(2)*t))/(p(1)-p(2));\nassert(max(abs(impulse(S,t)-x)) < 1e-9*max(x))\nG = tf(1,poly(-1e-7*[1 2 3 4])); t = (0:4)'*1e7;\nassert(all(abs(step(ss(G),t)-step(G,t)) <= 1e-9*max(step(G,t))))\n");
}

#[test]
fn responses_after_a_delay() {
    // The numbers of samples of step and impulse, from MATLAB R2026b. An impulse that arrives
    // after 50 periods or more is not seen.
    holds("d = @(n) [1 zeros(1,n)]; e = @(a,n) [1 -a zeros(1,n)];\nR = {1,d(8),21,21;1,d(9),21,24;1,d(19),24,35;1,d(25),35,35;1,d(49),58,70;1,d(100),127,21;1,d(150),185,21;ones(1,40)/40,d(39),47,58;ones(1,100)/100,d(99),115,127;.5,e(.5,60),81,21;[1 -1],e(.5,45),70,70;[1 -1],e(.5,50),21,21;.1,e(.9,30),93,93};\nfor r = R'\n  G = tf(r{1},r{2},1);\n  assert(isequal([numel(step(G)) numel(impulse(G))],[r{3:4}]))\nend\nq = stepinfo(tf(1,d(25),1));\nassert(q.SettlingTime == 25 && q.Peak == 1 && q.PeakTime == 25)\n");
}

#[test]
fn responses_of_very_slow_discrete_models() {
    // From MATLAB R2026b, where the impulse counts as settled and the step as growing.
    holds("for G = {zpk([],[1-2e-10 .5],1,1),zpk([],[1-4e-7 .01],1,1),zpk([],1-1e-6,1,1)}\n  y = step(G{1}); q = stepinfo(G{1});\n  assert(numel(y) == 900001 && numel(impulse(G{1})) == 21 && isnan(q.SettlingTime) && q.Peak == Inf && q.PeakTime == Inf)\nend\n");
    // A plot does not go further than that either.
    holds("step(zpk([],[1-2e-10 .5],1,1));\nv = arrayfun(@(l) numel(l.XData),findall(gcf,'Type','line'));\nassert(max(v) <= 2000000)\n");
    // Nor does it end before a delay.
    holds("step(tf(1,[1 zeros(1,30)],1));\nassert(max(arrayfun(@(l) max(l.YData)*(numel(l.XData) > 2),findall(gcf,'Type','line'))) == 1)\n");
    // Without a gain, more zeros than poles do not matter.
    holds("assert(all(step(zpk([1 2],.5,0,1)) == 0) && all(impulse(zpk([1 2],.5,0,1)) == 0))\n");
}

#[test]
fn responses_with_poles_far_apart() {
    // A pole 1e11 times slower than the other one is not an integrator, but one 1e12 times slower is.
    holds("for r = [1e8 1e10 1e11]\n  [y,t] = step(zpk([],[-1 -r],r)); [~,v] = step(zpk([],[-1 -1/r],1/r));\n  assert(numel(t) == 127 && abs(y(end)-1) < .01 && numel(v) == 127)\nend\n[~,t] = step(zpk([],[-1 -1e12],1e12));\nassert(numel(t) == 90001)\n");
    holds("for r = [1e8 1e10], q = stepinfo(tf(.1*r,conv([1 .1],[1 r]))); assert(abs(q.RiseTime/21.97-1) < 1e-3), end\n");
    // Three of them, 1e11 times apart.
    holds("for G = {tf(.1,poly([-1e-6 -1 -1e5])),zpk([],[-1e-6 -1 -1e5],.1)}\n  y = step(G{1}); q = stepinfo(G{1});\n  assert(numel(y) == 127 && abs(y(end)-.997) < 1e-4 && abs(q.SettlingTime/3.912e6-1) < 1e-3)\nend\n");
}

#[test]
fn responses_of_discrete_filters() {
    // A Butterworth filter with its poles near z = 1, whose coefficients together say too little.
    let filter = "n = 8; c = .005; s = tan(pi*c/2)*exp(1i*pi*(2*(1:n/2)+n-1)/(2*n)); p = (1+s)./(1-s); p = reshape([p;conj(p)],1,[]);\nZ = zpk(-ones(1,n),p,real(prod(1-p))/2^n,1);\n";
    holds(&format!("{filter}y = step(Z,0:5000); x = step(ss(Z),0:5000); v = lsim(Z,ones(5001,1),0:5000);\nassert(abs(y(1001)-1.0296) < 1e-5 && max(abs(y-x)) < 1e-9 && max(abs(y-v)) < 1e-12)\nq = stepinfo(Z);\nassert(q.SettlingTime == 1025 && abs(q.Overshoot-16.3447) < 1e-4)\n"));
    // The gain and more poles than zeros, with a pole at z = 0.
    holds("Z = zpk(.5,[0 .9 .3+.4i .3-.4i],-2,.1); t = 0:.1:5;\nassert(max(abs(step(Z,t)-step(tf(Z),t))) < 1e-12 && max(abs(impulse(Z,t)-impulse(tf(Z),t))) < 1e-11)\nassert(isequal(step(zpk([],[],3,1),0:2),[3;3;3]))\n");
}

#[test]
fn units_of_time_on_plots() {
    // The models of one plot are drawn in the unit of the first one. The times and frequencies at
    // which the responses pass 63 % and -3 dB were read from the plots of MATLAB R2026b.
    let models = "S = tf(1,[1 1]); M = tf(1,[1 1],'TimeUnit','minutes'); H = tf(1,[1 1],'TimeUnit','hours');\nat = @(f) sort(arrayfun(f,findall(gcf,'Type','line','HandleVisibility','on')))';\n";
    for (call, label, times) in [
        ("step(M)", "Time (minutes)", "1"),
        ("step(S,M)", "Time (seconds)", "[1 60]"),
        ("step(M,S)", "Time (minutes)", "[1/60 1]"),
        ("step(H,M)", "Time (hours)", "[1/60 1]"),
    ] {
        holds(&format!("{models}{call};\nassert(strcmp(get(get(gca,'XLabel'),'String'),'{label}'))\nv = at(@(l) l.XData(find(l.YData >= .632,1)));\nassert(all(abs(v./{times}-1) < .05))\n"));
    }
    holds(&format!("{models}impulse(S,M);\nv = at(@(l) l.XData(find(l.YData <= .368,1)));\nassert(all(abs(v./[1 60]-1) < .05) && isequal(at(@(l) l.YData(1)),[1 1]))\n"));
    for (call, unit, corners) in [("bode(M)", "rad/minute", "1"), ("bode(S,M)", "rad/s", "[1/60 1]"), ("bode(M,S)", "rad/minute", "[1 60]")] {
        holds(&format!("{models}{call};\nassert(strcmp(get(get(gca,'XLabel'),'String'),'Frequency ({unit})'))\nsubplot(2,1,1); v = sort(arrayfun(@(l) l.XData(find(l.YData <= -3.02,1)),findall(gca,'Type','line','HandleVisibility','on')))';\nassert(all(abs(v./{corners}-1) < .1))\n"));
    }
    // A gain has no frequencies of its own to add to those of a model in another unit.
    holds(&format!("{models}ends = @() [min(at(@(l) min(l.XData))) max(at(@(l) max(l.XData)))];\nbode(M,tf(5)); w = ends(); close all\nbode(M); v = ends();\nassert(all(abs(w./v-1) < 1e-9))\n"));
    holds("margin(tf(8,[1 3 3 1],'TimeUnit','hours'));\nsubplot(2,1,1);\nassert(contains(char(get(get(gca,'Subtitle'),'String')),'rad/hour'))\n");
}

#[test]
fn response_arguments_recorded() {
    let time = "In time response commands, the final time must be a positive scalar.";
    let vector = "In time response commands, the time vector must be real, finite, and must contain monotonically increasing and evenly spaced time samples.";
    let range = "The frequency interval must be specified as {WMIN,WMAX} where WMIN and WMAX are real frequencies satisfying 0<=WMIN<WMAX<=Inf.";
    let state = "Cannot simulate state trajectory when E matrix is singular. Use DSS2SS to extract an equivalent explicit representation.";
    let margin = "Invalid syntax. Use [...]=MARGIN(SYS) or [...]=MARGIN(SYS,Focus=[FMIN,FMAX]).";
    for (src, id, message) in [
        ("step(G,'a')", "Control:analysis:rfinputs02", "\"a\" is not a valid plot style."),
        ("step(G,[2 1])", "Control:analysis:rfinputs14", vector),
        ("step(G,1i)", "Control:analysis:rfinputs13", time),
        ("impulse(G,{1})", "Control:analysis:rfinputs13", time),
        ("lsim(G,1:3)", "Control:analysis:rfinputs05", "When simulating the response to a specific input signal, the time vector must be specified for continuous-time models."),
        ("bode(G,{1})", "Control:analysis:rfinputs11", range),
        ("nyquist(G,{1,2,3})", "Control:analysis:rfinputs11", range),
        ("evalfr(G,'a')", "MATLAB:polyval:InvalidX", "Query points must be a floating-point vector."),
        ("evalfr(G,[1 2])", "Control:analysis:evalfr1", "The second input argument of the \"evalfr\" command must be a scalar.  Use the \"freqresp\" command to compute the response over a frequency grid."),
        ("a = margin(G,2)", "Control:analysis:margin5", margin),
        ("margin(2)", "MATLAB:narginchk:notEnoughInputs", "Not enough input arguments."),
        ("stepinfo(G,'Foo')", "Controllib:general:CompleteOptionsValuePairs2", "Options must be specified as name/value pairs."),
        ("stepinfo(G,'RiseTimeLimits',5)", "Controllib:plots:RespInfoCheck2", "The rise time limits must be a real 1-by-2 vector with nondecreasing values between 0 and 1."),
        ("[y,t,x] = step(P,0:2)", "Control:analysis:NotSupportedSimulationSingularE", state),
    ] {
        let message = message.replace('\'', "''");
        holds(&format!("G = tf(1,[1 1]); P = ss([1 2;3 4],[1;0],[1 1],0); P.E = [1 0;0 0];\ntry\n  {src};\n  error('none');\ncatch err\nend\nassert(strcmp(err.identifier,'{id}') && strcmp(err.message,'{message}'))\n"));
    }
    holds("G = tf(1,[1 1]);\n[~,t] = step(G,NaN); [~,v] = step(G);\nassert(isequal(t,v))\n[~,~,w] = bode(G,{0,1});\nassert(w(1) > 0 && w(end) == 1)\n");
    // A zpk starts from the state that is given, and a discrete model has its own times.
    holds("y = lsim(zpk([],-2,1),1:3,0:2,5);\nassert(max(abs(y-[5;1.3928425953739101;1.3369992847214873])) < 1e-12)\nH = tf(1,[1 -0.5],0.1);\nassert(isequal(lsim(H,1:3),lsim(H,1:3,0:0.1:0.2)))\n");
    // When one channel of an ss is infinite, all of them are.
    holds("G = ss(tf({[1 0] 1;0 [1 2]},{1 [1 1];1 [1 3]}));\nassert(isequal(evalfr(G,Inf),Inf(2)))\nlastwarn('');\nbandwidth(tf(1,[1 0]));\n[~,id] = lastwarn;\nassert(strcmp(id,'Control:analysis:BandwidthNaN'))\n");
}

// Names, properties and display

/// The warnings of a script.
fn warnings(src: &str) -> Vec<String> {
    let mut it = Interpreter::new();
    it.run_source(src).unwrap();
    it.take_outputs().into_iter().filter_map(|o| if let OutputKind::Warning(w) = o.kind { Some(w) } else { None }).collect()
}

#[test]
fn mat2str_of_empty_matrices() {
    holds("assert(isequal({mat2str(zeros(0,2)),mat2str(zeros(1,0)),mat2str([])},{'zeros(0,2)','zeros(1,0)','[]'}))\n");
}

#[test]
fn fieldnames_of_a_model() {
    holds("G = tf(1,[1 2]);\nn = fieldnames(G);\nassert(numel(n) == 18 && isequal(n([1 2 3 18]),{'Numerator';'Denominator';'Variable';'SamplingGrid'}) && isequal(n,properties(G)))\n");
}

#[test]
fn values_of_names_units_and_groups() {
    let models = "M = tf({1 1;1 1},[1 1]); S = ss(-eye(2),ones(2,1),[1 0],0); G = tf(1,[1 2]); Z = zpk(1,2,3);\n";
    for (src, value) in [
        ("M.InputName = 'a'; v = M.InputName;", "{'a(1)';'a(2)'}"),
        ("M.InputName = {}; v = M.InputName;", "{'';''}"),
        ("M.InputGroup.g = [2 1]; M.InputGroup.h = 1; M.InputGroup.g = []; v = fieldnames(M.InputGroup);", "{'h'}"),
        ("M.Notes = [\"a\" \"b\"]; v = M.Notes;", "[\"a\";\"b\"]"),
        ("M.Notes = 'text'; v = M.Notes;", "{'text'}"),
        ("G.TimeUnit = 'Minutes'; v = G.TimeUnit;", "'minutes'"),
        ("G.TimeUnit = 'min'; v = G.TimeUnit;", "'minutes'"),
        ("S.Scaled = 5; v = S.Scaled;", "true"),
        ("S.E = eye(2); v = S.E;", "eye(2)"),
        ("Z.DisplayFormat = 'time'; v = Z.DisplayFormat;", "'time constant'"),
        ("Z.DisplayFormat = 'foo'; v = Z.DisplayFormat;", "'frequency'"),
        ("v = get(G,{'num','den'});", "{{[0 1]} {[1 2]}}"),
    ] {
        holds(&format!("{models}{src}\nassert(isequal(v,{value}))\n"));
    }
    for (src, id) in [
        ("M.InputName = 5;", "Control:ltiobject:setLTI3"),
        ("M.InputName = {'a','b','c'};", "Control:ltiobject:ltiProperties05"),
        ("M.InputUnit = 'V';", "Control:ltiobject:ltiProperties15"),
        ("M.InputGroup = 5;", "Control:ltiobject:ltiProperties07"),
        ("M.InputGroup.g = [2;1];", "Control:ltiobject:ltiProperties08"),
        ("M.InputGroup.g = 3;", "Control:ltiobject:ltiProperties09"),
        ("M.InputGroup.g = [1 1];", "Control:ltiobject:ltiProperties10"),
        ("M.Name = 5;", "Control:ltiobject:setLTI2"),
        ("M.Notes = 5;", "Control:ltiobject:setLTI4"),
        ("G.TimeUnit = 'm';", "Control:ltiobject:setTimeUnit"),
        ("G.SamplingGrid = 3;", "Control:general:SamplingGrid5"),
        ("G.Ts = 'a';", "Control:ltiobject:TsProperty1"),
        ("M.num = 1;", "Control:ltiobject:tfProperties2"),
        ("S.StateName = 'a';", "Control:ltiobject:ssProperties3"),
        ("S.StateName = {'a','b'}; set(S,'A',-1,'B',1,'C',1);", "Control:ltiobject:ssProperties3"),
        ("S.E = [1 2];", "Controllib:general:ssProperties4"),
        ("Z.DisplayFormat = 1;", "Control:ltiobject:setZPK1"),
        ("zpk(1,2,3,0.1,'Variable','z^-1','DisplayFormat','frequency');", "Control:ltiobject:zpkProperties3"),
        ("get(G,'foo')", "Control:utility:pnmatch4"),
        ("get(G,'n')", "Control:utility:pnmatch3"),
        ("get(G,1)", "Control:ltiobject:get1"),
        ("set(G)", "Control:general:OptionHelper1"),
    ] {
        holds(&format!("{models}id = '';\ntry, {src} catch e, id = e.identifier; end\nassert(strcmp(id,'{id}'),id)\n"));
    }
    assert_eq!(warnings("M = tf(ones(1,2)); M.InputName = {'a','a'};"), ["Some input or output names are repeated."]);
}

#[test]
fn arguments_of_constructors_and_operators() {
    let models = "G = tf(2,[1 2],0.1,'InputName','u','Name','plant'); S = ss(-1,1,1,0);\n";
    // A model after the data gives its properties.
    holds(&format!("{models}H = tf(1,[1 3],G);\nassert(H.Ts == 0.1 && strcmp(H.Name,'plant') && isequal(H.InputName,{{'u'}}) && isequal(H.den,{{[1 3]}}))\n"));
    holds(&format!("{models}K = ss([1 2;3 4],'InputName',{{'a','b'}});\nassert(isstatic(K) && isequal(K.D,[1 2;3 4]) && isequal(K.InputName,{{'a';'b'}}))\n"));
    holds("G = tf([1 2],[1 3]);\nassert(isa(G.*G,'tf') && isequal(tfdata(G.*G),{[1 4 4]}) && isequal(tfdata(conj(tf(1i,[1 2]))),{[0 -1i]}))\nassert(isequal(damp([-3 1;0 -4]),[3;4]) && isequal(size(tf({},1)),[0 0]))\n");
    holds("assert(isequal(zpkdata(zpk(1,2,3),'v',1),1) && isequal(tfdata(tf(tf(1,[1 2]),1),'v'),[0 1]))\n");
    for (src, id) in [
        ("tf(1,2,3,4)", "Control:general:InvalidSyntaxForCommand"),
        ("zpk(G,1)", "Control:general:OptionHelper1"),
        ("ss(G,1)", "Control:transformation:InvalidConversionSyntax"),
        ("zpk({},{},1)", "Control:ltiobject:zpkProperties4"),
        ("tfdata(G,'foo')", "Control:ltiobject:access2"),
        ("pole(G,1,2,3)", "Control:ltiobject:access2"),
        ("G./G", "MATLAB:math:mustBeNumericCharOrLogical"),
        ("~G", "MATLAB:math:mustBeNumericCharOrLogical"),
        ("G & 1", "MATLAB:math:mustBeNumericCharOrLogical"),
        ("real(G)", "MATLAB:math:mustBeNumericCharOrLogical"),
        ("2^G", "MATLAB:UndefinedFunction"),
        ("sum(G)", "MATLAB:sum:wrongInput"),
        ("exp(G)", "Control:transformation:exp2"),
        ("sqrt(G)", "MATLAB:math:mustBeFloat"),
        ("G/tf(ones(1,2))", "Control:combination:divide2"),
        ("series(1,2)", "MATLAB:narginchk:notEnoughInputs"),
        ("feedback(1,2)", "MATLAB:narginchk:notEnoughInputs"),
        ("feedback(G,1,2)", "Control:combination:feedback9"),
        ("feedback(G,1,'a')", "Control:combination:feedback9"),
        ("series(tf(ones(2)),G,[1 2],1)", "Control:combination:VectorsSameLength"),
        ("parallel(G,G,1,2,1,1)", "Control:general:IndexOutOfRange"),
    ] {
        holds(&format!("{models}id = '';\ntry, {src}; catch e, id = e.identifier; end\nassert(strcmp(id,'{id}'),id)\n"));
    }
    // One argument gives no warning about complex numbers.
    assert!(warnings("G = tf(1i); H = zpk(1i);").is_empty());
}

#[test]
fn names_of_the_results_of_operations() {
    let models = "A = tf(1,[1 1],'InputName','ua','OutputName','ya','Name','A'); B = tf(1,[1 2],'InputName','ub','OutputName','yb');\nA.InputUnit = 'V'; B.InputUnit = 'W';\nM = tf({1 1;1 1},[1 1],'InputName',{'p','q'},'Name','M'); M.InputGroup.all = [1 2];\n";
    for (result, inputs, outputs, name) in [
        ("-A", "'ua'", "'ya'", "A"),
        ("inv(A)", "'ya'", "'ua'", "inv(A)"),
        ("A^2", "'ua'", "'ya'", ""),
        ("2*A", "'ua'", "''", ""),
        ("A/2", "''", "'ya'", ""),
        ("1/A", "'ya'", "''", ""),
        ("A*M", "'p';'q'", "'';''", "M"),
        ("2*M", "'p';'q'", "'';''", "M"),
        ("M+1", "'p';'q'", "'';''", ""),
    ] {
        holds(&format!("{models}R = {result};\nassert(isequal(R.InputName,{{{inputs}}}) && isequal(R.OutputName,{{{outputs}}}) && strcmp(R.Name,'{name}'))\n"));
    }
    // A selection has the channels of a group in the order of the group.
    holds(&format!("{models}R = M(:,[2 1]);\nassert(isequal(R.InputGroup.all,[2 1]))\n"));
    let conflicts = |src: &str| warnings(&format!("{models}R = {src};"));
    assert_eq!(
        conflicts("A+B"),
        ["Ignoring all input names because of name conflicts.", "Ignoring all input units because of conflicting unit specifications.", "Ignoring all output names because of name conflicts."]
    );
    assert_eq!(conflicts("[A B]"), ["Ignoring all output names because of name conflicts."]);
    assert_eq!(conflicts("[A;B]").len(), 2);
    assert_eq!(conflicts("M(:,[1 1])"), ["Some I/O names have been duplicated."]);
    assert!(conflicts("A+A").is_empty());
    // Static gains have the unit of time of the other model.
    holds("T = tf(1,[1 2],'TimeUnit','minutes');\nR = T+tf(5);\nassert(strcmp(R.TimeUnit,'minutes'))\nid = '';\ntry, T+tf(1,[1 2],0.1); catch e, id = e.identifier; end\nassert(strcmp(id,'Control:combination:TimeUnitMismatch'))\n");
    // The display format stays too.
    holds("F = zpk(-1,-2,3,'DisplayFormat','frequency');\nfor R = {F*F, -F, inv(F), F(1,1), [F F]}\n  assert(strcmp(R{1}.DisplayFormat,'frequency'))\nend\n");
}

#[test]
fn order_of_the_roots_after_operations() {
    let models = "A = zpk([-1 -2 -3],[-4 -5 -6 -7],2); B = zpk([-8 -9 -10],[-11 -12 -13],3);\n";
    for (result, zeros, poles) in [
        ("A/B", "-1 -2 -3 -11 -12 -13", "-4 -5 -6 -7 -8 -9 -10"),
        ("A\\B", "-4 -5 -6 -7 -8 -9 -10", "-1 -2 -3 -11 -12 -13"),
        ("1/A", "-4 -5 -6 -7", "-1 -2 -3"),
        ("A'", "3 2 1", "7 6 5 4"),
        ("zpk([],[-1 -2+1i -3 -2-1i],1)'", "zeros(1,0)", "1 2+1i 2-1i 3"),
    ] {
        holds(&format!("{models}R = {result};\nassert(isequal(R.Z{{1}},[{zeros}].') && isequal(R.P{{1}},[{poles}].'))\n"));
    }
    // The roots next to a gain of 0 are not states.
    holds("Z = zpk([1 2],3,0);\nassert(isstatic(Z) && order(Z) == 0 && isequal(Z.P,{3}))\n");
}

#[test]
fn display_of_long_names_and_groups() {
    let text = body("ss(-1,1,[1;0],0,'OutputName',{'a long name of an output',''},'Name','plant')");
    assert_eq!(text[8..12], ["  C =", "                 x1", "   a long name    1", "   ?              0"]);
    assert_eq!(text[text.len() - 3..], ["", "Name: plant", "Continuous-time state-space model."]);
    let shown_groups = |src: &str| shown(&format!("M = tf({{1 1;1 1}},[1 1]);\n{src}\nM")).last().unwrap().lines().map(String::from).skip_while(|l| !l.contains("groups")).collect::<Vec<_>>();
    assert_eq!(
        shown_groups("M.InputGroup.first = 1; M.InputGroup.second = [1 2]; M.OutputGroup.g = 1;"),
        [
            "Input groups:       ",
            "    Name    Channels",
            "   first       1    ",
            "   second     1,2   ",
            "Output groups:    ",
            "   Name   Channels",
            "    g        1    ",
            "Continuous-time transfer function."
        ]
    );
}

#[test]
fn display_of_broken_polynomials() {
    let lines = |src: &str| shown(&format!("G = {src}"))[0].lines().skip(2).map(String::from).collect::<Vec<_>>();
    // 72 characters fit in a line and 73 do not.
    assert_eq!(lines("tf(1,[11 22 33 44 55 66 77 88 99])")[2].len(), 74);
    let blank = " ".repeat(74);
    let one = " ".repeat(38);
    assert_eq!(
        lines("tf(1,[11 22 33 44 55 66 777 888 999])")[..9],
        [
            &one[..],
            &format!("{:>38}", 1),
            &one,
            &format!("  {}", "-".repeat(72)),
            &blank,
            &format!("{:74}", "  11 s^8 + 22 s^7 + 33 s^6 + 44 s^5 + 55 s^4 + 66 s^3 + 777 s^2"),
            &blank,
            &format!("{:>74}", "+ 888 s + 999"),
            &blank,
        ]
    );
    // The lines in the middle have a margin.
    let middle = lines("tf(1:25,[1 1])");
    assert_eq!(middle[3].trim_end(), "          + 9 s^16 + 10 s^15 + 11 s^14 + 12 s^13 + 13 s^12 + 14 s^11");
    assert_eq!(middle[7], format!("{:>74}", "+ 21 s^4 + 22 s^3 + 23 s^2 + 24 s + 25"));
    // Next to the number of an output there is less room.
    assert!(lines("zpk({-(1:12);1},{-(13:26);2},[1;2])").iter().any(|l| l.trim_end() == "       (s+1) (s+2) (s+3) (s+4) (s+5) (s+6) (s+7) (s+8) (s+9) (s+10)"));
}

#[test]
fn display_of_whole_and_complex_coefficients() {
    assert_eq!(body("tf([1e5 12345 1234.5],[1 1e10])")[..3], ["  100000 s^2 + 12345 s + 1234", "  ---------------------------", "           s + 1e10"]);
    assert_eq!(body("tf(-5,-2)")[0], "  2.5");
    assert_eq!(body("tf(0,[1 2])"), ["  0", "", "Continuous-time transfer function."]);
    // Rounding is not shown as a coefficient of 1.
    assert_eq!(body("tf([1+1e-13 -1-1e-13],[1 3])")[0], "  s - 1");
    assert_eq!(body("tf([-1i 1],[1 2])")[0], "  (-0-1i) s + 1");
}

#[test]
fn display_of_complex_factors() {
    let lines = |src: &str| body(src)[..3].iter().map(|l| l.trim().to_string()).collect::<Vec<_>>();
    // Real roots, conjugate pairs and then the others.
    assert_eq!(lines("zpk([1i 1i],[-1i -1i -1],2)"), ["2 (s-i)^2", "-------------", "(s+1) (s+i)^2"]);
    assert_eq!(lines("zpk([1+2i 1-2i 1+2i],0,1)")[0], "(s^2 - 2s + 5) (s-(1+2i))");
    assert_eq!(lines("zpk(2i,1+1i,1,0.1,'Variable','z^-1')"), ["(1 - 2iz^-1)", "----------------", "(1 - (1+1i)z^-1)"]);
    // A root that is zero but for rounding.
    assert_eq!(lines("zpk(1e-10,1e10,-1e10)")[0], "-1e10 s");
    assert_eq!(lines("zpk(1,-1e-5,1)")[2], "(s+1e-05)");
    assert_eq!(lines("zpk(1i,-2,3,'DisplayFormat','time constant')"), ["(0-1.5i) (1+is)", "---------------", "(1+0.5s)"]);
    // w stays in its place.
    let text = body("zpk(0.5,[0.2 0.9 1],3,0.1,'DisplayFormat','frequency')");
    assert_eq!(text[2..], ["  (1+w/8) (1+w) w", "", "with w = (z-1)/Ts", "", "Sample time: 0.1 seconds", "Discrete-time zero/pole/gain model."]);
}

#[test]
fn multiple_roots_of_a_tf_are_equal() {
    assert_eq!(body("zpk(tf(1,[1 3 3 1]))")[2], "  (s+1)^3");
    assert_eq!(body("zpk(tf(1,[1 4 6 4 1]))")[2], "  (s+1)^4");
    // Worked out by hand: a double pair, and roots that are only close.
    assert_eq!(body("zpk(tf(1,poly([-1+2i -1-2i -1+2i -1-2i])))")[2], "  (s^2 + 2s + 5)^2");
    holds("p = sort(zpkdata(zpk(tf(poly([-1 -1.001]),1)),'v'));\nassert(norm(p-[-1.001;-1]) < 1e-11)\n");
}

#[test]
fn names_that_an_assignment_ignores() {
    let about = |side: &str| format!("In the assignment \"SYS(indices) = RHS,\" ignoring the {side} names of RHS because of name conflicts with SYS.");
    let models = "M = tf({1 2;3 4},[1 1],'InputName',{'p','q'},'OutputName',{'r','s'}); A = tf(1,[1 2],'InputName','ua','OutputName','ya');\n";
    let texts = warnings(&format!("{models}M(2,2) = A;"));
    assert!(texts.len() == 2 && texts[0].contains(&about("input")) && texts[1].contains(&about("output")), "{texts:?}");
    // New channels, and a model without names.
    assert!(warnings(&format!("{models}M(3,3) = A; N = tf(3,[1 3]); N(1,1) = A;")).is_empty());
}

/// The models of the tests of assignments. The expected values are from MATLAB R2026b.
const ASSIGNED: &str = "U = tf({1 2;3 4},[1 1]); M = U; M.u = {'p','q'}; M.y = {'r','s'}; M.InputGroup.first = 1;\nA = tf(1,[1 2],'InputName','ua','OutputName','ya'); A.InputUnit = 'V'; B = A; B.InputGroup.g = 1;\nN = tf({5 6;7 8},[1 3]); N.u = {'p','z'}; N.y = {'r','s'}; W = U; W.InputUnit = {'W','W'};\nX = N; X.y = {'z','r'}; X.InputUnit = {'V','V'}; X.InputGroup.g = 2; X.InputGroup.first = 2;\nH = tf({1 2},[1 1]); H.u = {'p','q'}; H.y = 'r'; H.InputUnit = {'W','W'}; H.InputGroup.g = [1 2];\n";

#[test]
fn names_and_units_after_an_assignment() {
    // The assignment, the names of the inputs and of the outputs, the units and the groups of the
    // inputs, and what the warnings are about.
    for (src, inputs, outputs, units, groups, about) in [
        ("U(1,1) = A", "ua,", "ya,", "V,", "", ""),
        ("U(1,2) = A", ",ua", "ya,", ",V", "", ""),
        ("U(:,1) = A", ",", ",", ",", "", ""),
        ("U(3,3) = A", ",,ua", ",,ya", ",,V", "", ""),
        ("U(:,[2 1]) = N", "z,p", "r,s", ",", "", ""),
        ("U(1,1) = B", "ua,", "ya,", "V,", "g1", ""),
        ("M(1,1) = A", "p,q", "r,s", "V,", "first1", "input names,output names"),
        ("M(3,1) = A", "p,q", "r,s,ya", "V,", "first1", "input names"),
        ("M(1:2,1:2) = N", "p,q", "r,s", ",", "first1", "input names"),
        ("M(:,[2 1]) = N", "z,p", "r,s", ",", "first1", ""),
        ("M(3,3) = B", "p,q,ua", "r,s,ya", ",,V", "first1 g3", ""),
        ("W(1,1) = A", "ua,", "ya,", "W,W", "", "input units"),
        ("M([2 1],:) = X", "p,q", "r,z", "V,V", "first1", "input names,input groups"),
        ("M(:,1) = X(:,2)", "z,q", "r,s", "V,", "first1 g1", "output names"),
        ("M(1:2,1:2) = X", "p,q", "r,s", "V,V", "first1", "input names,input groups,output names"),
        ("M(1,2) = X(1,2)", "p,q", "r,s", ",V", "first1  2 g2", "input names,output names"),
        ("M(1,[2 2]) = X(1,:)", "p,q", "r,s", ",V", "first1  2 g2", "input names,output names"),
        ("H(:,2) = A", "p,ua", "r", "W,V", "g1  2", "output names"),
        ("H(1,2) = A", "p,q", "r", "W,W", "g1  2", "input names,input units,output names"),
        ("H(1,:) = X(1,:)", "p,q", "z", "W,W", "g1  2", "input names,input units,input groups"),
        ("U(1,2).InputName = 'x'", ",x", ",", ",", "", ""),
        ("M(1,2).InputName = 'x'", "p,q", "r,s", ",", "first1", "input names"),
        ("M(1,2).InputName = ''", "p,q", "r,s", ",", "first1", ""),
        ("M(:,2).InputName = 'k'", "p,k", "r,s", ",", "first1", ""),
        ("U(1,2).InputGroup.z = 1", ",", ",", ",", "z2", ""),
        ("M('s',:) = []", "p,q", "r", ",", "first1", ""),
        ("M(:,{'p'}) = []", "q", "r,s", "", "", ""),
        ("M('r','q') = A", "p,q", "r,s", ",V", "first1", "input names,output names"),
    ] {
        let about: Vec<&str> = about.split(',').filter(|t| !t.is_empty()).collect();
        let shown = warnings(&format!("{ASSIGNED}{src};"));
        assert!(shown.len() == about.len() && shown.iter().zip(about).all(|(w, what)| w.contains(&format!("ignoring the {what} of RHS"))), "{src}: {shown:?}");
        let result = &src[..1];
        let groups_of = "strjoin(cellfun(@(f) [f num2str(G.InputGroup.(f))],fieldnames(G.InputGroup)','UniformOutput',false),' ')";
        assert_eq!(
            value(&format!("{ASSIGNED}warning('off','all')\n{src};\nG = {result};\nv = strjoin([{{strjoin(G.u',','),strjoin(G.y',','),strjoin(G.InputUnit',',')}} {{{groups_of}}}],'|');")),
            format!("{inputs}|{outputs}|{units}|{groups}"),
            "{src}"
        );
    }
}

/// The text in `v` after a script, or the identifier of its error.
fn value(src: &str) -> String {
    let mut it = Interpreter::new();
    it.run_source(&format!("try\n{src}\ncatch e, v = e.identifier; end")).unwrap();
    it.get_var("v").unwrap().text().unwrap()
}

#[test]
fn states_after_an_assignment() {
    let models = "S = append(ss(-1,1,1,0),ss(-2,1,1,0)); S.StateName = {'a','b'}; S.StateUnit = {'m','s'};\nT = ss([-1 0;0 -2],ones(2),ones(2),0); T.StateName = {'a','b'}; K = ss(-7,1,1,0,'StateName','k');\n";
    for (src, names, units, poles) in [
        ("S(1,1) = K", "b,k", "s,", "-2 -7"),
        ("S(1,2) = K", "b,a,k", "s,m,", "-2 -1 -7"),
        ("S(2,2) = K", "a,k", "m,", "-1 -7"),
        ("S(3,3) = K", "a,b,k", "m,s,", "-1 -2 -7"),
        ("S(1,1) = 5", "b", "s", "-2"),
        ("S(:,1) = [K;K]", "b,k,k", "s,,", "-2 -7 -7"),
        ("S(1,1) = tf(1,[1 2])", "b,", "s,", "-2 -2"),
        ("T(1,1) = K", "a,b,a,b,k", ",,,,", "-1 -2 -1 -2 -7"),
        ("T(1,2) = 0", "a,b,a,b", ",,,", "-1 -2 -1 -2"),
        ("T(:,2) = [K;1]", "a,b,k", ",,", "-1 -2 -7"),
        ("T(1,1).StateName = {'c','d'}", "a,b,a,b,c,d", ",,,,,", "-1 -2 -1 -2 -1 -2"),
    ] {
        let result = &src[..1];
        holds(&format!("warning('off','all')\n{models}{src};\nG = {result};\nassert(isequal({{strjoin(G.StateName',','),strjoin(G.StateUnit',','),diag(G.A)'}},{{'{names}','{units}',[{poles}]}}))\n"));
    }
    assert_eq!(value(&format!("{models}S(1,1).StateName = 'z';")), "Control:ltiobject:ssProperties3");
}

#[test]
fn subscripts_with_names() {
    for src in ["M('r','p') = 7;", "M(\"r\",\"p\") = 7;", "M('r','first') = 7;", "M(1,{'p'}) = 7;"] {
        holds(&format!("{ASSIGNED}{src}\nassert(isequal(M.num,{{7 [0 2];[0 3] [0 4]}}) && isequal(M.u,{{'p';'q'}}))\n"));
    }
    holds(&format!("{ASSIGNED}M({{'s','r'}},1) = [7;8];\nassert(isequal(M.num(:,1),{{8;7}}))\nR = M({{'s','r'}},\"q\");\nassert(isequal(R.y,{{'s';'r'}}) && isequal(R.u,{{'q'}}))\n"));
    for (src, id) in [
        ("M('no',1) = 7;", "subsref7"),
        ("M(1,'r') = 7;", "subsref7"),
        ("M('',1) = 7;", "subsref7"),
        ("M({1},1) = 7;", "subsref7"),
        ("M({},1) = 7;", "subsref6"),
        ("M('r') = 7;", "subsref4"),
        ("M('no',:) = [];", "subsref7"),
        ("v = M('',1);", "subsref7"),
        ("v = M({},1);", "subsref6"),
        ("v = M('r');", "subsref4"),
    ] {
        assert_eq!(value(&format!("{ASSIGNED}{src}")), format!("Control:ltiobject:{id}"), "{src}");
    }
    // One subscript goes through the inputs of a model with one output.
    for (src, sizes, numerators) in [
        ("R = H(2);", "[1 1]", "{[0 2]}"),
        ("R = H([2 1]);", "[1 2]", "{[0 2] [0 1]}"),
        ("R = H('q');", "[1 1]", "{[0 2]}"),
        ("R = H; R(2) = 5;", "[1 2]", "{[0 1] 5}"),
        ("R = H; R(3) = 5;", "[1 3]", "{[0 1] [0 2] 5}"),
        ("R = H; R(2) = [];", "[1 1]", "{[0 1]}"),
        ("R = H.'; R(2) = 5;", "[2 1]", "{[0 1];5}"),
        ("R = H; R('q') = 5;", "[1 2]", "{[0 1] 5}"),
    ] {
        holds(&format!("{ASSIGNED}{src}\nassert(isequal(size(R),{sizes}) && isequal(R.num,{numerators}))\n"));
    }
    assert_eq!(value(&format!("{ASSIGNED}v = H(3);")), "Control:ltiobject:subsref2");
    // Not recorded: the message of `H(:)` is also about deletion, and a group refuses repeated channels.
    assert_eq!(value(&format!("{ASSIGNED}H(:) = [];")), "Control:ltiobject:subsref5");
    holds(&format!("{ASSIGNED}N.InputGroup.k = [1 2]; U(:,[2 2]) = N;\nassert(isequal(U.InputGroup.k,2))\n"));
}

#[test]
fn end_in_the_properties_of_a_model() {
    let models = "G = tf([1 2],[1 3]); M = tf({[1 2] 2;3 4},[1 1]); M.u = {'p','q'}; Z = zpk([-1 -2],[-3 -4 -5],2); S = ss([1 2;3 4],[1;1],[1 0],0); s = struct('G',G); c = {G,M};\n";
    for (src, result, value) in [
        ("G.num{1}(end) = 9", "G.num{1}", "[1 9]"),
        ("G.num{end}(end+1) = 9", "G.num{1}", "[1 2 9]"),
        ("M.num{end,1}(end) = 9", "M.num{2,1}", "[0 9]"),
        ("M(1,end).num{1}(end) = 9", "M.num{1,2}", "[0 9]"),
        ("M.InputName{end} = 'w'", "M.InputName", "{'p';'w'}"),
        ("M.u{end} = 'w'", "M.InputName", "{'p';'w'}"),
        ("Z.z{1}(end) = []", "Z.Z{1}", "-1"),
        ("Z.p{1}(end+1) = -6", "Z.P{1}", "[-3;-4;-5;-6]"),
        ("S.a(end) = 7", "S.A", "[1 2;3 7]"),
        ("s.G.num{1}(end+1) = 9", "s.G.num{1}", "[1 2 9]"),
        ("c{end}(1,end).num{1}(end) = 9", "c{2}.num{1,2}", "[0 9]"),
        ("G.UserData{end+1} = 4", "G.UserData", "{4}"),
        ("[M.InputName{1:2}] = deal('a','b')", "M.InputName", "{'a';'b'}"),
    ] {
        holds(&format!("{models}{src};\nassert(isequal({result},{value}))\n"));
    }
    for (src, id) in [
        ("M.InputName{end+1} = 'w';", "Control:ltiobject:ltiProperties05"),
        ("S.a(end+1,:) = [1 1];", "Controllib:general:ssProperties4"),
        ("G.InputGroup.a(end+1) = 1;", "MATLAB:nonExistentField"),
        ("G.UserData.x(end+1) = 4;", "MATLAB:structRefFromNonStruct"),
        ("G.num{2}(end+1) = 9;", "MATLAB:badsubscript"),
    ] {
        assert_eq!(value(&format!("{models}{src}")), id, "{src}");
    }
    // This `end` is that of another variable.
    holds(&format!("{models}k = 1:3; G.UserData = struct('a',1);\nG.UserData.x(k(end)) = 5;\nassert(isequal(G.UserData.x,[0 0 5]))\n"));
    // Through the properties of graphics objects.
    holds(&format!("{models}f = figure('Visible','off'); ax = axes(f); ax.XLim = [0 1];\nf.CurrentAxes.XLim(end) = 33;\nax.Title.UserData = [1 2 3]; ax.Title.UserData(end+1) = 4;\nassert(isequal(ax.XLim,[0 33]) && isequal(ax.Title.UserData,1:4))\nf.UserData = M; f.UserData(1,'q') = 6;\nassert(isequal(f.UserData.num{{1,2}},6))\nset(f,'UserData',G)\nassert(isa(f.UserData,'tf'))\n"));
    // A struct has no such errors.
    holds("s.a = 1;\ns.b(end+1) = 4; s.c.d(end+1) = 5;\nassert(isequal(s.b,4) && isequal(s.c.d,5))\n");
}

#[test]
fn unit_of_time_and_display_format_of_combinations() {
    let models = "g = tf(1,[1 1],'TimeUnit','minutes'); h = tf(1,[1 1],'TimeUnit','hours'); K = tf([1 2;3 4]); L = tf(5); L.TimeUnit = 'hours'; M = tf({1 2;3 4},[1 1]);\n";
    for (src, unit) in [
        ("x = K; x(1,1) = g;", "minutes"),
        ("x = K; x(1,1) = L;", "seconds"),
        ("x = g; x(2,2) = L;", "minutes"),
        ("x = g; x(1,1) = 5;", "minutes"),
        ("x = K*g;", "minutes"),
        ("x = g\\K;", "minutes"),
        ("x = ss(K)*g;", "minutes"),
        ("x = [K K*g];", "minutes"),
        ("x = append(K,g);", "minutes"),
        ("x = L*K;", "hours"),
        ("x = K*L;", "seconds"),
        ("x = L*[1 2;3 4];", "hours"),
    ] {
        assert_eq!(value(&format!("{models}{src} v = x.TimeUnit;")), unit, "{src}");
    }
    // The unit is checked before the sample time.
    for src in ["M(1,1) = g;", "g(2,2) = h;", "x = K*g*h;", "M(1,1) = tf(1,[1 1],.1,'TimeUnit','hours');"] {
        assert_eq!(value(&format!("{models}{src}")), "Control:combination:TimeUnitMismatch", "{src}");
    }
    let models = "R = zpk(.5,.3,2,.1); F = R; F.DisplayFormat = 'frequency'; T = R; T.DisplayFormat = 'time'; V = zpk(.2,.1,1,.1,'Variable','z^-1'); F2 = [F F];\n";
    for (src, format) in [
        ("x = R*F;", "frequency"),
        ("x = F+R;", "frequency"),
        ("x = F*T;", "time constant"),
        ("x = [R F T];", "time constant"),
        ("x = feedback(R,F);", "frequency"),
        ("x = [R R]; x(1,1) = F;", "frequency"),
        ("x = F2; x(1,1) = R;", "frequency"),
    ] {
        assert_eq!(value(&format!("{models}{src} v = x.DisplayFormat;")), format, "{src}");
    }
    for src in ["x = F*V;", "x = V*F2;", "x = F+V;", "x = [F V];", "x = append(F,V);", "x = feedback(F,V);", "x = F/V;", "F2(1,1) = V;"] {
        assert_eq!(value(&format!("{models}{src}")), "Control:ltiobject:zpkProperties3", "{src}");
    }
}

#[test]
fn models_changed_by_functions() {
    let models = "G = tf([1 2],[1 3]); s = struct('G',G); c = {G}; M = tf({1 2;3 4},[1 1],'InputName',{'p','q'});\n";
    holds(&format!("{models}set(G,'Ts',.5)\nassert(G.Ts == .5 && isequal(getfield(M,{{1,2}},'num'),{{[0 2]}}) && isequal(getfield(s,'G','den'),{{[1 3]}}))\nx = setfield(G,'num',{{1}},{{[7 8]}});\nassert(isequal(x.num,{{[7 8]}}))\n"));
    for (src, id) in [
        ("set(G,'Ts',nowhere)", "MATLAB:UndefinedFunction"),
        ("set(s.G,'Ts',.5)", "Control:ltiobject:setLTI5"),
        ("set(c{1},'Ts',.5)", "Control:ltiobject:setLTI5"),
        ("set(tf(1),'Ts',.5)", "Control:ltiobject:setLTI5"),
        ("getfield(M,{3,1},'num');", "Control:ltiobject:subsref2"),
        ("getfield(G,'n');", "MATLAB:class:AmbiguousProperty"),
        ("getfield(G,'foo');", "MATLAB:noSuchMethodOrField"),
    ] {
        assert_eq!(value(&format!("{models}{src}")), id, "{src}");
    }
    holds(&format!("{models}M.y = {{'r','s'}};\nx = setfield(M,{{'r','q'}},7);\nassert(isequal(size(x),[2 2]) && isequal(x.num{{1,2}},7) && isequal(getfield(M,{{'s','p'}},'num'),{{[0 3]}}))\n"));
    holds("assert(exist('bode','class') == 0 && exist('tf','class') == 8 && exist('nothing_here') == 0)\nassert(exist('bode') > 0 && exist('feedback') > 0 && exist('damp') > 0)\n");
}

#[test]
fn warnings_come_before_the_next_output() {
    let models = "A = tf(1,[1 1],'OutputName','ya'); B = tf(1,[1 2],'OutputName','yb');\n";
    for src in ["C = horzcat(A,B);", "C = cat(2,A,B);", "C = isempty([A B]);", "C = {[A B]};", "C = cellfun(@(G) isempty([G B]),{A});", "C = setfield([A;B],'OutputName',{'a','a'});"] {
        let mut it = Interpreter::new();
        it.run_source(&format!("{models}{src} disp('after')")).unwrap();
        let shown: Vec<_> = it.take_outputs().into_iter().map(|o| matches!(o.kind, OutputKind::Warning(_))).collect();
        assert_eq!(shown, [true, false], "{src}");
    }
    assert!(warnings(&format!("{models}C = vertcat(A.',B.');")).is_empty());
    // Once, although the part is also looked at for `end`.
    assert_eq!(warnings("M = tf({1 2},[1 1],'InputName',{'p','q'}); M(:,[1 1]).num{1,1}(end) = 9;"), ["Some I/O names have been duplicated."]);
    let mut it = Interpreter::new();
    it.run_source("F = zpk(.5,.3,2,.1,'InputName','a','DisplayFormat','frequency'); F = [F 2*F];\nV = zpk(.2,.1,1,.1,'Variable','z^-1','InputName','v'); F.InputName = {'a','b'};\ntry, F(1,1) = V; catch, disp('caught'), end").unwrap();
    let shown: Vec<_> = it.take_outputs().into_iter().map(|o| matches!(o.kind, OutputKind::Warning(_))).collect();
    assert_eq!(shown.last(), Some(&false));
}

/// Whether `[Gm,Pm,Wcg,Wcp]` of `margin(G)` are those MATLAB R2026b gives, up to `within`, relative.
/// MATLAB's come from samples and are up to 0.04 % away from the exact ones, more where the model
/// itself is sensitive to rounding.
fn margins(model: &str, expected: &str, within: f64) {
    holds(&format!("{model}[a,b,c,d] = margin(G); v = [a b c d]; e = {expected};\nk = isfinite(e);\nassert(isequaln(v(~k),e(~k)) && all(abs(v(k)-e(k)) <= {within}*abs(e(k))))\n"));
}

#[test]
fn discrete_margins_up_to_the_nyquist_frequency() {
    for (gain, expected) in [
        (0.9, "[2.2111 63.679 3.1416 0.93859]"),
        (1.1, "[1.8091 56.877 3.1416 1.1714]"),
        (1.5, "[1.3267 41.333 3.1416 1.7076]"),
        (1.9, "[1.0474 17.383 3.1416 2.5379]"),
    ] {
        margins(&format!("G = tf({gain},[1 -.99],1);\n"), expected, 4e-4);
    }
    margins("G = tf(1,conv([1 -.995],[1 -.99]),1);\n", "[0.014955 -59.508 0.12257 1.0516]", 4e-4);
    margins("G = tf(.1,[1 -.9999],1);\n", "[19.999 87.191 3.1416 0.10005]", 4e-4);
    holds("G = tf(.01,[1 -.99],1);\nassert(all(abs([bandwidth(G,-39) bandwidth(G,-41) bandwidth(G,-45)]./[0.9287 1.198 2.2106]-1) < 4e-4))\n");
}

#[test]
fn discrete_margins_far_below_the_nyquist_frequency() {
    for (gain, expected) in [
        ("1", "[2e+06 90 3.1416e+06 1.0001]"),
        (".1", "[2e+07 90 3.1416e+06 0.1]"),
        (".05", "[4e+07 90 3.1416e+06 0.05]"),
        (".01", "[2e+08 90 3.1416e+06 0.01]"),
    ] {
        margins(&format!("G = tf({gain}*1e-6,[1 -1],1e-6);\n"), expected, 4e-4);
    }
    // The crossover is at 1e-4 rad/s for each sample time and class.
    holds("for ts = [1e-6 1e-3 1 100]\n  for G = {tf(1e-4*ts,[1 -1],ts), zpk([],1,1e-4*ts,ts), ss(1,1e-4*ts,1,0,ts)}\n    [~,p,~,w] = margin(G{1});\n    assert(abs(w/1e-4-1) < 1e-4 && abs(p-90) < 1)\n  end\nend\n");
}

#[test]
fn margins_near_multiple_poles_at_one() {
    let g = "G = tf([4.9209904949609751e-05 -4.9892611432511558e-05 -4.7649262961968475e-05 4.8332066986622735e-05],[1 -3.9512294245007142 5.8536882735021418 -3.8536882735021418 0.95122942450071402],1e-3);\n";
    for class in ["", "G = zpk(G);\n", "G = ss(G);\n"] {
        margins(&format!("{g}{class}"), "[0.26067 41.26 1.0211 2.3574]", 4e-4);
    }
    // The exact gain margin of these coefficients is 6.5329; MATLAB is 0.2 % away from it.
    let g = "G = tf([5560706.0238107853 -31382889.889841612 73586631.196642295 -91731540.036500618 64093146.587936975 -23787984.542041779 3661930.6600615168],[1 -4.8247022528007477 9.5465789530866179 -9.858058889501331 5.5540859962420255 -1.5957582892938005 0.17792556489828884],1);\n";
    for class in ["", "G = zpk(G);\n"] {
        margins(&format!("{g}{class}"), "[6.5453 171.65 0.0058396 0.00792]", 1e-2);
    }
}

#[test]
fn integrators_with_a_rounding_error() {
    // The denominator is -5.6e-17 at z = 1, and MATLAB also takes that for the gain.
    let models = "G = tf([1 0 0],conv([1 -1],[1 -.3]),.1); Z = zpk([0 0],[1 .3],1,.1);\n";
    holds(&format!("{models}assert(dcgain(G) < -1e16 && dcgain(Z) == Inf && bandwidth(G) == Inf && isnan(bandwidth(Z)))\n"));
    for scaled in ["G = G*.05;\n", "G = Z*.05;\n"] {
        margins(&format!("{models}{scaled}"), "[Inf 90.296 NaN 0.71337]", 4e-4);
    }
    // A slow pole is no integrator: the gain falls at its frequency.
    holds("G = tf(1e-9,[1 -(1-1e-9)],1);\nassert(abs(bandwidth(G)/(sqrt(10^.3-1)*1e-9)-1) < 1e-3)\n");
}

#[test]
fn margins_of_slow_and_multiple_roots() {
    // Slow poles are no integrators: the coefficients and the gain at w = 0, which is 1, are exact.
    let slow = "a = 1-2^-12; P = conv(conv([1 -a],[1 -a]),conv([1 -a],[1 -a])); G = tf(2^-48,P,1);\n";
    holds(&format!("{slow}assert(abs(bandwidth(G)/1.0601e-4-1) < 1e-3)\n"));
    margins(&format!("{slow}G = G*-.5;\n"), "[2 Inf 0 NaN]", 1e-9);
    margins("a = 1-2^-12; G = tf(-2^-49,conv(conv([1 a],[1 a]),conv([1 a],[1 a])),1);\n", "[2 Inf pi NaN]", 1e-9);
    // Three equal lags of 60 degrees each.
    margins("a = 1-2^-16; G = tf(.5*(2*(1-a))^3,[1 -3*a 3*a^2 -a^3],1);\n", "[2 26.9 2.6429e-5 1.8814e-5]", 1e-2);
    // Equal pairs with little damping, evaluated with 70 digits.
    margins("G = ss(zpk(-2.6,repmat([-.02415+11.5i -.02415-11.5i],1,5),1));\n", "[0.0152269138 158.563 11.4807958 11.4328669]", 1e-6);
    margins("G = zpk([],repmat([-2.88e-6+240i -2.88e-6-240i],1,2),1);\n", "[1.91102976e-6 -179.8415872 240 240.0020833]", 1e-6);
    // A zero on the axis is no crossing, and neither is what is left of a cancelled integrator.
    margins("G = ss(zpk([.67i -.67i],[-17.33 -.02+13.61i -.02-13.61i],22000));\n", "[Inf -2.5570424 NaN 0.77103066]", 1e-6);
    margins("G = tf(zpk([1 .71],[1 1 .17],1,1));\n", "[1.3684211 100.33077 pi 0.90723335]", 1e-6);
    holds("G = ss(zpk([-5e5 -6e7 -8e7 -6e7],[-6e5 -3e5],.1));\nassert(abs(bandwidth(G)/328322.85-1) < 1e-6)\n");
}

#[test]
fn rounding_near_integrators_is_no_crossing() {
    // Near w = 0 the imaginary part of these is only rounding; exact arithmetic finds no crossing.
    margins("G = tf(1e-3*[1 -1],[1 -3 3 -1],1);\n", "[Inf -1.81193 NaN 0.0316241]", 1e-4);
    margins("G = tf(1e-5*conv([1 -1],[1 -.8]),[1 -3 3 -1],1);\n", "[222222 0.3241 pi 0.001414]", 1e-3);
    margins("ts = 1e-7; G = ss([1 ts;0 1],[ts^2/2;ts],[1 0],0,ts);\n", "[Inf -2.86e-6 NaN 1]", 1e-2);
    margins("G = ss2ss(ss(zpk([],[0 0 -.2 -20],1)),[1 0 -2 2;-1 -1 -1 -1;-2 2 1 0;-2 1 -1 -1]);\n", "[Inf -61.37222 NaN 0.3515658]", 1e-6);
    // A sampled double integrator with a PD controller, a stable loop.
    let pd = "t = .01; q = .03; k = q^2/2; m = k*1.2/q/t; C = tf([k+m -k-2*m m],[1 -1 0],t); P = tf(t^2/2*[1 1],[1 -2 1],t);\n";
    for class in ["tf", "zpk", "ss"] {
        margins(&format!("{pd}G = {class}(C*P);\n"), "[11108.3 45.3364 157.067 0.0253047]", 1e-3);
    }
}

// ---- zeros and gain of ss models, where rounding decides ---------------------------------------

/// That the zeros, the gain and the numerator of the model `S` are those of the zpk model `Z`.
const SAME_ZEROS: &str = "function same_zeros(S,Z,tol)\n  z = Z.Z{1}(:); k = Z.K;\n  [x,g] = zero(S); H = zpk(S);\n  assert(numel(x) == numel(z) && abs(g/k-1) <= tol)\n  assert(norm(esort(x)-esort(z)) <= tol*max(1,norm(z)))\n  assert(numel(H.Z{1}) == numel(z) && abs(H.K/k-1) <= tol)\nend\n";

/// The values are those that MATLAB R2026b gives in the difftest case `corner_ss_zeros`.
#[test]
fn ss_zeros_at_high_relative_degrees() {
    holds("S = ss([1 -2 14 4;26 -20 99 25;9 -6 35 10;-24 16 -92 -26],[1;5;2;-5],[-1 -1 -2 -2],0);\n[z,k] = zero(S); n = tfdata(tf(S),'v');\nassert(isempty(z) && abs(k-1) < 1e-11 && isequal(n(1:4),zeros(1,4)) && abs(n(5)-1) < 1e-11)\nassert(abs(dcgain(tf(S))-1/24) < 1e-11)\n");
    holds(&format!("Z = zpk(-6,[-8+16i -8-16i -2+11i -2-11i -8+5i -8-5i -21],1); S = ss(Z);\nsame_zeros(S,Z,1e-12)\nn = tfdata(tf(S),'v');\nassert(isequal(n(1:6),zeros(1,6)) && norm(n(7:8)-[1 6]) < 1e-11)\n[~,p] = bode(S,[1 100]);\nassert(norm(squeeze(p)-[-8.2878;-510.7]) < 1e-2)\n{SAME_ZEROS}"));
    // One zero and up to six more poles, also in states that are all mixed.
    holds(&format!("for d = 1:6\n  n = d+1; v = (1:n)'; H = eye(n)-2*(v*v')/(v'*v);\n  for j = 1:6:60\n    Z = zpk(-(mod(5*j,19)+1.5),-(mod(j*(3:2:2*n+1)+(1:n).^2,23)+1),1); S = ss(Z);\n    same_zeros(S,Z,1e-9)\n    same_zeros(ss(H*S.A*H,H*S.B,S.C*H,S.D),Z,1e-6)\n  end\nend\n{SAME_ZEROS}"));
    // Equal pairs with little damping.
    holds(&format!("Z = zpk(-2.6,repmat([-.02415+11.5i -.02415-11.5i],1,5),1);\nsame_zeros(ss(Z),Z,1e-9)\n{SAME_ZEROS}"));
}

#[test]
fn ss_zeros_far_from_the_poles() {
    // Slow zeros and fast poles, also with multiple and complex zeros.
    for z in ["zpk([-1 -2 -5],[-1e4 -1e4 -1e4 -1e5],1)", "zpk([-1 -2 -5],[-1e4 -2e4 -3e4 -1e5],1)", "zpk([-1 -2 -5],[-1e5 -1e5 -1e5 -1e6],1)", "zpk([-1+2i -1-2i -3],[-1e4 -2e4 -3e4 -1e5],1)", "zpk([0 0 -3],[-1e4 -2e4 -3e4 -1e5],1)"] {
        holds(&format!("Z = {z};\nsame_zeros(ss(Z),Z,1e-6)\n{SAME_ZEROS}"));
    }
    // More zeros than poles.
    for z in ["zpk([-1 -10 -20 -30],-1e5,1e5)", "zpk([-1 -2 -3 -4],-1e4,1)", "zpk([-1 -2 -3 -4],-1e6,1)", "zpk([-1+2i -1-2i -3 -4],-1e6,1)", "zpk([0 0 -3],-1e5,2)"] {
        holds(&format!("Z = {z};\nsame_zeros(ss(Z),Z,1e-6)\nassert(abs(dcgain(zpk(ss(Z)))-dcgain(Z)) <= 1e-9*abs(dcgain(Z)))\nw = [.01 1 1e3 1e7]; a = squeeze(bode(Z,w)); b = squeeze(bode(ss(Z),w));\nassert(all(abs(a-b) <= 1e-9*a))\n{SAME_ZEROS}"));
    }
    holds("G = zpk([],[-10 -1e4 -1e6 -1e7],1e18); H = inv(ss(G));\nassert(norm(esort(zero(H))./[-10;-1e4;-1e6;-1e7]-1) < 1e-9 && abs(dcgain(tf(H))-1) < 1e-9)\n");
    holds("warning('off','all');\nz = zero(ss(zpk({[-1 -2 -3 -4] [];[] -5},{-1e5 -1;-1 -6},[1 0;0 1])));\nassert(norm(esort(z)-(-1:-1:-5)') < 1e-9)\n");
}

#[test]
fn ss_with_very_different_sizes() {
    holds("G = ss(diag([-1 -1]),[1;1],[1 1],0); G.E = diag([1e4 1e-12]);\np = esort(pole(G));\nassert(abs(p(1)+1e-4) < 1e-15 && abs(p(2)/1e12+1) < 1e-12)\nassert(abs(evalfr(G,1e12i)-(.5-.5i)) < 1e-9 && abs(bode(G,1e12)-sqrt(.5)) < 1e-9)\n");
    holds("G = ss([-1e6 0;0 -1e-11],[1e6;1e-11],[1 1],0); G.E = diag([1 0]);\nassert(abs(dcgain(G)-2) < 1e-14 && abs(pole(G)/1e6+1) < 1e-14)\n");
    holds("G = append(ss(0,1,1,0),ss(-10,10,1,0),ss([0 1;-1e18 -1e8],[0;1e18],[1 0],0));\nassert(isequal(isinf(dcgain(G)),logical(diag([1 0 0]))) && isequal(evalfr(G,0),Inf(3)))\nd = dcgain(G);\nassert(abs(d(2,2)-1) < 1e-14 && abs(d(3,3)-1) < 1e-14)\n");
    // Complex matrices in states of different sizes.
    holds("B = [1i 1 0;1 2 1;1 1 -1];\nfor s = [1 1e4 1e5 1e6]\n  T = diag([1 s s^2]); G = ss(T\\B*T,T\\[1;0;0],[1 0 0]*T,0);\n  assert(norm(sort(real(pole(G)))-[-1.2186;-.47867;2.6973]) < 1e-4 && abs(bode(zpk(G),1)-1.8439) < 1e-4)\nend\n");
    holds("assert(isnan(evalfr(ss(-1,1,1,0),NaN)) && isnan(evalfr(tf([2 1],[1 1]),NaN)) && isnan(evalfr(zpk([],-1,1),NaN)))\n");
}

#[test]
fn inverse_of_several_channels_keeps_the_values() {
    holds("N = tf({[-.2 -.6 -.6 .2],1.1;[-1.1 .3],[.7 -1 -.2 .8]},{[1 .4 0 0],[1 .2 -.7 -.6];[1 0],[1 -1 -1.4 1.9]});\nx = .5+.5i; v = [-.38444-.045998i -.70587-.010028i;-.61275-.23976i .82126-.52601i];\nfor M = {inv(N) inv(zpk(N)) inv(ss(N))}\n  assert(norm(evalfr(M{1},x)-v) < 2e-5)\nend\n");
}

#[test]
fn ss_zeros_that_a_small_direct_term_makes_large() {
    // The direct term is a rounding error here, which must not give a zero.
    holds("[z,k] = zero(ss2ss(ss(zpk([],[-8 -2 -1],1)),[3 2 -3;-3 2 0;-3 -1 1]));\nassert(isempty(z) && abs(k-1) < 1e-12)\n");
    // And here it is not, although it is as small.
    for z in ["zpk([-9e7+1e7i -9e7-1e7i],[-3 -1.4 -1.6 -2+4.5i -2-4.5i],1)", "zpk([-8e6 -6e7],[-8+10i -8-10i -85],1e-10)", "zpk([-1.2e6 -2.1e6 -1.6e6+1.7e6i -1.6e6-1.7e6i],[-1.2e6 -.7e6 -1.8e6+1.4e6i -1.8e6-1.4e6i -.3e6 -.4e6 -.1e6],1)"] {
        holds(&format!("Z = {z};\nsame_zeros(ss(Z),Z,1e-6)\n{SAME_ZEROS}"));
    }
    // Rounding makes these zeros less exact, but none of them is lost.
    holds("G = ss(zpk([-1.4e9 -5e8 -3e8 -3e8],[-1.6e9 -6e8+3e8i -6e8-3e8i -1e9+1.1e9i -1e9-1.1e9i -8e8],1));\n[z,k] = zero(G);\nassert(numel(z) == 4 && abs(k-1) < 1e-6 && abs(dcgain(tf(G))/dcgain(G)-1) < 1e-6)\n");
    holds("G = ss(tf([1e-12 3e-6 2],[1 6 11 6])); z = zero(G);\nassert(norm(sort(z)./[-2e6;-1e6]-1) < 1e-9)\n");
    // A small zero is not one at the origin.
    holds("G = ss(tf([1 1e-5],[1 1e6 1e6]));\nassert(abs(zero(G)*1e5+1) < 1e-9 && abs(dcgain(zpk(G))*1e11-1) < 1e-9)\n");
}

#[test]
fn dcgain_of_integrators_in_mixed_states() {
    holds("assert(isequal([dcgain(ss([-1 -1;1 1],[-1;0],[1 1],0)) dcgain(ss([-2 -2;2 2],[1;0],[1 1],0)) dcgain(ss([1 1;-1 -1],[1;0],[0 -1],0))],[-Inf Inf Inf]))\n");
    holds("assert(isequal([evalfr(tf(2),NaN) evalfr(tf(2,4),NaN) evalfr(ss(2),NaN)],[2 .5 2]))\n");
}

#[test]
fn poles_and_zeros_of_states_with_very_different_sizes() {
    holds("for s = [1 1e8 1e9]\n  T = diag([1 s s^2]); G = ss(T\\[1i 1 0;1 2 1;0 1 -1]*T,T\\[1;0;0],[1 0 0]*T,0);\n  assert(abs(bode(zpk(G),1)-bode(G,1)) < 1e-9)\nend\n");
    holds("A = [1 -1 -2 -3;1 -5 1 0;0 -3 -1 -2;3 3 0 -2]; d = 10.^(9*[1 0 -1 0]);\nH = ss(diag(1./d)*A*diag(d),diag(1./d)*[0;0;1;1],[0 0 0 2]*diag(d),0);\nassert(abs(evalfr(zpk(H),1)/evalfr(H,1)-1) < 1e-9)\n");
}

#[test]
fn descriptor_models_with_a_full_e() {
    // E, A and B times the same number are the same model.
    holds("M = [4 1 1 1;1 4 1 1;1 1 4 1;1 1 1 5]; A = -diag([1 2 3 4]); p = sort(eig(M\\A));\nfor s = [1 1e3 1e6 1e9]\n  G = ss(s*A,s*[1;0;0;0],[1 0 0 0],0); G.E = s*M;\n  assert(norm(sort(pole(G))-p) < 1e-12)\nend\n");
    holds("H = ss(-eye(8),ones(8,1),ones(1,8),0); H.E = 1e3*(eye(8)+ones(8));\nassert(abs(evalfr(zpk(H),1e-3i)/evalfr(H,1e-3i)-1) < 1e-12)\n");
    // -(s+3)/((s+1)(s+2)) with a singular E.
    holds("G = ss([1 1 0 -4;3 2 -2 -18;-2 4 17 27;1 6 16 6],[1;2;-4;-3],[0 0 0 1],0);\nG.E = [1 3 6 1;2 7 15 5;-3 -11 -24 -9;-1 -4 -9 -4];\n[z,k] = zero(G);\nassert(abs(z+3) < 1e-9 && abs(k+1) < 1e-9 && norm(sort(pole(G))-[-2;-1]) < 1e-9)\n");
    // Rounding in the states that E does not have must not become a NaN.
    holds("rng(141); r = -5*rand(1,5);\nH = ss(zpk({r(1:2);r([1 3])},{r(4);r(5)},[1;2])); n = size(H.A,1);\nfor t = 1:20\n  [T,~] = qr(randn(n)); [V,~] = qr(randn(n)); T = diag(10.^(6*rand(1,n)-3))*T;\n  G = ss(T*H.A*V,T*H.B,H.C*V,H.D); G.E = T*H.E*V;\n  assert(all(isfinite(pole(G))) && all(isfinite(zero(G))))\nend\n");
}

#[test]
fn zeros_of_improper_ss_from_a_tf() {
    for z in ["zpk([-1 -1e4 -2e4 -3e4 -4e4],-5,1)", "zpk([-1 -1e5 -2e5 -3e5],-5,1)"] {
        holds(&format!("Z = {z}; G = ss(tf(Z)); [x,k] = zero(G);\nassert(norm(sort(x)./sort(Z.Z{{1}}(:))-1) < 1e-6 && abs(k-1) < 1e-9)\nassert(abs(dcgain(zpk(G))/dcgain(Z)-1) < 1e-6 && abs(evalfr(zpk(G),1e6i)/evalfr(Z,1e6i)-1) < 1e-6)\n"));
    }
}

#[test]
fn ss_zeros_with_a_tiny_direct_term_that_is_exact() {
    // Lags in a row at a sample time of 1 ms, whose gain is far below the rounding error of the
    // largest entries.
    holds("for n = 5:7\n  M = expm([5*(-eye(n)+diag(ones(1,n-1),1)) [zeros(n-1,1);5];zeros(1,n+1)]*1e-3);\n  G = feedback(ss(M(1:n,1:n),M(1:n,n+1),[1 zeros(1,n-1)],0,1e-3),1);\n  [z,k] = zero(G);\n  assert(numel(z) == n-1 && abs(k/(G.C*G.B)-1) < 1e-9 && abs(evalfr(zpk(G),1.001)/evalfr(G,1.001)-1) < 1e-6)\nend\n");
    // Other states leave 1e-15 where C has zeros.
    holds("G = ss2ss(ss(tf([74.6 296],[95.004 61106.1 242458 0 0]))*ss(tf(0.318,[0.0492 1])),[1 -3 2 -1 -1;0 1 2 0 3;0 0 1 2 0;0 0 0 1 0;0 0 0 0 1]);\n[z,k] = zero(G);\nassert(abs(z+3.96782841823) < 1e-6 && abs(k-5.07526769091) < 1e-6 && abs(evalfr(zpk(G),1i)/evalfr(G,1i)-1) < 1e-6)\n");
}

#[test]
fn inverses_of_mechanical_models_in_si_units() {
    holds("M = diag([1000 10]);\nG = ss([zeros(2) eye(2);-M\\[2e10 -2e10;-2e10 2.00003e10] -M\\[1000 -1000;-1000 1200]],[zeros(2);inv(M)],[zeros(2) eye(2)],0);\nv = [66967666.667 -66667666.667;-66667666.667 66671866.667];\nassert(norm(evalfr(zpk(inv(G)),300)-v) < 1 && norm(evalfr(inv(G),300)-v) < 1)\n");
    holds("M = 1000*eye(3); K = [1e9 -1e9 0;-1e9 1.001e9 -1e6;0 -1e6 1e8]; C = [1000 -1000 0;-1000 11000 -10000;0 -10000 2e4];\nG = ss([zeros(3) eye(3);-M\\K -M\\C],[zeros(3,2);M\\[0 1;1 0;0 0]],[1 0 0 0 0 0;0 0 1 0 0 0],0);\nZ = zpk(inv(G)); Z = Z(1,1);\nassert(isscalar(Z.Z{1}) && abs(Z.Z{1}/-1e6-1) < 1e-6 && abs(Z.K/-1000-1) < 1e-9 && abs(dcgain(Z)/-1e9-1) < 1e-6)\n");
    holds("k = [1e10 1e10 1e6 1e8]; c = [1e3 1e4 1e5 1e4]; M = diag([10 10 1000 1000]);\nf = @(k) [k(1) -k(1) 0 0;-k(1) k(1)+k(2) -k(2) 0;0 -k(2) k(2)+k(3) -k(3);0 0 -k(3) k(3)+k(4)];\nG = ss([zeros(4) eye(4);-M\\f(k) -M\\f(c)],[zeros(4,1);.1;0;0;0],[0 0 0 1 0 0 0 0],0);\nassert(norm(sort(pole(inv(G)))./[-1e7;-1e6;-10]-1) < 1e-6 && abs(evalfr(zpk(inv(G)),1e3)/1.33793e10-1) < 1e-4)\n");
    // Two masses with a rigid link, whose force is a state without a derivative.
    holds("K = 1e15;\nG = ss([zeros(2) eye(2) zeros(2,1);-K*[1 -1;-1 2] -[1 -1;-1 2]*1e3 [2;1];2 1 0 0 0],[0;0;0;1;0],[0 1 0 0 0],0); G.E = blkdiag(eye(2),diag([1000 10]),0);\np = pole(G);\nassert(numel(p) == 2 && all(abs(real(p)+6.25) < 1e-3) && all(abs(abs(imag(p))/sqrt(1.25e13)-1) < 1e-6))\n");
}

#[test]
fn rounding_errors_in_the_matrices_are_not_dynamics() {
    // cos(pi/2) is 6e-17: neither a direct term with a zero at 1e17, nor a pole when it is in E.
    holds("[z,k] = zero(ss([0 1 0;-4 -0.4 3;0 0 -5],[0;cos(pi/2);5],[1 0 0],0));\nassert(isempty(z) && abs(k-15) < 1e-12)\n");
    holds("M=.5;m=.2;b=.1;I=.006;g=9.8;l=.3;p=I*(M+m)+M*m*l^2;\nA=[0 1 0 0;0 -(I+m*l^2)*b/p (m^2*g*l^2)/p 0;0 0 0 1;0 -(m*l*b)/p m*g*l*(M+m)/p 0];\nB=[0;(I+m*l^2)/p;0;m*l/p]; T=inv(ctrb(A,B));\n[z,k]=zero(ss(T*A/T,T*B,[1 0 0 0]/T,0));\nassert(norm(sort(z)-[-1;1]*sqrt(24.5)) < 1e-6 && abs(k-1.81818181818) < 1e-9)\n");
    holds("G=ss([0 1;-2 -3],[0;1],[1 0],0); G.E=[1 0;0 0.1+0.2-0.3];\nassert(abs(pole(G)+2/3) < 1e-12)\n");
    holds("[U,S,V]=svd([1 3;3 9]); G=ss(U'*[-1 2;1 -3]*V,U'*[1;0],[1 0]*V,0); G.E=S; p=pole(G); [z,k]=zero(G);\nassert(isscalar(p) && abs(p+1/21) < 1e-12 && abs(z+1/3) < 1e-12 && abs(k-9/21) < 1e-12)\n");
    holds("T=[0.6 0.8;-0.8 0.6]; G=ss2ss(ss2ss(inv(ss(-2,1,1,0)),T),T');\nassert(isempty(pole(G)) && ~isproper(G) && abs(zero(G)+2) < 1e-9)\n");
    // A hidden integrator, whose zero at the origin is 1e-15 after a change of states.
    holds("G=ss([-7.870036869470833 -4.821019955805241 -10.390023328854282 72.42377877898676 0;0 -3.2477105056487456 -3.639379065561885 17.75950960061934 0;0 0 -1.3853452064520617 10.569009329121865 0;0 0 -0.04668174960039239 -1.3853452064520606 0;0 0 0 0 0],[0.03759089450889771;0.21501742875328578;-0.6611183137888609;-0.12360018266700615;-0.707106781186549],[0.2958417257414141 0.87954081484359 0.2514532401527055 0.2750579872523632 0],0);\n[z,k]=zero(G);\nassert(numel(z) == 3 && abs(k+1.4815236519) < 1e-6)\n");
}

#[test]
fn inverse_of_a_model_in_modal_coordinates() {
    holds("m=[2 3 4]; k=1e3*[4 2 4]; K=[k(1)+k(2) -k(2) 0;-k(2) k(2)+k(3) -k(3);0 -k(3) k(3)]; M=diag(m); s=diag(1./sqrt(m));\n[P,W]=eig(s*K*s); P=s*P; I=eye(3); O=zeros(3);\nG=ss([O I;-P'*K*P -1e-3*(P'*K*P)],[0;0;0;P(3,:)'],[P(1,:) 0 0 0],0); G.E=[I O;O P'*M*P];\nH=inv(G); p=pole(H); [z,g]=zero(H);\nassert(numel(p) == 2 && all(abs(p+1000) < 1e-2) && numel(z) == 6 && abs(g-3) < 1e-6)\n");
}

#[test]
fn sums_of_zpk_models_have_no_zero_from_rounding() {
    // The leading coefficient of 0.1 + 0.2 - 0.3 is 5.6e-17.
    holds("S = zpk([],-1,.1)+zpk([],-2,.2)+zpk([],-3,-.3);\nassert(isscalar(S.Z{1}) && abs(S.Z{1}+1.5) < 1e-9 && isequal(S.P{1},[-1;-2;-3]) && abs(S.K-.4) < 1e-12)\n");
    // A difference of 1e-11 is kept, and one of 1e-13 is not.
    holds("F = @(d) zpk([],-1,1+d)-zpk([],-2,1);\na = F(1e-11); b = F(1e-13);\nassert(isscalar(a.Z{1}) && isempty(b.Z{1}) && abs(b.K-1) < 1e-9)\n");
    // Nor is a zero at -1e17 from a much smaller model.
    holds("S = zpk(-5,[-1 -2],1e-17) + zpk([],[],1);\nassert(numel(S.Z{1}) == 2 && S.K == 1)\n");
    holds("s = zpk('s'); G = s^2+2*s+10;\nassert(norm(G.Z{1}-[-1+3i;-1-3i]) < 1e-9 && G.K == 1)\n");
}

#[test]
fn a_zpk_of_coefficients_that_are_not_finite_is_nan() {
    holds("for c = {tf(1,[1 NaN]), tf([1 Inf],[1 2]), tf({1 1},{[1 NaN] [1 1]})}\n  G = zpk(c{1});\n  assert(all(isnan(G.K)) && all(cellfun(@isempty,G.Z)) && all(cellfun(@isempty,G.P)))\nend\n");
}

#[test]
fn roots_next_to_a_very_far_one_are_not_shown_as_zero() {
    holds("t = evalc('G = zpk([],[-1 -1e17],2)');\nassert(contains(t,'(s+1) (s+1e17)'))\nt = evalc('G = zpk([],[-1e-17 -1],2)');\nassert(contains(t,'s (s+1)'))\n");
}

#[test]
fn responses_at_frequencies_whose_powers_overflow() {
    holds("G = tf(1,[1 zeros(1,19) 1])*tf([1 zeros(1,19) 1],1);\n[m,p] = bode(G,[1e16 1e17]);\nassert(all(abs(m(:)-1) < 1e-9))\n");
    holds("[re,im] = nyquist(tf(1,poly(-ones(1,20))));\nassert(~any(isnan(re(:))) && ~any(isnan(im(:))))\n");
}

#[test]
fn margins_of_samples_that_are_exactly_on_a_level() {
    // The phase margin of samples of the gain, at 1, 2, 3... rad/s.
    holds("warning('off','all'); \nw = {[1 .5],1;[.5 1],2;[2 1 .5],2;[2 1 1 .5],3;[1 2 1],3;[1 2],1};\nfor k = 1:size(w,1)\n  m = w{k,1}; n = numel(m);\n  [~,~,~,c] = margin(m,-80-10*(1:n),1:n);\n  assert(c == w{k,2})\nend\nwarning('on','all')\n");
    holds("warning('off','all'); w = {[-180 -170],1;[-170 -180],2;[-190 -180 -190],2;[-170 -180 -180 -190],3;[-540 -550],1};\nfor k = 1:size(w,1)\n  p = w{k,1}; n = numel(p);\n  [~,~,c] = margin(.5*ones(1,n)./(1:n),p,1:n);\n  assert(c == w{k,2})\nend\nwarning('on','all')\n");
}

#[test]
fn state_names_of_products_with_one_channel() {
    holds("k = ss(-5,1,1,1,'StateName','k'); H = ss(-3,[1 1],[1;1],eye(2),'StateName','h');\na = k*H; b = H*k; c = H/k; d = k\\H;\nassert(isequal(a.StateName,{'k';'k';'h'}) && isequal(b.StateName,{'h';'k';'k'}))\nassert(isequal(c.StateName,{'h';'k';'';'k';''}) && isequal(d.StateName,{'k';'';'k';'';'h'}))\n");
    holds("s = ss(-diag([1 2]),[1;1],[1 1],0,'StateName',{'a','b'}); g = tf(1,[1 7]); q = tf(1,[1 8]);\na = [g s q]; b = append(g,s,q); c = [tf(5) s tf(6)];\nassert(isequal(a.StateName,{'';'a';'b';''}) && isequal(b.StateName,a.StateName) && isequal(c.StateName,{'a';'b'}))\n");
    holds("try, x = ss(1).*ss(2); assert(false), catch e, assert(strcmp(e.identifier,'Control:general:NotSupportedOperation')), end\n");
    holds("k = ss(-5,1,1,1,'StateName','p'); r = ss(-9,[1 1 1],1,[0 0 0],'StateName','r'); c = r.'; c.StateName = {'c'};\na = r*k; b = k*c; d = [1 2]*k; e = k\\[1;2];\nassert(isequal(diag(a.A),[-5;-9]) && isequal(a.StateName,{'p';'r'}) && isequal(diag(b.A),[-9;-5]) && isequal(b.StateName,{'c';'p'}))\nassert(isequal(d.StateName,{'p'}) && isequal(e.StateName,{'p';''}))\n");
}

#[test]
fn warnings_about_names_and_units_have_identifiers() {
    holds("warning('off','all'); A = tf(1,[1 1],'InputName','u','OutputName','y'); B = A; B.OutputName = 'z'; C = A; C.InputName = 'v';\nx = A+B; [~,i] = lastwarn; assert(strcmp(i,'Control:combination:OutputNameClash'))\nx = A+C; [~,i] = lastwarn; assert(strcmp(i,'Control:combination:InputNameClash'))\nT = [A A]; x = T(1,[1 1]); [~,i] = lastwarn; assert(strcmp(i,'Control:ltiobject:DuplicatedIONames'))\nwarning('on','all')\n");
}

#[test]
fn plots_added_to_axes_in_another_unit_of_time() {
    holds("S = tf(1,[1 1]); M = tf(1,[1 1],'TimeUnit','minutes');\nstep(S,0:.1:9); hold on; step(M,0:.1:9); l = findobj(gca,'Type','line');\nassert(max(arrayfun(@(h) max(h.XData),l)) == 540 && strcmp(get(get(gca,'XLabel'),'String'),'Time (seconds)')); close all\n");
    holds("S = tf(1,[1 1]); M = tf(1,[1 1],'TimeUnit','minutes'); w = [.1 1 10];\nbode(S,w); hold on; bode(M,w); l = findall(gcf,'Type','line'); x = arrayfun(@(h) max(h.XData),l);\nassert(sum(abs(x-10) < 1e-9) == 2 && sum(abs(x-1/6) < 1e-9) == 2); close all\n");
    holds("S = tf(1,[1 1]); M = tf(1,[1 1],'TimeUnit','minutes');\nsubplot(1,2,1); step(S,0:.1:9); subplot(1,2,2); step(M,0:.1:9); hold on; step(2*M,0:.1:9); l = findobj(gca,'Type','line');\nassert(all(arrayfun(@(h) h.XData(end),l) == 9) && strcmp(get(get(gca,'XLabel'),'String'),'Time (minutes)')); close all\n");
}

#[test]
fn sums_of_zpk_models_with_unusual_sizes() {
    holds("a = zpk(NaN) + 1; b = zpk(Inf) + 1; c = zpk([],-1,NaN) + zpk([],-1,1); d = feedback(zpk(NaN),1);\nassert(isnan(a.K) && isnan(b.K) && isnan(c.K) && isreal(c.K) && isnan(d.K))\n");
    // A slow pole does not hide the zero of the sum.
    holds("C = zpk([],-1e-17,1) + 2; assert(C.K == 2 && abs(C.Z{1} + 0.5) < 1e-14)\n");
    // A term whose gain is too small for a number has no poles in the sum.
    holds("P = [zpk([],-1,1e-200) zpk([],-2,1)]*[zpk([],-3,1e-200); zpk([],-4,1)]; assert(isequal(P.P{1},[-2;-4]) && dcgain(P) == 0.125)\n");
}

#[test]
fn responses_of_sums_that_keep_equal_zeros_and_poles() {
    holds("G = zpk([],-1,1); H = tf(2,[1 1]); [y,t] = step(H); [yb,tb] = step(G+G); [yc,tc] = step(zpk(-1,[-1 -1],2));\nassert(isequal(size(t),size(tb),size(tc)) && max(abs(t-tb)) < 1e-12 && max(abs(y-yb)) < 1e-12 && max(abs(y-yc)) < 1e-12)\n");
    holds("G = zpk([],-1,1); a = stepinfo(G+G); b = stepinfo(tf(2,[1 1])); assert(abs(a.SettlingTime-b.SettlingTime) < 1e-9)\n[~,~,w] = bode(G+G); [~,~,v] = bode(tf(2,[1 1])); assert(isequal(size(w),size(v)) && max(abs(w./v-1)) < 1e-12)\n");
}

#[test]
fn margins_of_samples_with_many_turns_and_gaps() {
    // The first of equal margins, as for a model.
    holds("w = logspace(-1,2,2000); [g,~,wg] = margin(.5*ones(size(w)),-w*180/pi,w); assert(abs(g-2) < 1e-12 && abs(wg-pi) < 1e-4)\n");
    // 1.6e5 turns in 2000 samples.
    holds("w = logspace(-1,6,2000); [~,p,~,wp] = margin(1./w,-90-w*180/pi,w); assert(abs(wp-1) < 1e-9 && abs(p-90+180/pi) < 0.1)\n");
    // A crossing at a sample does not depend on the next one.
    holds("[g,~,wg] = margin([.5 .6 0],[-170 -180 -190],1:3); assert(abs(g-1/.6) < 1e-12 && wg == 2)\n[g,~,wg] = margin([.5 .6 .7],[-170 -180 NaN],1:3); assert(abs(g-1/.6) < 1e-12 && wg == 2)\n[~,p,~,wp] = margin([2 1 .5],[-90 -100 NaN],1:3); assert(p == 80 && wp == 2)\n");
}

#[test]
fn response_at_a_zero_and_pole_of_a_tf_is_not_a_rounding_error() {
    holds("q = [1 0 1.4^2]; G = tf(conv([5.3 6.4 9.8],q),conv([1 1.5 9.7 8.4],q)); [m,p] = bode(G,1.4); assert(isnan(m) && isnan(p))\n");
}

#[test]
fn coefficients_that_are_not_finite() {
    // All of this is what MATLAB R2026b gives, also the 0 of dcgain.
    holds("for g = {tf(1,[1 Inf]), tf([Inf 1],[1 1]), tf(Inf), tf(NaN)}\n  assert(dcgain(g{1}) == 0 && isnan(evalfr(g{1},1)))\n  for h = {g{1}+1, 2*g{1}, g{1}*g{1}, -g{1}, g{1}-g{1}, 0*g{1}}\n    [a,b] = tfdata(h{1},'v'); assert(isequaln(a,NaN) && b == 1 && isreal(h{1}))\n  end\nend\n");
    holds("for g = {zpk(Inf), zpk([],-1,-Inf), zpk(NaN)}\n  assert(isnan(dcgain(g{1})) && isnan(evalfr(g{1},1)))\n  for h = {g{1}+1, 2*g{1}, g{1}+g{1}, -g{1}, 0*g{1}}\n    assert(isequaln(h{1}.K,NaN) && isempty(h{1}.P{1}) && isreal(h{1}))\n  end\nend\n");
    // Only the channels of a sum that have one are NaN, but all of a product.
    holds("G = [tf(Inf) tf(1,[1 1]); 1 2]; a = tfdata(G+1); b = tfdata(G*G); c = tfdata(-G);\nassert(isequaln(a,{NaN [1 2];2 3}) && isequaln(b,{NaN NaN;NaN NaN}) && isequaln(c,{NaN [0 -1];-1 -2}))\n");
    holds("[a,b,c,d] = margin(tf(1,[1 Inf])); assert(isequaln([a b c d],[Inf Inf NaN NaN]))\n[a,b] = nyquist(tf([1 Inf],[1 1]),[1 2]); assert(all(isnan([a(:);b(:)])))\nnyquist(tf([1 Inf],[1 1]));\n");
}

#[test]
fn frequencies_and_ranges_that_are_very_large() {
    holds("m = bode(tf(5),{1e-200 1e200}); assert(numel(m) == 6000 && all(m(:) == 5))\nm = bode(tf(5),{1e-150 1e150}); assert(numel(m) == 4500)\nbode(tf(5),{1e-200 1e200}); close all\n");
    holds("p = -(1:30)/10; k = prod((1:30)/10);\nassert(abs(evalfr(zpk(2*p,p,-1),1e11)+1) < 1e-9 && evalfr(tf(k,poly(p)),1e11) == 0 && evalfr(zpk([],p,k),1e11) == 0)\n");
}

#[test]
fn feedback_of_models_with_several_channels() {
    // The displays recorded from MATLAB R2026b have these numbers.
    holds("T = tf({1 [1 0];2 1},{[1 1] [1 4];1 [1 2 5]}); [n,d] = tfdata(feedback(T,eye(2)));\nnear = @(a,b) isequal(size(a),size(b)) && norm(a-b) < 1e-11;\nassert(near(n{1,1},[2 5 8 -4 -24]) && near(n{2,1},[-2 -14 -38 -66 -40]) && near(n{1,2},[-1 -3 -7 -5 0]) && near(n{2,2},[2 6 13 4 -8]) && near(d{2,2},[1 -2 -12 -42 -48]))\n");
    holds("G = feedback(tf({1 0;0 1},{[1 1] 1;1 [1 2]}),eye(2)); [n,d] = tfdata(G);\nassert(isequal(n,{[0 1] 0;0 [0 1]}) && isequal(d,{[1 2] 1;1 [1 3]}))\n");
    holds("G = zpk({-1 [];-2 3},{-4 -5;[-1 -6] -7},[1 2;3 4]); K = [1 2;0 1]; x = 2+1i; g = evalfr(G,x);\nfor s = [-1 1]\n  assert(norm(evalfr(feedback(G,K,s),x) - (eye(2)-s*g*K)\\g) < 1e-10)\nend\nassert(isequal(size(feedback(G(1,:),[1;1])),[1 2]))\n");
}

#[test]
fn settling_of_two_slow_oscillations() {
    // They get out of step, and the response leaves the band again after more than half a period.
    holds("G = zpk([-0.4+0.5i -0.4-0.5i],[-0.2+1.7i -0.2-1.7i -0.2+2.5i -0.2-2.5i],1); q = stepinfo(G);\nt = (0:0.005:80)'; y = step(G,t); last = t(find(abs(y-dcgain(G)) > 0.02*dcgain(G),1,'last'));\nassert(abs(q.SettlingTime-last) < 0.02)\n");
}
