% Zeros, gains and values of ss models where rounding decides: high relative degrees, fast poles,
% improper models, matrices that are almost singular
show = @(label, v) fprintf('%s: %s\n', label, mat2str(v, 5));
fail = @(label, e) fprintf('%s: %s | %s\n', label, e.identifier, e.message);
% The exact numerator is 1
S = ss([1 -2 14 4; 26 -20 99 25; 9 -6 35 10; -24 16 -92 -26], [1; 5; 2; -5], [-1 -1 -2 -2], 0);
show('integer matrices, zero', zero(S));
show('integer matrices, numerator', cell2mat(tfdata(tf(S))));
[z, p, k] = zpkdata(zpk(S), 'v');
show('integer matrices, zpk zeros', z);
show('integer matrices, zpk gain', k);
fprintf('integer matrices, dcgain %.8f and of the tf %.8f\n', dcgain(S), dcgain(tf(S)));
% One zero, seven poles
Z = zpk(-6, [-8+16i -8-16i -2+11i -2-11i -8+5i -8-5i -21], 1);
S = ss(Z);
show('one zero of seven poles, zero', zero(S));
[z, p, k] = zpkdata(zpk(S), 'v');
show('one zero of seven poles, gain', k);
show('one zero of seven poles, numerator', cell2mat(tfdata(tf(S))));
[m, f] = bode(S, [1 100]); show('one zero of seven poles, phase of ss', f(:)');
[m, f] = bode(Z, [1 100]); show('one zero of seven poles, phase of zpk', f(:)');
[y, t] = step(S); fprintf('one zero of seven poles, step of ss: %d samples to %.5g\n', numel(t), t(end));
[y, t] = step(Z); fprintf('one zero of seven poles, step of zpk: %d samples to %.5g\n', numel(t), t(end));
% How many of 60 models with one zero come back with another number of zeros or another gain
for d = 1:6
    n = d + 1;
    direct = 0;
    dense = 0;
    v = (1:n)';
    H = eye(n) - 2 * (v * v') / (v' * v);
    for j = 1:60
        p = -(mod(j * (3:2:2*n+1) + (1:n).^2, 23) + 1);
        Z = zpk(-(mod(5 * j, 19) + 1.5), p, 1);
        S = ss(Z);
        [z, q, k] = zpkdata(zpk(S), 'v');
        direct = direct + (numel(z) ~= 1 || abs(k - 1) > 1e-3);
        [z, q, k] = zpkdata(zpk(ss(H * S.A * H, H * S.B, S.C * H, S.D)), 'v');
        dense = dense + (numel(z) ~= 1 || abs(k - 1) > 1e-3);
    end
    fprintf('relative degree %d: %d of 60 wrong, %d in dense states\n', d, direct, dense);
end
% Slow zeros and fast poles
show('zeros -1 -2 -5 under -1e4 (three) and -1e5', zero(ss(zpk([-1 -2 -5], [-1e4 -1e4 -1e4 -1e5], 1))));
show('zeros -1 -2 -5 under -1e4 -2e4 -3e4 -1e5', zero(ss(zpk([-1 -2 -5], [-1e4 -2e4 -3e4 -1e5], 1))));
show('zeros -1 -2 -5 under -1e5 (three) and -1e6', zero(ss(zpk([-1 -2 -5], [-1e5 -1e5 -1e5 -1e6], 1))));
% More zeros than poles
H = ss(zpk([-1 -10 -20 -30], -1e5, 1e5));
show('improper, zero', zero(H));
show('improper, dcgain', [dcgain(H) dcgain(zpk(H)) dcgain(tf(H))]);
show('improper, zeros -1 -2 -3 -4 over -1e4', zero(ss(zpk([-1 -2 -3 -4], -1e4, 1))));
G = zpk([], [-10 -1e4 -1e6 -1e7], 1e18);
show('inverse, zero', zero(inv(ss(G))));
show('inverse, dcgain of the tf', dcgain(tf(inv(ss(G)))));
show('improper with two channels, zero', zero(ss(zpk({[-1 -2 -3 -4] []; [] -5}, {-1e5 -1; -1 -6}, [1 0; 0 1]))));
for p = [-1e3 -1e4 -1e5 -1e6]
    Z = zpk([-1 -2 -3 -4], p, 1);
    show(sprintf('improper over %g, bode of zpk, of ss and evalfr of ss', p), [bode(Z, 1) bode(ss(Z), 1) abs(evalfr(ss(Z), 1i))]);
end
% The inverse of a model with two channels
N = tf({[-.2 -.6 -.6 .2], 1.1; [-1.1 .3], [.7 -1 -.2 .8]}, {[1 .4 0 0], [1 .2 -.7 -.6]; [1 0], [1 -1 -1.4 1.9]});
x = .5 + .5i;
show('inverse of the value', inv(evalfr(N, x)));
show('value of the inverse, tf', evalfr(inv(N), x));
show('value of the inverse, zpk', evalfr(inv(zpk(N)), x));
show('value of the inverse, ss', evalfr(inv(ss(N)), x));
% Very different sizes in E and in A
try
    G = ss(diag([-1 -1]), [1; 1], [1 1], 0); G.E = diag([1e4 1e-12]);
    show('small entry of E, pole', pole(G));
    show('small entry of E, value and magnitude', [evalfr(G, 1i*1e12) bode(G, 1e12)]);
catch e, fail('small entry of E', e); end
try
    G = ss([-1e6 0; 0 -1e-11], [1e6; 1e-11], [1 1], 0); G.E = diag([1 0]);
    show('small entry of A, dcgain', dcgain(G));
    show('small entry of A, pole', pole(G));
catch e, fail('small entry of A', e); end
G = append(ss(0, 1, 1, 0), ss(-10, 10, 1, 0), ss([0 1; -1e18 -1e8], [0; 1e18], [1 0], 0));
show('channels of different speeds, dcgain', dcgain(G));
show('channels of different speeds, value', evalfr(G, 0));
% Almost singular
D = [0.1 0.2 0.3; 0.4 0.5 0.6; 0.7 0.8 0.9];
try
    H = inv(ss(D)); fprintf('inverse of a rank 2 matrix: largest %.1g, finite %d\n', max(abs(H.D(:))), all(isfinite(H.D(:))));
catch e, fail('inverse of a rank 2 matrix', e); end
try
    H = inv(D * ss(-1, 1, 1, 0)); show('inverse of a rank 2 model, finite', isfinite(evalfr(H, 1)));
catch e, fail('inverse of a rank 2 model', e); end
try
    G = ss(diag([-1 -2 -3 -4]), ones(4, 1), ones(1, 4), 0);
    H = ss2ss(G, magic(4)); show('ss2ss with magic(4), values', [evalfr(G, 1) evalfr(H, 1)]);
catch e, fail('ss2ss with magic(4)', e); end
% NaN as a point
show('evalfr at NaN', [evalfr(ss(-1, 1, 1, 0), NaN) evalfr(tf([2 1], [1 1]), NaN) evalfr(zpk([], -1, 1), NaN)]);
% Complex matrices in states of different sizes
B = [1i 1 0; 1 2 1; 1 1 -1];
for s = [1 1e4 1e5 1e6]
    T = diag([1 s s^2]);
    G = ss(T \ B * T, T \ [1; 0; 0], [1 0 0] * T, 0);
    show(sprintf('complex, scale %g, poles by real part', s), sort(real(pole(G)))');
    fprintf('complex, scale %g, magnitude of zpk %.5g and of ss %.5g\n', s, bode(zpk(G), 1), abs(evalfr(G, 1i)));
end
clear show fail S Z z p k m f y t d n direct dense v H j q G N x D e B s T
