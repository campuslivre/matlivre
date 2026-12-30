% Limit cases of tf, zpk and ss models: static, zero, empty, not finite, improper, with an integrator,
% with a singular D, of order 0 and 30, with coefficients from 1e-320 to 1e300 and with the sample time -1.
% The first three properties compare them with values that mathematics gives. The last two only ask for a
% result or an error with a text. Every line counts the checks that are right; the others are shown as WRONG.
warning('off', 'all');
rng(5);
kinds = {'tf', 'zpk', 'ss', 'ss with states that do nothing'};

% A static gain is D at every frequency and every time, also without inputs or outputs. All values here are
% D itself or a sum and a quotient of a few terms, so 1e-12 leaves room for thousands of roundings.
name = 'static gains and empty models';
right = 0;
count = 0;
gains = {5, 0, -2.5, 1e300, 1e-300, -1e-320, [1 2; 2 4], zeros(2), ones(2, 3), [1; -3], [0 1; 0 0], [2 1e9; 0 1e-9], ...
    diag([1e150 1e-150]), rand(3) - 0.5, rand(3, 2), rand(2, 4), [], zeros(0, 1), zeros(1, 0), zeros(2, 0), zeros(0, 3)};
for j = 1:numel(gains)
    D = gains{j};
    [ny, nu] = size(D);
    for ts = [0 -1 0.5]
        for i = 1:numel(kinds)
            label = sprintf('%s of %s, sample time %g', kinds{i}, mat2str(D, 3), ts);
            switch i
                case 1, G = tf(D);
                case 2, G = zpk(D);
                case 3, G = ss(D);
                % A state that no input reaches and one that no output shows
                case 4, G = ss(diag([-0.2 -0.3]), [zeros(1, nu); ones(1, nu)], [ones(ny, 1) zeros(ny, 1)], D, ts);
            end
            G.Ts = ts;
            try
                bad = wrong_static(G, D, ts, i == 4);
            catch e
                bad = {['error: ' e.message]};
            end
            for k = 1:numel(bad), fprintf('WRONG %s: %s, %s\n', name, bad{k}, label); end
            right = right + isempty(bad);
            count = count + 1;
        end
    end
end
fprintf('%s: %d of %d\n', name, right, count);

