% Properties that conversions between tf, zpk and ss must keep, on models with known zeros, poles
% and gain. Every line counts the models that keep one; a model that does not is shown as WRONG.
warning('off', 'all');
rng(1);
kinds = {'separate', 'pairs', 'close', 'repeated', 'far apart', 'discrete'};
names = {'zpk of ss: zeros, poles and gain', 'zpk of tf: zeros, poles and gain', 'tf of zpk and ss: coefficients', ...
    'values of tf, zpk and ss', 'zeros and gain in other states', 'poles in other states', 'dcgain of tf, zpk and ss', ...
    'sample time of each conversion'};
right = zeros(1, numel(names));
count = zeros(1, numel(names));
for j = 1:210
    kind = kinds{mod(j - 1, 6) + 1};
    n = mod(floor((j - 1) / 6), 8) + 1;
    m = floor((n + 1) * rand);
    [z, p, k, ts] = model(kind, m, n);
    label = sprintf('model %d, %s, %d zeros and %d poles', j, kind, numel(z), n);
    Z = zpk(z, p, k, ts);
    T = tf(Z);
    S = ss(Z);
    [Q, ~] = qr(rand(n) - 0.5);
    M = ss2ss(S, Q);
    ZS = zpk(S);
    ZT = zpk(T);
    ZM = zpk(M);
    TS = tf(S);
    % A double root moves by about eps^(1/2) = 1e-8 and eight close ones by eps^(1/8) = 1e-2, times the
    % size of the terms (exact roots of the rounded polynomial of eight are up to 2e-2 away). The sum of the
    % roots does not have this loss, and near_roots compares it too
    within = 1e-6;
    if strcmp(kind, 'repeated'), within = 1e-4; end
    if strcmp(kind, 'close'), within = 5e-2; end
    ok = nan(1, numel(names));
    [a, b, c] = zpkdata(ZS, 'v');
    ok(1) = near_roots(a, z, within) && near_roots(b, p, within) && near(c, k, 1e-6);
    [a, b, c] = zpkdata(ZT, 'v');
    ok(2) = near_roots(a, z, within) && near_roots(b, p, within) && near(c, k, 1e-6);
    num = [zeros(1, n - numel(z)), k * poly(z)];
    den = poly(p);
    [a, b] = tfdata(T, 'v');
    [c, d] = tfdata(TS, 'v');
    ok(3) = near_all(a, num, 1e-9) && near_all(b, den, 1e-9) && near_all(c, num, 1e-9) && near_all(d, den, 1e-9);
    % On the imaginary axis from the slowest pole to the fastest, or on the unit circle
    x = 1i * [min(abs(p)), sqrt(min(abs(p)) * max(abs(p))), max(abs(p))];
    if ts ~= 0, x = exp(1i * [0.9 1.6 2.5]); end
    ok(4) = true;
    for s = x
        v = k * prod(s - z) / prod(s - p);
        ok(4) = ok(4) && near(evalfr(Z, s), v, 1e-8) && near(evalfr(T, s), v, 1e-8) && near(evalfr(S, s), v, 1e-8);
    end
    % Beyond the poles, where the terms of full matrices are larger than their sum and only its last digits are lost
    for s = 3 * max(abs(p)) * exp(1i * [0.4 1.3 2.5])
        v = k * prod(s - z) / prod(s - p);
        terms = norm(M.B) * norm(M.C) / abs(s) + abs(k);
        ok(4) = ok(4) && abs(evalfr(M, s) - v) <= 1e-8 * abs(v) + 1e-13 * terms;
    end
    [a, b, c] = zpkdata(ZM, 'v');
    % The gain is C*A^(r-1)*B with r more poles than zeros. Rounding the full matrices already changes it by
    % this fraction, which passes the tolerance for some models with poles from 0.01 to 1000
    r = n - numel(z);
    lost = (r > 0) * eps * norm(M.C) * norm(M.A)^(r - 1) * norm(M.B) / abs(k);
    if ~strcmp(kind, 'far apart') || lost < 1e-7
        ok(5) = near_roots(a, z, within) && near_roots(zero(M), z, within) && near(c, k, 1e-6);
    end
    ok(6) = near_roots(pole(M), p, within) && near_roots(b, p, within);
    v = k * prod((ts ~= 0) - z) / prod((ts ~= 0) - p);
    ok(7) = near(dcgain(Z), v, 1e-8) && near(dcgain(S), v, 1e-8) && near(dcgain(T), v, 1e-6);
    ok(8) = isequal(ts, Z.Ts, T.Ts, S.Ts, M.Ts, ZS.Ts, ZT.Ts, ZM.Ts, TS.Ts);
    for i = find(ok == 0), fprintf('WRONG %s: %s\n', names{i}, label); end
    right = right + (ok == 1);
    count = count + ~isnan(ok);
end
for i = 1:numel(names), fprintf('%s: %d of %d\n', names{i}, right(i), count(i)); end
clear

% m zeros, n poles, the gain and the sample time of a stable model; as many zeros as poles give a D
function [z, p, k, ts] = model(kind, m, n)
ts = 0;
k = (1 + 4 * rand) * sign(rand - 0.3);
switch kind
    case 'pairs'
        p = pairs(n);
        z = 0.7 * pairs(m) - 0.05;
    case 'close'
        p = -3 - 1e-3 * (1:n);
        z = -1 - 1e-3 * (1:m);
    case 'repeated'
        p = -[1 1 2 2 3 3 4 4];
        z = -[5 5 6 6 7 7 8 8];
    case 'far apart'
        p = -10 .^ linspace(-2, 3, n);
        z = -2 * 10 .^ linspace(-1, 2, m);
    otherwise
        p = -(1:n) - 0.6 * rand(1, n);
        z = -(1:m) - 0.7 - 0.2 * rand(1, m);
        % Half of the models have their zeros in the right half plane, or outside the unit circle
        if rand < 0.5, z = -z; end
end
p = p(1:n);
z = z(1:m);
if strcmp(kind, 'discrete')
    ts = 0.1;
    p = exp(ts * p);
    z = exp(ts * z);
end
end

% n roots in complex pairs, with a real one when n is odd
function r = pairs(n)
w = (1:floor(n / 2)) + 0.5 * rand(1, floor(n / 2));
r = [(-0.3 + 1i) * w, (-0.3 - 1i) * w];
if mod(n, 2), r = [r, -0.5]; end
end

function ok = near(a, b, within)
ok = abs(a - b) <= within * abs(b);
end

% Whether each coefficient is near, with a floor for the exact zeros. A NaN is not near
function ok = near_all(a, b, within)
ok = numel(a) == numel(b) && all(abs(a - b) <= within * abs(b) + 1e-13 * max(abs(b)));
end

% Whether each root has its own near one in the other list, and the sums of both lists agree
function ok = near_roots(a, b, within)
ok = numel(a) == numel(b) && abs(sum(a) - sum(b)) <= 1e-6 * sum(abs(b));
for r = reshape(b, 1, [])
    if ~ok, return, end
    [d, i] = min(abs(a - r));
    ok = d <= within * max(abs(r), 1e-3);
    a(i) = [];
end
end
