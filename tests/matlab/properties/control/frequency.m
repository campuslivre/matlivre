% Properties that frequency responses, margins and bandwidths must keep, on models with known zeros,
% poles and gain. Every line counts the answers that keep one; one that does not is shown as WRONG.
warning('off', 'all');
rng(1);
kinds = {'separate', 'pairs', 'light damping', 'integrator', 'two integrators', 'right zeros', 'unstable', ...
    'discrete', 'discrete pairs', 'slow discrete', 'discrete integrator', 'whole circle'};
names = {'bode, nyquist and evalfr: values', 'bode and nyquist: channels of a 2-by-2 model', ...
    'bode: phase and its turn', 'margin: gain 1 and phase at Wcp', 'margin: phase -180 and gain at Wcg', ...
    'margin: no crossing nearer to 0 dB', 'margin: no phase nearer to -180', 'bandwidth: first frequency at -3 dB', ...
    'margins of tf, zpk and ss'};
right = zeros(1, numel(names));
count = zeros(1, numel(names));
for j = 1:144
    kind = kinds{mod(j - 1, 12) + 1};
    n = mod(floor((j - 1) / 12), 6) + 1;
    m = floor((n + 1) * rand);
    if strcmp(kind, 'right zeros'), m = max(m, 1); end
    G = model(kind, m, n);
    w = grid_of(G);
    % A gain that puts a crossing of 0 dB between the roots
    G.k = G.k / abs(response(G, w(ceil(numel(w) * (0.3 + 0.4 * rand)))));
    h = response(G, w);
    Z = zpk(G.z, G.p, G.k, G.ts);
    classes = {Z, tf(Z), ss(Z)};
    called = {'zpk', 'tf', 'ss'};
    [gm, pm] = nearest(G, w, h);
    drop = first_drop(G, w, h);
    for c = 1:3
        M = classes{c};
        ok = nan(1, numel(names));
        % Values and phase
        few = w(round(linspace(1, numel(w), 60)));
        v = response(G, few);
        e = rounding(G, M, few);
        [mag, ~] = bode(M, few);
        [re, im] = nyquist(M, few);
        ok(1) = all(abs(mag(:).' - abs(v)) <= e .* abs(v)) && all(abs(re(:).' + 1i * im(:).' - v) <= e .* abs(v));
        for i = 1:10:60
            x = 1i * few(i);
            if G.ts, x = exp(x * G.ts); end
            ok(1) = ok(1) && abs(evalfr(M, x) - v(i)) <= e(i) * abs(v(i));
        end
        % Each channel has its own factor, so that one in the place of another shows
        part = 5:10:60;
        H = [M, 2 * M; 3 * M, 4 * M];
        [re, im] = nyquist(H, few(part));
        mag = bode(H, few(part));
        ok(2) = isequal(size(re), size(im), size(mag), [2 2 6]);
        for i = 1:4 * ok(2)
            [a, b] = ind2sub([2 2], i);
            x = (2 * a + b - 2) * v(part);
            ok(2) = ok(2) && all(abs(reshape(re(a, b, :) + 1i * im(a, b, :), 1, []) - x) <= e(part) .* abs(x)) ...
                && all(abs(reshape(mag(a, b, :), 1, []) - abs(x)) <= e(part) .* abs(x));
        end
        many = w(1:12:end);
        e = rounding(G, M, many);
        [~, phase] = bode(M, many);
        % Where no digit of the response is left there is nothing to compare
        phase = phase(e < 0.1);
        phase = phase(:).' * pi / 180;
        many = many(e < 0.1);
        digits_left = all(e < 0.1);
        v = response(G, many);
        e = e(e < 0.1);
        ok(3) = all(abs(angle(exp(1i * phase) ./ v)) <= 2 * e) ...
            && all(abs(diff(phase) - angle(v(2:end) ./ v(1:end-1))) <= 2 * (e(1:end-1) + e(2:end)));
        % The turn of 360 degrees is the one that the angles of the factors add up to. It is known without
        % a choice when the gain is positive and no root is in the right half plane or outside the circle.
        % Where digits are lost, rounding alone can have moved poles out of the circle
        if digits_left && G.k > 0 && all(real(apart(G, 0, [G.z, G.p])) >= 0) && (G.ts == 0 || all(abs([G.z, G.p]) <= 1))
            ok(3) = ok(3) && abs(phase(1) - total_angle(G, many(1))) < 1;
        end
        % Margins
        [Gm, Pm, Wcg, Wcp] = margin(M);
        [g, p, wg, wp, lost] = spread(G, M, gm.w, pm.w);
        if isfinite(Pm) || (isfinite(pm.value) && lost < 0.1)
            v = response(G, Wcp);
            e = tolerance(G, M, Wcp);
            ok(4) = abs(abs(v) - 1) <= e && abs(angle(-v * exp(-1i * Pm * pi / 180))) <= e && Pm > -180 && Pm <= 180;
        end
        if (isfinite(Gm) && Gm > 0) || (isfinite(gm.value) && lost < 0.1)
            v = response(G, Wcg);
            e = tolerance(G, M, Wcg);
            ok(5) = abs(angle(-v)) <= e && abs(Gm * abs(v) - 1) <= e;
        end
        if lost < 0.1
            if isfinite(gm.value), ok(6) = abs(log(Gm)) <= abs(log(gm.value)) + g; end
            if isfinite(pm.value), ok(7) = abs(Pm) <= abs(pm.value) + p; end
            % The one of the grid can only be as near as another crossing by chance
            ok(9) = alike(log(Gm), log(gm.value), g) && alike(Pm, pm.value, p) ...
                && alike(Wcg, gm.w, wg) && alike(Wcp, pm.w, wp);
        end
        % The gain at w = 0, which everything is compared with, needs some digits too
        e = rounding(G, M, 0);
        if ~isnan(drop) && e < 0.1
            b = bandwidth(M);
            if isinf(drop)
                ok(8) = isinf(b);
            else
                e = e + tolerance(G, M, drop);
                v = abs(response(G, b) / response(G, 0));
                ok(8) = abs(v / 10 ^ (-3 / 20) - 1) <= e && alike(b, drop, drop * e / abs(real(slope(G, drop))));
            end
        end
        for i = find(ok == 0)
            fprintf('WRONG %s: model %d, %s, %d zeros and %d poles, %s\n', names{i}, j, kind, numel(G.z), n, called{c});
        end
        right = right + (ok == 1);
        count = count + ~isnan(ok);
    end
end
for i = 1:numel(names), fprintf('%s: %d of %d\n', names{i}, right(i), count(i)); end
clear

% The zeros, poles, gain and sample time of a model with m zeros and n poles
function G = model(kind, m, n)
G.ts = 0;
p = -(1:n) - 0.6 * rand(1, n);
z = -(1:m) - 0.7 - 0.2 * rand(1, m);
sign_of_k = 1;
switch kind
    case {'pairs', 'discrete pairs'}
        p = pairs(n, 0.3);
        z = 0.7 * pairs(m, 0.3) - 0.05;
        sign_of_k = sign(rand - 0.3);
    case 'light damping'
        p = pairs(n, 0.001);
        z = 1.1 * pairs(m, 0.002);
    case {'integrator', 'discrete integrator'}
        p(1) = 0;
    case 'two integrators'
        p(1:min(2, n)) = 0;
    case 'right zeros'
        z = -z;
        sign_of_k = sign(rand - 0.5);
    case 'unstable'
        p(1) = 0.5 + rand;
    case 'slow discrete'
        p = -10 .^ (-4 * rand(1, n));
        z = -3 * rand(1, m);
    case 'whole circle'
        % Also at the left of the circle, near the Nyquist frequency, and with zeros outside it
        G.ts = 2;
        p = 1.9 * rand(1, n) - 0.95;
        z = 3 * rand(1, m) - 1.5;
end
if any(strcmp(kind, {'discrete', 'discrete pairs', 'slow discrete', 'discrete integrator'}))
    G.ts = 0.1;
    p = exp(G.ts * p);
    z = exp(G.ts * z);
end
G.z = z;
G.p = p;
G.k = sign_of_k;
end

% n roots in complex pairs, with a real one when n is odd
function r = pairs(n, damping)
w = (1:floor(n / 2)) + 0.5 * rand(1, floor(n / 2));
r = [(-damping + 1i) * w, (-damping - 1i) * w];
if mod(n, 2), r = [r, -0.5]; end
end

% The response at each frequency from the zeros, poles and gain. For discrete models z - 1 comes from
% sines, which keeps all digits near z = 1.
function h = response(G, w)
h = G.k * ones(size(w));
for r = G.z, h = h .* apart(G, w, r); end
for r = G.p, h = h ./ apart(G, w, r); end
h(isinf(w)) = G.k * (numel(G.z) == numel(G.p));
end

% From a root to the point of the axis or of the circle
function d = apart(G, w, r)
if G.ts == 0
    d = 1i * w - r;
else
    d = -2 * sin(w * G.ts / 2) .^ 2 + 1i * sin(w * G.ts) + (1 - r);
end
end

% The angles of the factors of the zeros less those of the poles, at a low frequency
function a = total_angle(G, w)
a = 0;
for r = G.z, a = a + angle(apart(G, w, r)); end
for r = G.p, a = a - angle(apart(G, w, r)); end
end

% Frequencies from far below the roots to far above them or the Nyquist frequency (which is left
% out), with more of them near resonances
function w = grid_of(G)
r = [G.p, G.z];
last = Inf;
if G.ts
    r = log(r) / G.ts;
    last = pi / G.ts;
end
sizes = abs(r(r ~= 0));
if isempty(sizes), sizes = 1; end
w = logspace(log10(min(sizes)) - 4, log10(max(sizes)) + 4, 2000);
if G.ts, w = [w, linspace(0, last, 1000)]; end
for a = r(imag(r) > 0), w = [w, imag(a) - real(a) * tan(linspace(-1.55, 1.55, 101))]; end
w = unique(w(w > 0 & w < last * (1 - 1e-9)));
end

% The gain margin nearest to 0 dB and the phase margin nearest to 0, with their frequencies
function [gm, pm] = nearest(G, w, h)
gm = struct('value', Inf, 'w', NaN);
pm = struct('value', Inf, 'w', NaN);
at = zeros(1, 0);
for i = find((imag(h(1:end-1)) > 0) ~= (imag(h(2:end)) > 0))
    at(end+1) = change(@(x) imag(response(G, x)), w(i), w(i+1));
end
at(real(response(G, at)) >= 0) = [];
% The response is also real at both ends
ends = [0, Inf];
if G.ts, ends(2) = pi / G.ts; end
v = real(response(G, ends));
at = [at, ends(v < 0 & isfinite(v))];
for x = at
    g = 1 / abs(response(G, x));
    if abs(log(g)) < abs(log(gm.value)), gm = struct('value', g, 'w', x); end
end
for i = find((abs(h(1:end-1)) > 1) ~= (abs(h(2:end)) > 1))
    x = change(@(x) abs(response(G, x)) - 1, w(i), w(i+1));
    g = angle(-response(G, x)) * 180 / pi;
    if abs(g) < abs(pm.value), pm = struct('value', g, 'w', x); end
end
end

% The first frequency where the gain is 3 dB below the one at w = 0: Inf when there is none and NaN
% when the gain at w = 0 is infinite
function b = first_drop(G, w, h)
b = NaN;
level = abs(response(G, 0)) * 10 ^ (-3 / 20);
if ~isfinite(level), return, end
b = Inf;
i = find(abs(h) < level, 1);
if ~isempty(i), b = change(@(x) abs(response(G, x)) - level, w(i-1), w(i)); end
end

% Where f changes sign between a and b, which 10 divisions by 32 find to the last digit
function x = change(f, a, b)
above = f(a) > 0;
for i = 1:10
    x = linspace(a, b, 33);
    moved = (f(x) > 0) ~= above;
    moved(end) = true;
    k = find(moved, 1);
    a = x(max(k - 1, 1));
    b = x(k);
end
x = b;
end

% How much of the response of M, relative to its size, rounding can change: each coefficient is right
% up to a few eps, and the sum of the terms can be much smaller than the terms
function e = rounding(G, M, w)
x = 1i * w;
if G.ts, x = exp(x * G.ts); end
e = zeros(size(w));
for r = [G.z, G.p], e = e + (abs(x) + abs(r)) ./ abs(apart(G, w, r)); end
if isa(M, 'tf')
    [a, b] = tfdata(M, 'v');
    e = e + polyval(abs(a), abs(x)) ./ abs(prod_of(G, w, G.z) * G.k) + polyval(abs(b), abs(x)) ./ abs(prod_of(G, w, G.p));
elseif isa(M, 'ss')
    [A, B, C, D] = ssdata(M);
    h = abs(response(G, w));
    I = eye(size(A));
    for i = 1:numel(w)
        X = x(i) * I - A;
        u = abs(X \ B);
        v = abs(C / X);
        e(i) = e(i) + (v * (abs(A) + abs(x(i)) * I) * u + v * abs(B) + abs(C) * u + abs(D)) / h(i);
    end
end
e = 20 * (numel(G.p) + 1) * eps * (1 + e);
end

function v = prod_of(G, w, roots_)
v = ones(size(w));
for r = roots_, v = v .* apart(G, w, r); end
end

% Of the response at a frequency that was searched for. The search may stop at 1e-9 of the frequency,
% which moves the response by its slope
function e = tolerance(G, M, w)
if isinf(w), e = 1e-9; return, end
e = rounding(G, M, w) + 1e-9 * (1 + abs(slope(G, w)));
end

% Change of log(h) for a change of log(w): of the gain in the real part, of the phase in the other
function s = slope(G, w)
s = 0;
for r = G.z, s = s + turn(G, w) / apart(G, w, r); end
for r = G.p, s = s - turn(G, w) / apart(G, w, r); end
end

function d = turn(G, w)
d = 1i * w;
if G.ts, d = 1i * w * G.ts * exp(1i * w * G.ts); end
end

% How far rounding moves the logarithm of a gain margin at wg, a phase margin at wp in degrees, and
% both frequencies; e is the larger error of the response there. The error of the phase moves the
% frequency by its slope, and that moves the gain, and the other way round.
function [g, p, dwg, dwp, e] = spread(G, M, wg, wp)
[g, p, dwg, dwp, eg, ep] = deal(0);
if wg > 0 && isfinite(wg)
    s = slope(G, wg);
    eg = tolerance(G, M, wg);
    g = eg * (1 + abs(real(s) / imag(s)));
    dwg = wg * eg / abs(imag(s));
elseif ~isnan(wg)
    eg = tolerance(G, M, wg);
    g = eg;
end
if ~isnan(wp)
    s = slope(G, wp);
    ep = tolerance(G, M, wp);
    p = ep * (1 + abs(imag(s) / real(s))) * 180 / pi;
    dwp = wp * ep / abs(real(s));
end
e = max(eg, ep);
end

% Equal up to an error, both infinite, or both without a frequency
function ok = alike(a, b, within)
ok = isequaln(a, b) || abs(a - b) <= within;
end