% Models whose zeros, poles, gain and responses are known. w is the size of the frequencies to look at, and the
% responses are functions of the time (of the sample in discrete time); [] is an improper model, which has none.
% The sample time is -1 where the model ends with ',-1)', and 0 elsewhere.
list = {
% model, zeros, poles, gain, w, step, impulse
    'tf(1,[1 0])', [], 0, 1, 1, @(t) t, @(t) 1 + 0 * t
    'tf(1,[1 0 0])', [], [0 0], 1, 1, @(t) t.^2 / 2, @(t) t
    'tf([1 0],1)', 0, [], 1, 1, [], []
    'tf([1 2 3],[1 1])', [-1+sqrt(2)*1i, -1-sqrt(2)*1i], -1, 1, 1, [], []
    'tf([1 0 0 0 1],1)', exp(1i * pi * [1 3 5 7] / 4), [], 1, 1, [], []
    'tf([0 0 2],[0 0 1 -2])', [], 2, 2, 1, @(t) expm1(2 * t), @(t) 2 * exp(2 * t)
    'tf(1,[1 0 1])', [], [1i -1i], 1, 1, @(t) 1 - cos(t), @(t) sin(t)
    'tf([1 0],[1 1])', 0, -1, 1, 1, @(t) exp(-t), @(t) -exp(-t)
    'tf(-4,[1 2])', [], -2, -4, 1, @(t) 2 * expm1(-2 * t), @(t) -4 * exp(-2 * t)
    'zpk(-3,-1,-2)', -3, -1, -2, 1, @(t) 4 * exp(-t) - 6, @(t) -4 * exp(-t)
    'tf(0,[1 1])', [], -1, 0, 1, @(t) 0 * t, @(t) 0 * t
    'tf(1e-300,[1e-300 1e-300])', [], -1, 1, 1, @(t) -expm1(-t), @(t) exp(-t)
    'tf(1e300,[1e300 1e300])', [], -1, 1, 1, @(t) -expm1(-t), @(t) exp(-t)
    'tf(1e-320,[1 1])', [], -1, 1e-320, 1, @(t) -1e-320 * expm1(-t), @(t) 1e-320 * exp(-t)
    'tf(1e300,[1 1])', [], -1, 1e300, 1, @(t) -1e300 * expm1(-t), @(t) 1e300 * exp(-t)
    'tf(1e150,[1 1e150])', [], -1e150, 1e150, 1e150, @(t) -expm1(-1e150 * t), @(t) 1e150 * exp(-1e150 * t)
    'tf(1e-150,[1 1e-150])', [], -1e-150, 1e-150, 1e-150, @(t) -expm1(-1e-150 * t), @(t) 1e-150 * exp(-1e-150 * t)
    'ss(-1e300,1e300,1,0)', [], -1e300, 1e300, 1e300, @(t) -expm1(-1e300 * t), @(t) 1e300 * exp(-1e300 * t)
    'ss(-1e-300,1e-300,1,0)', [], -1e-300, 1e-300, 1e-300, @(t) -expm1(-1e-300 * t), @(t) 1e-300 * exp(-1e-300 * t)
    'zpk([],0,1e150)', [], 0, 1e150, 1e150, @(t) 1e150 * t, @(t) 1e150 + 0 * t
    'zpk([],0,1e-150)', [], 0, 1e-150, 1e-150, @(t) 1e-150 * t, @(t) 1e-150 + 0 * t
    'zpk([],-(1:30)/10,prod((1:30)/10))', [], -(1:30) / 10, prod((1:30) / 10), 1, @(t) (-expm1(-t / 10)).^30, @(t) 3 * exp(-t / 10) .* (-expm1(-t / 10)).^29
    'tf(prod((1:30)/10),poly(-(1:30)/10))', [], -(1:30) / 10, prod((1:30) / 10), 1, @(t) (-expm1(-t / 10)).^30, @(t) 3 * exp(-t / 10) .* (-expm1(-t / 10)).^29
    'tf(1,[1 0.5],-1)', [], -0.5, 1, 1, @(k) (1 - (-0.5).^k) / 1.5, @(k) (k > 0) .* (-0.5).^(k - 1)
    'tf(1,[1 -1],-1)', [], 1, 1, 1, @(k) k, @(k) double(k > 0)
    'tf([1 0],1,-1)', 0, [], 1, 1, [], []
    'zpk(0,0.5,1,-1)', 0, 0.5, 1, 1, @(k) 2 - 0.5.^k, @(k) 0.5.^k
    'tf(1,[1 zeros(1,30)],-1)', [], zeros(1, 30), 1, 1, @(k) double(k >= 30), @(k) double(k == 30)
    'ss(0.5,1e200,1e-200,0,-1)', [], 0.5, 1, 1, @(k) 2 - 2 * 0.5.^k, @(k) (k > 0) .* 0.5.^(k - 1)
    };
name = 'limit models with known values';
right = 0;
count = 0;
for j = 1:size(list, 1)
    G = eval(list{j, 1});
    models = conversions(G, list{j, 3});
    for i = 1:numel(models)
        try
            bad = wrong_known(models{i}, list(j, :));
        catch e
            bad = {['error: ' e.message]};
        end
        for k = 1:numel(bad), fprintf('WRONG %s: %s of %s as %s\n', name, bad{k}, list{j, 1}, class(models{i})); end
        right = right + isempty(bad);
        count = count + 1;
    end
end
% Far from 30 poles and 30 zeros the gain is all that is left, though the products of the factors are above 1e308.
% The next term, the sum of the poles minus the sum of the zeros over s, is 46.5/1e11
G = zpk(-(1:30) / 5, -(1:30) / 10, -1);
for H = {G, ss(G)}
    ok = abs(evalfr(H{1}, 1e11) + 1) <= 1e-9;
    if ~ok, fprintf('WRONG %s: evalfr at 1e11 of 30 poles and 30 zeros as %s\n', name, class(H{1})); end
    right = right + ok;
    count = count + 1;
end
fprintf('%s: %d of %d\n', name, right, count);

% The value of an operation is the operation of the values. The points are in the right half plane, or outside the
% unit circle, where the polynomials of stable models have no cancellation.
name = 'operations on limit models';
right = 0;
count = 0;
actions = {'G+G', @(g) g + g; 'G-G', @(g) g - g; 'G*G', @(g) g * g; '-G', @(g) -g; '2*G', @(g) 2 * g; '0*G', @(g) 0 * g; ...
    'G+1', @(g) g + 1; 'G/2', @(g) g / 2; 'G^0', @(g) g^0; 'G^2', @(g) g^2};
divide = {'inv(G)', @(g) inv(g), @(v) 1 / v; '1/G', @(g) 1 / g, @(v) 1 / v; 'inv(inv(G))', @(g) inv(inv(g)), @(v) v; ...
    'feedback(G,1)', @(g) feedback(g, 1), @(v) v / (1 + v); 'feedback(1,G)', @(g) feedback(1, g), @(v) 1 / (1 + v); ...
    'feedback(G,G)', @(g) feedback(g, g), @(v) v / (1 + v^2); 'feedback(G,-1,1)', @(g) feedback(g, -1, 1), @(v) v / (1 + v)};
