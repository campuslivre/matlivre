% Properties of the time responses of tf, zpk and ss models, on stable models with known zeros, poles
% and gain. The right values come from partial fractions, computed here from the zeros, poles and gain.
% Every line counts the models that keep a property; a model that does not is shown as WRONG.
warning('off', 'all');
rng(4);
kinds = {'separate', 'pairs', 'light damping', 'slow tail', 'far apart', 'repeated', ...
    'discrete', 'discrete slow', 'discrete light damping', 'discrete filter'};
names = {'step of tf, zpk and ss', 'impulse of tf, zpk and ss', 'lsim of tf, zpk and ss', 'lsim of ones is the step', ...
    'lsim of a ramp', 'initial from B is the impulse', 'step at the end is dcgain', 'step is the integral of the impulse', ...
    'two inputs and two outputs', 'times of a response', 'stepinfo of samples', 'stepinfo of a model'};
right = zeros(1, numel(names));
count = zeros(1, numel(names));
for j = 1:160
    kind = kinds{mod(j - 1, 10) + 1};
    n = mod(floor((j - 1) / 10), 8) + 1;
    m = floor(n * rand);
    % Some models have as many zeros as poles, and a response that starts with a jump
    if rand < 0.2, m = n; end
    [z, p, k, ts] = model(kind, m, n);
    label = sprintf('model %d, %s, %d zeros and %d poles', j, kind, numel(z), n);
    Z = zpk(z, p, k, ts);
    T = tf(Z);
    S = ss(Z);
    if ts == 0
        s = p;
        t = linspace(0, 8 / min(-real(s)), 401)';
        way = {[], 'zoh'};
    else
        % A pole of a discrete model decays like this continuous one
        s = log(p) / ts;
        t = (0:min(2000, ceil(8 / min(-real(s)) / ts)))' * ts;
        way = {};
    end
    % The step is g plus the sum of (r + w t) .* exp(s t), where only double poles have a w. The
    % impulse, its derivative or its difference, is the sum of (q + v t) .* exp(s t)
    one = double(ts ~= 0);
    g = real(k * prod(one - z) / prod(one - p));
    r = zeros(1, n);
    w = r;
    for i = 1:n
        others = p(p ~= p(i));
        r(i) = k * prod(p(i) - z) / prod(p(i) - others) / (p(i) - one);
        if any(p(1:i-1) == p(i))
            w(i) = r(i);
            r(i) = r(i) * (sum(1 ./ (p(i) - z)) - sum(1 ./ (p(i) - others)) - 1 / (p(i) - one));
        elseif any(p(i+1:n) == p(i))
            r(i) = 0;
        end
    end
    v = w .* s;
    q = r .* s + w;
    direct = 0;
    if ts ~= 0
        % The first sample of a discrete impulse is the direct term. No discrete model has double poles
        q = r .* (1 - 1 ./ p) / ts;
        direct = (numel(z) == n) * k / ts;
    end
    y = curve(t, s, r, w, g);
    h = curve(t, s, q, v, 0);
    if ts ~= 0, h(1) = direct; end
    % The terms of the sums may be much larger than the response, and only their last digits are lost. The
    % errors of up to 2000 steps with 8 states add up to some 4e-12. Poles far apart lose 13 bits (1e-12)
    % in one step, as long as 2000 time constants of the fastest pole, whose exponential is squared that far.
    digits = 1e-11;
    within = digits * (abs(g) + sum(abs(r) + abs(w)));
    within_h = digits * (sum(abs(q) + abs(v)) + abs(direct));
    % The coefficients of the tf are rounded, which moves its frequency response by this much
    lost = 1e-15 * rounding(z, p, k, ts);
    if ts == 0, lost_h = lost * max(abs(p)); else, lost_h = lost / ts; end
    % With many poles near z = 1 they do not hold the model any more, and there is nothing to compare
    holds = lost < 1e-6 * max(abs(y));
    ok = nan(1, numel(names));
    ok(1) = near(step(Z, t), y, within) && near(step(S, t), y, within) && (~holds || near(step(T, t), y, within + lost));
    ok(2) = near(impulse(Z, t), h, within_h) && near(impulse(S, t), h, within_h) ...
        && (~holds || near(impulse(T, t), h, within_h + lost_h));
    % A random input that is held between its samples is a sum of late steps
    few = t(1:min(end, 401));
    u = 2 * rand(numel(few), 2) - 1;
    total = sum(abs([u(1, 1); diff(u(:, 1))]));
    a = held(u(:, 1), y);
    ok(3) = near(lsim(Z, u(:, 1), few, way{:}), a, within * total) && near(lsim(S, u(:, 1), few, way{:}), a, within * total) ...
        && (~holds || near(lsim(T, u(:, 1), few, way{:}), a, (within + lost) * total));
    ok(4) = near(lsim(Z, ones(size(t)), t), y, within) && near(lsim(S, ones(size(t)), t), y, within);
    % x' = A x from x = B in continuous time; in discrete time the impulse gets to B a sample later
    a = h;
    b = within_h;
    if ts ~= 0, a = ts * h(2:end); b = ts * b; end
    % The same states in another order and in units of 2, 4, 8..., which rounds nothing
    M = eye(n);
    M = ss2ss(S, M(randperm(n), :) * diag(2 .^ randi([-3 3], 1, n)));
    ok(6) = near(initial(S, S.B, t(1:numel(a))), a, b) && near(initial(M, M.B, t(1:numel(a))), a, b);
    % After 40 time constants of the slowest pole nothing is left of the transients
    last = 40 / min(-real(s));
    if ts == 0, a = linspace(0, last, 9)'; else, a = (0:ceil(last / ts))' * ts; end
    ok(7) = near(final(Z, a), g, within) && near(final(S, a), g, within) && (~holds || near(final(T, a), g, within + lost));
    if ts ~= 0
        ok(8) = near(ts * cumsum(impulse(S, t)), step(S, t), within + ts * within_h * numel(t));
    else
        % Boole's rule over every four steps, and the bound of its error by the sixth derivative
        d = 0.1 / max(abs(s));
        a = (0:400)' * d;
        b = impulse(S, a);
        b = 2 * d / 45 * (7 * b(1:4:end-4) + 32 * b(2:4:end) + 12 * b(3:4:end) + 32 * b(4:4:end) + 7 * b(5:4:end));
        bound = 2 / 945 * d ^ 6 * sum(abs(q .* s .^ 6 ./ real(s)) + abs(v .* s .^ 4) + 6 * abs(v .* s .^ 4));
        a = step(S, a);
        ok(8) = near(a(1) + cumsum(b), a(5:4:end), within + bound);
        % The integral of the step
        a = (r - w ./ s) ./ s;
        b = w ./ s;
        x = curve(t, s, a, b, -sum(a)) + g * t;
        e = digits * (abs(g) * t(end) + sum(abs(a) + abs(b)));
        ok(5) = near(lsim(Z, t, t, [], 'foh'), x, e) && near(lsim(S, t, t, [], 'foh'), x, e);
    end
    % The impulse of the channels beside the model, which have one pole, starts a sample later in discrete time
    b = 0.6 - 1.1 * (ts == 0);
    P = zpk([], b, 0.25, ts);
    if ts == 0
        e = curve(t, b, 0.25 / b, 0, -0.25 / b);
        f = curve(t, b, 0.25, 0, 0);
        c = 1;
    else
        e = curve(t, log(b) / ts, 0.25 / (b - 1), 0, 0.25 / (1 - b));
        f = [0; curve(t(1:end-1), log(b) / ts, 0.25 / ts, 0, 0)];
        c = 1 / ts;
    end
    x = [held(u(:, 1), y) + held(u(:, 2), e), 3 * held(u(:, 2), y) - 2 * held(u(:, 1), e)];
    a = 3 * (within + digits);
    b = 3 * (within_h + digits * c);
    c = a * sum(sum(abs([u(1, :); diff(u)])));
    ok(9) = true;
    for G = {[Z, P; -2 * P, 3 * Z], [S, P; -2 * P, 3 * S]}
        ok(9) = ok(9) && near(step(G{1}, t), cat(3, [y, -2 * e], [e, 3 * y]), a) && near(lsim(G{1}, u, few, way{:}), x, c) ...
            && near(impulse(G{1}, t), cat(3, [h, -2 * f], [f, 3 * h]), b);
    end
    % The times that come back, and the automatic ones: equal steps from 0, with the values of the curve there
    [~, a] = step(Z, t);
    [~, b] = impulse(Z, t);
    ok(10) = near(a, t, 1e-12 * t(end)) && near(b, t, 1e-12 * t(end));
    for G = {Z, S}
        [a, b] = step(G{1});
        dt = b(2);
        ok(10) = ok(10) && dt > 0 && near(b, (0:numel(b) - 1)' * dt, 1e-12 * b(end)) && near(a, curve(b, s, r, w, g), within);
        [a, c] = impulse(G{1});
        ok(10) = ok(10) && near(c, (0:numel(c) - 1)' * c(2), 1e-12 * c(end)) && (ts == 0 || near([dt c(2)], [ts ts], 4 * eps * ts));
        e = curve(c, s, q, v, 0);
        if ts ~= 0, e(1) = direct; end
        ok(10) = ok(10) && near(a, e, within_h);
    end
    % A finer curve to compare with, although a discrete one only has its own samples
    fine = dt / 4;
    if ts ~= 0, fine = ts; end
    % By then all the transients together are less than 1 % of g and of the largest distance from it, in
    % twice the time with double poles
    e = min(abs(g), max(abs(y - g)));
    last = max([(1 + any(w)) * log(100 * n * (abs(r) + abs(w)) / e) ./ -real(s), 20 * dt]);
    x = curve((0:ceil(last / fine))' * fine, s, r, w, g);
    a = (0:floor((numel(x) - 1) * fine / dt))' * dt;
    e = curve(a, s, r, w, g);
    ok(11) = same_info(stepinfo(e, a, g), info(e, a, g));
    % The part of the slow pole may be too small beside the others for MATLAB to wait for it
    tail = strcmp(kind, 'slow tail') && abs(r(1)) < 0.1 * max(abs(r));
    ok(12) = agrees(stepinfo(Z), x, fine, dt, g, tail, b(end)) && agrees(stepinfo(S), x, fine, dt, g, tail, b(end));
    for i = find(ok == 0), fprintf('WRONG %s: %s\n', names{i}, label); end
    right = right + (ok == 1);
    count = count + ~isnan(ok);
end
for i = 1:numel(names), fprintf('%s: %d of %d\n', names{i}, right(i), count(i)); end
clear

% m zeros, n poles, the gain and the sample time of a stable model
function [z, p, k, ts] = model(kind, m, n)
ts = 0;
k = (1 + 4 * rand) * sign(rand - 0.3);
p = -(1:n) - 0.6 * rand(1, n);
z = -(1:m) - 0.7 - 0.2 * rand(1, m);
switch kind
    case 'pairs'
        p = pairs(n, 0.3);
        z = 0.7 * pairs(m, 0.3) - 0.05;
    case 'light damping'
        p = pairs(n, 0.01);
        z = 0.7 * pairs(m, 0.3) - 0.05;
    case 'slow tail'
        % A zero beside the slow pole leaves it a small part of the response
        p(1) = -0.02 - 0.02 * rand;
        if m > 0, z(1) = 1.05 * p(1); end
    case 'far apart'
        p = -10 .^ linspace(-2, 3, n);
        z = -2 * 10 .^ linspace(-1, 2, m);
    case 'repeated'
        p = -[1 1 2 2 3 3 4 4];
        p = p(1:n);
    case 'discrete'
        ts = 0.1;
        p = exp(ts * p);
        z = exp(ts * z);
    case 'discrete slow'
        ts = 0.5;
        p = [0.998 -0.7 0.9 0.3 -0.4 0.6 0.1 -0.2] - 0.01 * rand(1, 8) .* [0.1 1 1 1 1 1 1 1];
        p = p(1:n);
        z = 0.8 - 0.2 * (1:m);
    case 'discrete light damping'
        ts = 0.2;
        p = exp(ts * pairs(n, 0.01));
        z = exp(ts * (0.7 * pairs(m, 0.3) - 0.05));
    case 'discrete filter'
        % A Butterworth filter, whose poles are all near 1 and zeros all at -1
        ts = 1;
        s = 0.03 * exp(1i * pi * (2 * (1:floor(n / 2)) + n - 1) / (2 * n));
        s = [s, conj(s), -0.03 * ones(1, mod(n, 2))];
        p = (2 + s) ./ (2 - s);
        z = -ones(1, n);
        k = real(prod(1 - p)) / 2 ^ n;
end
end

% n roots in complex pairs of this damping, with a real one when n is odd
function r = pairs(n, damping)
w = (1:floor(n / 2)) + 0.5 * rand(1, floor(n / 2));
r = [(-damping + 1i) * w, (-damping - 1i) * w];
if mod(n, 2), r = [r, -0.5]; end
end

% Whether two arrays have the same size and are near. A NaN is not near
function ok = near(a, b, within)
ok = isequal(size(a), size(b)) && all(abs(a(:) - b(:)) <= within);
end

function y = curve(t, s, r, w, g)
y = g * ones(size(t));
for i = 1:numel(s), y = y + (r(i) + w(i) * t) .* exp(s(i) * t); end
y = real(y);
end

% The response to an input that is held between its samples, from the step y
function x = held(u, y)
x = conv([u(1); diff(u)], y(1:numel(u)));
x = x(1:numel(u));
end

function y = final(G, t)
y = step(G, t);
y = y(end);
end

% The largest change of the frequency response when each coefficient of the numerator and of the
% denominator changes by one part in itself: |s| + |root| instead of |s - root| bounds their terms
function e = rounding(z, p, k, ts)
if ts == 0
    s = 1i * [0, abs(p), abs(imag(p)), 10 .^ (-3:0.1:4)];
else
    s = exp(1i * [0, abs(angle(p)), 10 .^ (-4:0.1:0.4), pi]);
end
num = abs(k);
num_terms = num;
den = 1;
den_terms = 1;
for a = z, num = num .* abs(s - a); num_terms = num_terms .* (abs(s) + abs(a)); end
for a = p, den = den .* abs(s - a); den_terms = den_terms .* (abs(s) + abs(a)); end
e = max((num_terms + num .* den_terms ./ den) ./ den);
end

% The definitions of stepinfo on samples of a response from 0 to g, with straight lines between them
function q = info(y, t, g)
x = y / g;
i = find(x >= 0.9, 1);
q.RiseTime = reach(x, t, i, 0.9) - reach(x, t, find(x >= 0.1, 1), 0.1);
e = abs(x - 1);
q.TransientTime = reach(e, t, find(e > 0.02 * max(e), 1, 'last') + 1, 0.02 * max(e));
q.SettlingTime = reach(e, t, find(e > 0.02, 1, 'last') + 1, 0.02);
% The step of a single pole gets to exactly 0.9 at a sample, and only the next one is past it
i = find(x >= 0.9 + 1e-12, 1);
q.SettlingMin = min(y(i:end));
q.SettlingMax = max(y(i:end));
q.Overshoot = max(0, 100 * (max(x) - 1));
q.Undershoot = max(0, -100 * min(x));
[q.Peak, i] = max(abs(y));
q.PeakTime = t(i);
end

% When the line that ends at sample i crosses the level
function a = reach(x, t, i, level)
a = t(i);
if i > 1, a = t(i-1) + (t(i) - t(i-1)) * (level - x(i-1)) / (x(i) - x(i-1)); end
end

function ok = same_info(q, e)
ok = true;
for f = fieldnames(e)', ok = ok && abs(q.(f{1}) - e.(f{1})) <= 1e-9 * max(1, abs(e.(f{1}))); end
end

% Whether stepinfo gives what the curve x with the step `fine` says, for samples that are dt apart
function ok = agrees(q, x, fine, dt, g, tail, last)
x = x / g;
% Sampling may miss a crossing next to a peak: 20 samples a period miss 1.3 % of its height. Crossings
% are placed between two samples, so they are at most one step away from the curve's
a = find(x >= 0.9 * 0.987, 1) - find(x >= 0.1 * 1.013, 1);
b = find(x >= 0.9 * 1.013, 1) - find(x >= 0.1 * 0.987, 1);
ok = q.RiseTime >= a * fine - dt - fine && q.RiseTime <= b * fine + dt + fine;
% MATLAB ends the simulation where the response is nearly flat beside its whole range, and what has not
% settled by then has no settling time (R2026b, see corner_time.m: a slow tail, and a threshold of 5e-4
% of the range). That is no error if the curve does settle later than the automatic times of step
if isnan(q.SettlingTime)
    ok = ok && (tail || 0.02 <= 5e-4 * (max(x) - min(x))) && find(abs(x - 1) > 0.02, 1, 'last') * fine > last;
else
    ok = ok && settles(q.SettlingTime, x, 0.02, fine, dt);
end
% The peak of a slow tail is then the last sample
if tail && isnan(q.SettlingTime), return, end
ok = ok && settles(q.TransientTime, x, 0.02 * max(abs(x - 1)), fine, dt);
% The sample nearest to a peak is at most half a step away from it
half = dt / fine / 2;
ok = ok && peaks(1 + q.Overshoot / 100, x, half) && peaks(q.Peak / abs(g), abs(x), half);
[high, i] = max(-x);
low = min(-x(max(1, floor(i - half))), -x(min(end, ceil(i + half))));
ok = ok && q.Undershoot / 100 >= max(low, 0) - 1e-9 && q.Undershoot / 100 <= max(high, 0) + 1e-9;
% The largest value after the rise is that of the whole response, and the least one is at most that of
% a response that settles from above
ok = ok && peaks(max(q.SettlingMin / g, q.SettlingMax / g), x, half) && min(q.SettlingMin / g, q.SettlingMax / g) <= 1.02;
% PeakTime is where the curve has that peak
i = round(q.PeakTime / fine) + 1;
ok = ok && (q.Peak < 1.02 * abs(g) || (i >= 1 && i <= numel(x) && abs(abs(x(i)) - q.Peak / abs(g)) < 1e-6));
end

% Whether the last time that the curve is this far from 1 is near the time a
function ok = settles(a, x, level, fine, dt)
early = max([1; find(abs(x - 1) > level * 1.013, 1, 'last')]) - 1;
late = max([0; find(abs(x - 1) > level * 0.987, 1, 'last')]);
ok = a >= early * fine - dt - fine && a <= late * fine + dt + fine;
end

% Whether v is the peak of the curve, or a sample next to it. Without a peak the largest sample
% depends on how long the simulation goes on, at least to the 2 % of the settling time
function ok = peaks(v, x, half)
[high, i] = max(x);
low = min(x(max(1, floor(i - half))), x(min(end, ceil(i + half))));
if high < 1.02
    low = min(low, 0.98);
    high = max(high, 1.01);
end
ok = v >= low - 1e-9 && v <= high + 1e-9;
end
