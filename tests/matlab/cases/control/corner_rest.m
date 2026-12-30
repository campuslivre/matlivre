% Sums of zpk models that cancel, zpk models that are not finite, responses at very high
% frequencies, margins of samples at 0 dB, sorted poles, names of states and warnings
warning('off', 'all')
z = @(r, k) zpk([], r, k);
t = @(v) mat2str(v(:).', 5);
show = @(label, G) fprintf('%s: z %s p %s k %s\n', label, t(esort(G.Z{1})), t(G.P{1}), t(G.K));
show('three lags', z(-1, .1) + z(-2, .2) - z(-3, .3))
show('four lags', z(-1, 1) + z(-2, 1) - z(-3, 1) - z(-4, 1))
show('three gains', zpk(-1, -2, .1) + zpk(-3, -4, .2) - zpk(-5, -6, .3))
show('1e-14 left', z(-1, 1) - z(-2, 1 - 1e-14))
show('4e-16 left', z(-1, 1) - z(-2, 1 - 4e-16))
show('small gain', zpk(-5, [-1 -2], 1e-17) + z([-1 -2], 1))
show('discrete', zpk([], .5, .1, 1) + zpk([], .2, .2, 1) - zpk([], .1, .3, 1))
show('one pole in common', z([-1 -2], 1) + z([-1 -3], 1))
show('the same poles', z([-1 -2], 1) + z([-1 -2], 1))
show('with a gain', z([-1 -2], 1) + 1)
show('without it', z([-1 -2], 1) + 0)
show('two leads', zpk(-1, -2, 3) + zpk(-4, -5, 2))
show('a zero in common', zpk(-1, -1, 1) + z(-2, 1))
show('integrators', z(0, 1) + z(0, 1))
show('complex zeros', zpk([-1+1i -1-1i], [-2 -3 -4], 5) + z(-1, 2))
show('discrete with a zero', zpk(-1, [-2 -3], 1, .1) + zpk([], .5, 2, .1))
S = zpk('s'); show('polynomial', S^2 + 2*S + 10), show('squares', (S + 1)^2 - S^2), show('improper', 1/(S + 1) + S), show('product', (1/(S + 1) + 1/(S + 2)) * (S + 1))
for k = [8 9 10 11 13 14 15], G = z(-1, 1) - z(-2, 1 - 10^-k); H = zpk(-1, -2, 1) - zpk(-3, -4, 1 - 10^-k); fprintf('1e-%d left: %d %.3g, %d %.3g\n', k, numel(G.Z{1}), G.K, numel(H.Z{1}), H.K); end
P = zpk({[], []}, {-1, -2}, [1 2]) * [z(-3, 1); z(-4, 1)]; show('sum of products', P)
F = feedback(zpk(-1, [-2 -3], 1), zpk(-4, -5, -1)); fprintf('loop: %s %s %s\n', t(esort(F.Z{1})), t(esort(F.P{1})), t(F.K))
for v = {tf([1 NaN], [1 1]), tf([1 Inf], [1 1]), tf(1, [1 NaN]), tf(NaN, [1 1])}
    try, show('not finite', zpk(v{1})), catch e, fprintf('not finite: %s | %s\n', e.identifier, e.message), end
end
try, G = zpk(tf({[1 NaN] 1}, {[1 1] [1 2]})); fprintf('not finite, two channels: %s %s %s\n', t(G.K), t(G.P{1}), t(G.P{2})), catch e, disp(e.message), end
for r = {[-1 -1e15], [-1 -1e16], [-1 -1e17], [-1e-17 -1], [0 -1e-20 -1], [0 -1 -1e17], [-1 -1e17 1i -1i]}
    G = zpk([], r{1}, 2); s = regexprep(evalc('G'), '\s+', ' '); disp(strtrim(extractBefore(s, 'Continuous')))
end
% High frequencies
G = tf(poly(-(1:20)), poly(-(2:21)));
fprintf('bode: %s\n', t(bode(G, [1e10 1e14 1e15 1e16 1e18 1e25])))
[~, p] = bode(tf(1, poly(-(1:20))), [1e14 1e16 1e18]); fprintf('phase: %s\n', t(p))
fprintf('evalfr: %s\n', t([evalfr(G, 1e16) evalfr(G, 1e17i) evalfr(tf(1, poly(-(1:20))), 1e16)]))
[r, i, w] = nyquist(G); fprintf('nyquist: %d %d\n', sum(isnan(r(:))), sum(isnan(i(:))))
% Margins of samples
M = {[1 .5], [.5 1], [2 1 .5], [2 1 1 .5], [1 2 1], [1 2], [.5 2 1], [2 .5 1], 1};
for k = 1:numel(M)
    n = numel(M{k}); [g, p, wg, wp] = margin(M{k}, -90 - 10 * (0:n - 1), 1:n); fprintf('margin %s: %s\n', t(M{k}), t([g p wg wp]))
end
[g, p, wg, wp] = margin([1 .5 .2], [-170 -180 -170], 1:3); fprintf('touches -180: %s\n', t([g p wg wp]))
for p = {[-180 -170], [-180 -190], [-170 -180], [-190 -180], [-190 -180 -190], [-180 -180 -170], [-180 -180 -190], [-170 -180 -180 -190], [-190 -180 -180 -170], [-540 -550], [-540 -530 -180]}
    n = numel(p{1}); [g, ~, wg] = margin(.5 + .1 * (0:n - 1), p{1}, 1:n); fprintf('margin %s: %s\n', t(p{1}), t([g wg]))
end
[g, p, wg, wp] = margin(.5, -180, 2); fprintf('one sample: %s\n', t([g p wg wp]))
% Sorted poles
for v = {[1 NaN 2], [NaN + 1i, 1, 2, NaN], [1 3 2], [1; 3; 2], [1 3; 2 4], [], zeros(1, 0), zeros(0, 1), [Inf NaN -Inf], [-1 + 2i, -1 - 2i, -1]}
    [a, i] = esort(v{1}); [b, j] = dsort(v{1});
    fprintf('esort %s %s dsort %s %s\n', mat2str(a, 4), mat2str(i), mat2str(b, 4), mat2str(j))
end
fprintf('mat2str: %s %s\n', mat2str([.5 - .5i, 2]), mat2str([1i 0; NaN 2]))
% Names of states
k = ss(-5, 1, 1, 0, 'StateName', 'k'); H = ss(-3, [1 1], [1; 1], zeros(2), 'StateName', 'h');
s = ss([-1 0; 0 -2], [1; 1], [1 1], 0, 'StateName', {'a', 'b'}); g = tf(1, [1 7]); q = tf(1, [1 8]);
src = {'k*H', 'H*k', 'k*s', 'H/k', 'k.*H', 'H.*H', '2*H', 'g*H', 'H*g', '[tf(5) s tf(6)]', '[g s]', '[s g]', '[g s q]', '[g; s; q]', ...
    'append(g,s,q)', 'append(k,g,s)', 's+g', 'g+s+q', 'g*s*q', 'k+H', 'H+k', 'series(k,s)', 'series(g,s)', 'parallel(g,s)', 'feedback(s,g)', 'feedback(g,s)', 'feedback(s,k)', ...
    'H^2', 'ss(zpk(g))+s', 'k+k', '[k k]', '[H k*H]', 's*0', 'inv(ss(-1,1,1,1,''StateName'',''i''))*s', 'k\H', 'ss(-5,1,1,1,''StateName'',''i'')\H', 'H/ss(-5,1,1,1,''StateName'',''i'')'};
for i = 1:numel(src)
    try, G = eval(src{i}); fprintf('%s: %s %s\n', src{i}, t(diag(G.A)), strjoin(strcat('''', G.StateName', ''''), ' ')), catch e, fprintf('%s: %s | %s\n', src{i}, e.identifier, e.message), end
end
% Warnings
put = @(G, i, j, H) subsasgn(G, substruct('()', {i, j}), H);
A = tf(1, [1 1], 'OutputName', 'u', 'InputName', 'x', 'InputUnit', 'V', 'OutputUnit', 'A');
B = tf(1, [1 1], 'OutputName', 'v', 'InputName', 'x', 'InputUnit', 'V', 'OutputUnit', 'A');
C = tf(1, [1 1], 'OutputName', 'u', 'InputName', 'y', 'InputUnit', 'V', 'OutputUnit', 'A');
D = tf(1, [1 1], 'OutputName', 'u', 'InputName', 'x', 'InputUnit', 'W', 'OutputUnit', 'A');
E = tf(1, [1 1], 'OutputName', 'u', 'InputName', 'x', 'InputUnit', 'V', 'OutputUnit', 'B');
T = tf({1 2; 3 4}, [1 1], 'InputName', {'x1', 'x2'}, 'OutputName', {'y1', 'y2'}, 'InputUnit', {'V', 'V'}, 'OutputUnit', {'A', 'A'}); T.InputGroup.g = 1; T.OutputGroup.h = 1;
U = T(:, 1); U.InputName = 'other'; V = T(1, 1); V.InputUnit = 'W'; W = T(1, 1); W.OutputName = 'other'; X = T(1, 1); X.OutputUnit = 'B';
Y = T; Y.InputGroup.g = 2; Z = T; Z.OutputGroup.h = 2; R = T(:, 1); R.InputName = 'other'; R.InputGroup = struct('g', 1);
src = {'A+B', 'A+C', 'A+D', 'A+E', '[A B]', '[A; C]', '[A E]', '[A; D]', 'set(T,''InputName'',{''a'',''a''})', 'tf({1 2},1,''InputName'',{''a'',''a''})', 'T([1 1],1)', 'T(1,[1 1])', '[T T]', 'append(T,T)', ...
    'put(T,1,1,U(1,1))', 'put(T,1,1,V)', 'put(T,1,1,W)', 'put(T,1,1,X)', 'put(T,1,1:2,Y(1,:))', 'put(T,1:2,1,Z(:,1))'};
for i = 1:numel(src)
    lastwarn('')
    try, G = eval(src{i}); catch e, fprintf('%s: %s | %s\n', src{i}, e.identifier, e.message); end
    [m, id] = lastwarn; fprintf('%s: %s | %s\n', src{i}, id, m);
end
warning('on', 'all'), lastwarn('')
clear -regexp ^(?!dt__)