for j = 1:size(list, 1)
    models = conversions(eval(list{j, 1}), list{j, 3});
    % The values of 30 poles are 1e-12 to 1e-16 of norm(B)*norm(C) here, so the states keep few or no digits of them
    if numel(list{j, 3}) == 30, models = models(1); end
    points = list{j, 5} * [1.5, 2 * exp(0.7i), 3 * exp(-1.2i)];
    for i = 1:numel(models)
        tests = [actions(:, [1 2 2]); divide];
        if list{j, 4} == 0, tests = actions(:, [1 2 2]); end
        % The squares of these coefficients are not double numbers, so only -G, 2*G, 0*G and G/2 are left
        if ~isempty(regexp(list{j, 1}, '300|320', 'once')), tests = actions([4 5 6 8], [1 2 2]); end
        for k = 1:size(tests, 1)
            ok = true;
            why = '';
            try
                H = tests{k, 2}(models{i});
                for s = points
                    v = value(list(j, :), s);
                    % The sums are of terms as large as v and 1. The 30 factors cost 30 roundings, and the
                    % states of ss lose about as much, which 1e-10 of the terms covers. Values near 1e-320 are
                    % rounded to steps of eps(0) = 5e-324, a few times
                    good = tests{k, 3}(v);
                    terms = max(abs(good), strcmp(tests{k, 1}, 'G-G') * abs(v));
                    ok = ok && abs(evalfr(H, s) - good) <= 1e-10 * terms + 5 * eps(0);
                end
                ok = ok && isreal(H) && H.Ts == sample_time(list{j, 1});
            catch e
                ok = false;
                why = [', error: ' e.message];
            end
            if ~ok, fprintf('WRONG %s: %s of %s as %s%s\n', name, tests{k, 1}, list{j, 1}, class(models{i}), why); end
            right = right + ok;
            count = count + 1;
        end
    end
end
% Every operation with a gain that is NaN or Inf gives the real gain NaN (recorded in MATLAB R2026b). ss accepts
% no such gain
for g = {NaN, Inf, -Inf}
    for i = 1:2
        make = {@tf, @(d) zpk([], [], d)};
        for k = 1:8
            ok = false;
            why = '';
            try
                H = actions{k, 2}(make{i}(g{1}));
                if i == 1, K = tfdata(H, 'v'); else, [~, ~, K] = zpkdata(H); end
                ok = isequaln(K, NaN) && isnan(evalfr(H, 1)) && isreal(H);
            catch e
                why = [', error: ' e.message];
            end
            if ~ok, fprintf('WRONG %s: %s of %g as %s%s\n', name, actions{k, 1}, g{1}, kinds{i}, why); end
            right = right + ok;
            count = count + 1;
        end
    end
end
fprintf('%s: %d of %d\n', name, right, count);

% Every function gives a result, or an error that says something. The last column of the calls says which models
% must give a result: 2 is every finite one, 1 the finite, real and proper ones with one input and one output,
% and 0 is like 1, but the model must not be zero and the coefficients of a tf must have cubes that are double numbers.
name = 'a result or a clear error';
more = {'tf(5)', 'tf(0)', 'tf(1,-1)', 'tf([])', 'tf(zeros(0,1))', 'tf(zeros(1,0))', 'tf([1 2;2 4])', 'tf(ones(2,3))', 'zpk([])', 'zpk(zeros(0,2))', ...
    'zpk(0)', 'ss([])', 'ss(zeros(2,0))', 'ss([],[],[],[])', 'ss([],[],[],4)', 'ss([],[],[],[1 2;2 4])', 'ss(-1,zeros(1,0),zeros(0,1),[])', ...
    'ss(-1,1,zeros(0,1),zeros(0,1))', 'ss(-1,zeros(1,0),1,zeros(1,0))', 'ss(-1,0,0,0)', 'ss(zeros(2),eye(2),eye(2),zeros(2))', ...
    'ss(-eye(2),eye(2),eye(2),[1 2;2 4])', 'ss(-diag((1:30)/10),ones(30,1),ones(1,30),0)', 'ss(-1,1e200,1e200,0)', 'ss([0 1;0 0],[0;1],[1 0],0)', ...
    'tf(1e200,[1e-200 1])', 'tf(5,1,-1)', 'zpk([1 2 3],-1,2)', 'tf({1 2;3 4},{[1 1] 1;[1 0] [1 2 3]})', 'zpk({[] 1},{-1 -2},[1 0])', ...
    'tf(1,0)', 'tf(0,0)', 'tf(1i,[1 1])', 'ss(-1,1,1,1i)', 'tf(NaN)', 'tf([1 NaN],[1 1])', 'tf(1,[1 NaN])', 'tf(1,[NaN 1],-1)', 'zpk([],[],NaN)', ...
    'zpk(NaN,-1,1)', 'zpk([],Inf,1)', 'ss(NaN,1,1,0)', 'ss(-1,Inf,1,0)', 'ss(-1,1,1,NaN)', 'ss(NaN)', 'tf(Inf)', 'tf([Inf 1],[1 1])', ...
    'zpk([],-1,Inf)', 'tf(1,[Inf 1])', 'tf(1,[1 Inf],-1)'};
% name, function, number of outputs, models that must give a result
calls = {
    'tf', @tf, 1, 2; 'zpk', @zpk, 1, 2; 'ss', @ss, 1, 2; 'tfdata', @tfdata, 3, 2; 'zpkdata', @zpkdata, 4, 2; 'ssdata', @ssdata, 5, 1
    'pole', @pole, 1, 2; 'zero', @zero, 1, 2; 'zero and gain', @zero, 2, 1; 'dcgain', @dcgain, 1, 2; 'evalfr 0', @(g) evalfr(g, 0), 1, 2
    'evalfr Inf', @(g) evalfr(g, Inf), 1, 2; 'evalfr NaN', @(g) evalfr(g, NaN), 1, 2; 'evalfr 2i', @(g) evalfr(g, 2i), 1, 2
    'isstable', @isstable, 1, 2; 'damp', @damp, 3, 2; 'esort', @(g) esort(pole(g)), 2, 2; 'dsort', @(g) dsort(pole(g)), 2, 2
    'bode', @bode, 3, 2; 'bode at 0, 1 and Inf', @(g) bode(g, [0 1 Inf]), 3, 2; 'bode in a range', @(g) bode(g, {1e-9 1e9}), 3, 2
    'nyquist', @nyquist, 3, 2; 'nyquist at 0', @(g) nyquist(g, 0), 2, 2; 'bandwidth', @bandwidth, 1, 1; 'margin', @margin, 4, 1
    'step', @step, 2, 1; 'step up to 3', @(g) step(g, 3), 2, 1; 'impulse', @impulse, 2, 1; 'impulse up to 3', @(g) impulse(g, 3), 2, 1
    'lsim', @(g) lsim(g, ones(11, size(g, 2)), 0:10), 2, 1; 'lsim of zeros', @(g) lsim(g, zeros(4, size(g, 2)), 0:3), 1, 1
    'stepinfo', @stepinfo, 1, 1; 'inv', @inv, 1, 0; 'feedback 1', @(g) feedback(g, 1), 1, 0; 'feedback itself', @(g) feedback(g, g), 1, 0
    'positive feedback', @(g) feedback(g, 0.3, 1), 1, 0; 'plus', @(g) g + g, 1, 2; 'minus', @(g) g - g, 1, 2; 'times', @(g) g * g, 1, 0
    'times 0', @(g) g * 0, 1, 2; 'divided by itself', @(g) g / g, 1, 0; 'left division', @(g) g \ g, 1, 0; 'power 0', @(g) g^0, 1, 0
    'power -1', @(g) g^-1, 1, 0; 'power 3', @(g) g^3, 1, 0; 'transpose', @(g) g.', 1, 2; 'ctranspose', @(g) g', 1, 2
    'side by side', @(g) [g g], 1, 2; 'one over the other', @(g) [g; g], 1, 2; 'no input', @(g) g(:, []), 1, 2
    'no output', @(g) g([], :), 1, 2; 'display', @shown, 1, 2
    };
sources = [list(:, 1)', more];
[right, count] = try_calls(name, sources, calls);
fprintf('%s: %d of %d\n', name, right, count);

% The same for calls that once ended MatLivre itself, with a panic that try does not catch. They are a property
% of their own, at the end, so that a program that ends here has already counted all the rest. MATLAB R2026b
% does not come back from one of the calls of margin above; without margin all of these properties end there.
name = 'a result or a clear error with infinite coefficients and ranges';
[right, count] = try_calls(name, {'tf(1,[1 Inf])', 'tf([1 Inf],[1 1])', 'tf(1,[1 Inf 1])'}, calls);
[a, b] = try_calls(name, sources, {'bode in the widest range', @(g) bode(g, {1e-200 1e200}), 1, 2});
fprintf('%s: %d of %d\n', name, right + a, count + b);
clear

% The model itself and its conversions to the other types. The polynomials of order 30 lose digits, which
% conversions.m is about, but ss can keep the poles of zpk
function models = conversions(G, p)
models = {G};
if numel(p) == 30
    if isa(G, 'zpk'), models = {G, ss(G)}; end
    return
end
others = {@tf, @zpk, @ss};
for i = 1:3
    if ~isa(G, func2str(others{i})), models{end + 1} = others{i}(G); end %#ok<AGROW>
end
end

% The sample time that the text of a model of the list gives
function ts = sample_time(text)
ts = -double(~isempty(regexp(text, ',-1\)$', 'once')));
end

% Calls each function with each model. A model that cannot be built is one check: only the ones with NaN, Inf or
% the denominator 0 may be refused
function [right, count] = try_calls(name, sources, calls)
right = 0;
count = 0;
for j = 1:numel(sources)
    try
        G = eval(sources{j});
        % What must give a result is told by the text of the model, and an error of issiso, isreal or isproper is WRONG too
        level = -1;
        if isempty(regexp(sources{j}, 'NaN|Inf', 'once')), level = 2; end
        % The gain of this model is 1e400
        if strcmp(sources{j}, 'ss(-1,1e200,1e200,0)'), level = -1; end
        simple = level == 2 && issiso(G) && isreal(G) && isproper(G);
        small = simple && evalfr(G, 2) ~= 0;
        if small && isa(G, 'tf')
            [a, b] = tfdata(G, 'v');
            c = abs(nonzeros([a b])).^3;
            small = all(c > 0 & c < Inf);
        end
    catch e
        ok = is_clear(e.message) && ~isempty(regexp(sources{j}, 'NaN|Inf|^tf\(\d,0\)$', 'once'));
        if ~ok, fprintf('WRONG %s: %s, error: %s\n', name, sources{j}, e.message); end
        right = right + ok;
        count = count + 1;
        continue
    end
    for k = 1:size(calls, 1)
        must = [small, simple, level == 2];
        must = must(calls{k, 4} + 1);
        % These have factors or steps that are not double numbers, and MATLAB R2026b gives NaN too
        must = must && ~(any(strcmp(calls{k, 1}, {'step', 'lsim', 'nyquist'})) && strcmp(sources{j}, 'tf(1e200,[1e-200 1])'));
        must = must && ~(strcmp(calls{k, 1}, 'lsim') && any(strcmp(sources{j}, {'tf(1e150,[1 1e150])', 'ss(-1e300,1e300,1,0)'})));
        % The loop of -1 with 1 has no solution
        must = must && ~(strcmp(calls{k, 1}, 'feedback 1') && strcmp(sources{j}, 'tf(1,-1)'));
        % This impulse response starts at 1e400
        must = must && ~(strncmp(calls{k, 1}, 'impulse', 7) && strcmp(sources{j}, 'tf(1e200,[1e-200 1])'));
        why = '';
        try
            out = cell(1, calls{k, 3});
            [out{:}] = calls{k, 2}(G);
            ok = true;
            % The responses that choose their own points have a value at each of them
            if must && any(strcmp(calls{k, 1}, {'bode', 'bode in a range', 'nyquist', 'step', 'impulse', 'lsim'}))
                ok = ~any(cellfun(@(x) any(isnan(x(:))), out));
                if ~ok, why = 'NaN in the result'; end
            end
        catch e
            why = ['error: ' e.message];
            ok = ~must && is_clear(e.message);
        end
        if ~ok, fprintf('WRONG %s: %s of %s, %s\n', name, calls{k, 1}, sources{j}, why); end
        right = right + ok;
        count = count + 1;
    end
end
end

% The names of the functions that do not give what a static gain must. idle: with two states that do nothing
function bad = wrong_static(G, D, ts, idle)
bad = {};
[ny, nu] = size(D);
near = @(a, b) isequal(size(a), size(b)) && all(abs(a(:) - b(:)) <= 1e-12 * abs(b(:)));
bad = check(bad, 'size', isequal(size(G), [ny nu]));
S = ss(G);
T = tf(G);
Z = zpk(G);
sum_of_two = G + G;
turned = G.';
bad = check(bad, 'sample time', isequal(ts, G.Ts, T.Ts, Z.Ts, S.Ts, sum_of_two.Ts, turned.Ts));
bad = check(bad, 'dcgain', near(dcgain(G), D));
for s = [0 1 -3 2i 1e200 Inf], bad = check(bad, sprintf('evalfr at %g%+gi', real(s), imag(s)), near(evalfr(G, s), D)); end
w = [0.01 1 3];
all_w = D .* ones(1, 1, 3);
[m, p] = bode(G, w);
bad = check(bad, 'bode', near(m, abs(all_w)) && isequal(size(p), size(m)) && all(abs(p(:)) <= 180) && all(abs(m(:) .* cosd(p(:)) - all_w(:)) <= 1e-12 * m(:)));
[re, im] = nyquist(G, w);
bad = check(bad, 'nyquist', near(re, all_w) && near(im, 0 * all_w));
bad = check(bad, 'isstable', isstable(G));
t = (0:4)' * max(abs(ts), 0.5);
if ts == -1, t = (0:4)'; end
y = step(G, t);
bad = check(bad, 'step', near(y, repmat(reshape(D, [1 ny nu]), [5 1 1])));
u = [1 -1 0 2 5]' * (1:nu);
bad = check(bad, 'lsim', isequal(size(lsim(G, u, t)), [5 ny]) && all(all(abs(lsim(G, u, t) - u * D.') <= 1e-12 * abs(u) * abs(D).')));
h = impulse(G, t);
% In continuous time the impulse itself is not shown, in discrete time it is a sample
% with the area 1, that is 1/Ts high
first = 0 * D;
if ts ~= 0, first = D / abs(ts); end
bad = check(bad, 'impulse', near(h, cat(1, reshape(first, [1 ny nu]), zeros(4, ny, nu))));
if ~idle
    bad = check(bad, 'pole', isempty(pole(G)));
    bad = check(bad, 'damp', isempty(damp(G)));
    bad = check(bad, 'order', order(G) == 0);
    bad = check(bad, 'zero', isempty(zero(G)));
else
    bad = check(bad, 'pole', isequal(esort(pole(G)), [-0.2; -0.3]));
end
[a, b] = tfdata(T);
[z, ~, k] = zpkdata(Z);
ok = isequal(size(a), [ny nu]);
% The numerator is D times the denominator. eps(0) is the step of numbers like 1e-320
for i = 1:numel(a), ok = ok && any(b{i}) && all(abs(a{i} - D(i) * b{i}) <= 1e-12 * abs(D(i)) * max(abs(b{i})) + eps(0)); end
bad = check(bad, 'tfdata', ok);
bad = check(bad, 'zpkdata', isequal(size(z), [ny nu]) && near(k, D));
[A, B, C, E] = ssdata(S);
bad = check(bad, 'ssdata', size(A, 1) == 2 * idle && size(B, 2) == nu && size(C, 1) == ny && near(E, D));
bad = check(bad, 'transpose', near(dcgain(G'), D'));
bad = check(bad, 'rows and columns', near(dcgain(G(ny:-1:1, nu:-1:1)), D(ny:-1:1, nu:-1:1)) && near(dcgain([G; 2 * G]), [D; 2 * D]) && near(dcgain([G -G]), [D -D]));
% The terms of a product may cancel, so its error is relative to the sum of their sizes
if all(all(isfinite(D * D.'))), bad = check(bad, 'a product', isequal(size(G * G.'), [ny ny]) && all(all(abs(dcgain(G * G.') - D * D.') <= 1e-12 * abs(D) * abs(D).'))); end
bad = check(bad, 'a sum', near(dcgain(sum_of_two), 2 * D) && near(dcgain(G - G), 0 * D));
if ny == nu && ~isempty(D)
    % D is not always well conditioned; its own inverse has the same loss
    if rcond(D) > 1e-3 || isequal(D, diag(diag(D))) && all(diag(D))
        I = inv(D);
        % 1/1e-320 is not a double number
        if all(isfinite(I(:))), bad = check(bad, 'inv', all(all(abs(dcgain(inv(G)) - I) <= 1e-9 * max(abs(I(:)))))); end
    elseif isequal(D, zeros(ny)) || isequal(D, [1 2; 2 4])
        % A singular gain has no inverse, so its value cannot be a matrix of finite numbers. dcgain of a tf
        % whose gain is NaN is 0 in MATLAB R2026b
        try, v = evalfr(inv(G), 1); catch, v = NaN; end
        bad = check(bad, 'inv of a singular gain', ~all(isfinite(v(:))));
    end
end
if ny == 1 && nu == 1
    bad = check(bad, 'feedback', near(dcgain(feedback(G, 1)), D / (1 + D)));
    [gm, pm] = margin(G);
    % It never crosses 0 dB, and it is on the negative real axis at every frequency or at none
    bad = check(bad, 'margin', isequal(pm, Inf) && (D < 0 && abs(gm * D + 1) <= 1e-12 || D < 0 && gm == Inf && 1 / abs(D) == Inf || D >= 0 && gm == Inf));
    bad = check(bad, 'bandwidth', D == 0 || bandwidth(G) == Inf);
    if D ~= 0
        s = stepinfo(G);
        bad = check(bad, 'stepinfo', isequal([s.RiseTime s.SettlingTime s.Overshoot s.Undershoot s.PeakTime], zeros(1, 5)) && ...
            isequal([s.SettlingMin s.SettlingMax s.Peak], [D D abs(D)]));
    end
elseif ny == nu && ~isempty(D) && rcond(eye(ny) + D) > 1e-3
    bad = check(bad, 'feedback', norm(dcgain(feedback(G, eye(ny))) - (eye(ny) + D) \ D) <= 1e-10 * norm(D));
end
end

% The value at s of a model of the list
function v = value(row, s)
[z, p, k] = row{2:4};
v = k;
% One factor at a time, from both lists, so that no product is too large
for i = 1:max(numel(z), numel(p))
    if i <= numel(p), v = v / (s - p(i)); end
    if i <= numel(z), v = v * (s - z(i)); end
end
end

% The names of the functions that do not give what a model of the list must
function bad = wrong_known(G, row)
bad = {};
[z, p, k, w, y, h] = row{2:7};
discrete = sample_time(row{1}) ~= 0;
bad = check(bad, 'sample time', G.Ts == sample_time(row{1}));
% 1e-320 has only 2024 steps of the smallest double, 5e-324, so each rounding costs up to 2.5e-4 of it
within = 1e-9;
if abs(k) < 1e-307 && w == 1 && k ~= 0, within = 5e-3; end
near = @(a, b) isequal(size(a), size(b)) && all(a(:) == b(:) | abs(a(:) - b(:)) <= within * abs(b(:)));
for s = w * [1.5, 2 * exp(0.7i), 3 * exp(-1.2i)], bad = check(bad, 'evalfr', near(evalfr(G, s), value(row, s))); end
at = double(discrete);
if numel(z) > numel(p), bad = check(bad, 'evalfr at Inf', abs(evalfr(G, Inf)) == Inf);
else, bad = check(bad, 'evalfr at Inf', near(evalfr(G, Inf), k * (numel(z) == numel(p)))); end
% Far from everything else, where products such as 30 factors of 1e11 are above 1e308, but the value is a double number or 0
% MATLAB R2026b gives 0 where only the denominator is too large, although the value is not
if w == 1 && ~(k == 1 && isa(G, 'tf') && strncmp(row{1}, 'tf(1e300', 8)), bad = check(bad, 'evalfr far away', near(evalfr(G, 1e11 * exp(0.7i)), value(row, 1e11 * exp(0.7i)))); end
if any(p == at)
    bad = check(bad, 'dcgain', abs(dcgain(G)) == Inf);
else
    bad = check(bad, 'dcgain', near(dcgain(G), real(value(row, at))));
end
% The polynomial of order 30 moves its roots by more than their distance. A model that is zero needs no states, so
% its conversion to ss may have no pole
if ~(numel(p) == 30 && isa(G, 'tf') && any(p)) && ~(k == 0 && isa(G, 'ss') && order(G) == 0)
    bad = check(bad, 'pole', same(pole(G), p, w));
    % The natural frequency and the damping give back the pole, or the logarithm of one in discrete time
    [wn, zeta] = damp(G);
    q = p;
    if discrete, q = log(p); end
    if all(isfinite(q))
        bad = check(bad, 'damp', same(wn .* (-zeta + 1i * sqrt(1 - zeta.^2)), real(q) + 1i * abs(imag(q)), w));
    else
        bad = check(bad, 'damp', numel(wn) == numel(p) && all(wn == Inf));
    end
    a = esort(pole(G));
    b = dsort(pole(G));
    bad = check(bad, 'esort', all(diff(real(a)) <= 0) && same(a, p, w));
    bad = check(bad, 'dsort', all(diff(abs(b)) <= 0) && same(b, p, w));
    % An improper model has poles at infinity, which are not in the list
    stable = all(real(p) < 0);
    if discrete, stable = all(abs(p) < 1); end
    if ~isempty(y), bad = check(bad, 'isstable', isequal(logical(isstable(G)), stable)); end
end
if k ~= 0, bad = check(bad, 'zero', same(zero(G), z, w)); end
f = [0.3 0.9 2.5];
points = 1i * f * w;
if discrete, points = exp(1i * f); end
v = zeros(1, 3);
for i = 1:3, v(i) = value(row, points(i)); end
[m, a] = bode(G, f * w);
bad = check(bad, 'bode', all(abs(reshape(m .* exp(1i * pi / 180 * a), 1, []) - v) <= within * abs(v)));
[re, im] = nyquist(G, f * w);
bad = check(bad, 'nyquist', all(abs(reshape(complex(re, im), 1, []) - v) <= within * abs(v)));
if isempty(y)
    for f = {@step, @impulse, @stepinfo}
        try, r = f{1}(G); bad = check(bad, func2str(f{1}), false); catch e, bad = check(bad, func2str(f{1}), is_clear(e.message)); end
    end
    return
end
t = (0:0.25:5)' / w;
if discrete, t = (0:40)'; end
% The response of 30 poles starts at 1e-20 of its end, and only the sum of the terms is exact
floor_y = 1e-10 * max(abs(y(t)));
floor_h = 1e-10 * max(abs(h(t)));
bad = check(bad, 'step', all(abs(step(G, t) - y(t)) <= within * abs(y(t)) + floor_y));
bad = check(bad, 'impulse', all(abs(impulse(G, t) - h(t)) <= within * abs(h(t)) + floor_h));
bad = check(bad, 'lsim', all(abs(lsim(G, 2 * ones(size(t)), t) - 2 * y(t)) <= 2 * within * abs(y(t)) + 2 * floor_y));
if ~discrete && numel(p) == 1 && isempty(z) && k ~= 0
    if p < 0
        % k/(s+a) falls 3 dB at a*sqrt(10^0.3-1), rises from 10 % to 90 % in log(9)/a and is within 2 % after log(50)/a.
        % stepinfo reads the times from samples of the response, which gives them to about 1e-3
        bad = check(bad, 'bandwidth', abs(bandwidth(G) / (-p * sqrt(10^0.3 - 1)) - 1) <= max(1e-6, within));
        s = stepinfo(G);
        bad = check(bad, 'stepinfo', abs(s.RiseTime * -p / log(9) - 1) < 1e-2 && abs(s.SettlingTime * -p / log(50) - 1) < 2e-2 ...
            && s.Overshoot < 1e-6 && s.Undershoot < 1e-6 && abs(s.Peak / abs(k / p) - 1) < 1e-2);
        % Below 0 dB everywhere: no phase margin. Above it at w = 0, it crosses at sqrt(k^2-a^2)
        [gm, pm, ~, wcp] = margin(G);
        d = abs(k / p);
        % MATLAB R2026b sees no crossing at a frequency above 1e100
        if d > 1e100, return, end
        % With a negative gain the phase starts at 180 degrees, where the gain margin is 1/d
        if k < 0
            bad = check(bad, 'margin', abs(gm * d - 1) < 1e-6 && abs(pm + acosd(1 / d)) < 1e-6 && abs(wcp / (-k * sqrt(1 - 1 / d^2)) - 1) < 1e-6);
            return
        end
        if d < 1 - 1e-9, bad = check(bad, 'margin', isequal([gm pm], [Inf Inf])); end
        if d > 1 + 1e-9, bad = check(bad, 'margin', gm == Inf && abs(pm - 90 - asind(1 / d)) < 1e-6 && abs(wcp / (k * sqrt(1 - 1 / d^2)) - 1) < 1e-6); end
    elseif p == 0 && abs(log10(k)) < 100
        [gm, pm, ~, wcp] = margin(G);
        bad = check(bad, 'margin', gm == Inf && abs(pm - 90) < 1e-9 && abs(wcp / k - 1) < 1e-6);
    end
end
end

% Whether each root has its own near one in the other list. A double root moves by eps^(1/2) = 1e-8
function ok = same(a, b, w)
ok = numel(a) == numel(b);
for r = reshape(b, 1, [])
    if ~ok, return, end
    [d, i] = min(abs(a - r));
    ok = d <= 1e-7 * max(abs(r), w);
    a(i) = [];
end
end

% Adds the name of a check that is wrong to the list. An empty result is wrong too
function bad = check(bad, name, ok)
if ~isequal(ok, true), bad{end + 1} = name; end
end

% What the command window shows of a model
function text = shown(g) %#ok<INUSD>
text = evalc('disp(g)');
end

% Whether an error says something to the user, and nothing about the inside of the program
function ok = is_clear(text)
ok = numel(strtrim(text)) > 10 && isempty(regexpi(text, 'panick|unwrap|capacity overflow|internal error|\.rs:|out of bounds|len is', 'once'));
end
