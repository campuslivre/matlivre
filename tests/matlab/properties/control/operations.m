% Properties that operations between models must keep: the value of the result at a point is the
% operation on the values of the models there, and its sample time is theirs. The values come from
% the zeros, poles and gains or the matrices the models are made from. Every line counts the pairs
% of models that keep one; a pair that does not is shown as WRONG.
warning('off', 'all');
rng(2);
classes = {'tf', 'zpk', 'ss'};
kinds = {'separate', 'pairs', 'integrator'};
names = {'sum, difference and parallel', 'product, series and power', 'quotients', 'feedback', ...
    'inverse', 'transposes', 'append and blkdiag', 'reading channels', 'assigning channels', ...
    'feedback of 2x2 models'};
right = zeros(1, numel(names));
count = zeros(1, numel(names));
% 9 pairs of classes, one and two channels, continuous and discrete: 216 models of each class
for j = 1:324
    first = classes{mod(j - 1, 3) + 1};
    second = classes{mod(floor((j - 1) / 3), 3) + 1};
    n = mod(floor((j - 1) / 9), 2) + 1;
    ts = 0.1 * mod(floor((j - 1) / 18), 2);
    kind = kinds{mod(floor((j - 1) / 36), 3) + 1};
    [G, g] = model(first, kind, n, ts);
    [H, h] = model(second, kind, n, ts);
    [E, e] = model(second, kind, 1, ts);
    label = sprintf('pair %d, %s and %s, %s, %dx%d, sample time %g', j, first, second, kind, n, n, ts);
    I = eye(n);
    % Never zero, for which K * G would say nothing
    K = round(10 * rand(n)) / 4 - 1.1;
    % Each class gets the powers 2, 3 and 4, but the last one of a 2x2 tf has polynomials of degree 66,
    % whose rounded coefficients change the value by up to 6e-7 (computed in exact arithmetic)
    power = mod(floor((j - 1) / 3), 3) + 2;
    if n == 2 && strcmp(first, 'tf'), power = min(power, 3); end
    row = ceil(n * rand);
    col = ceil(n * rand);
    % Each result once, and its values at every point below
    sums = made({@() G + H, @() G - H, @() parallel(G, H), @() G + K, @() K - G});
    products = made({@() G * H, @() H * G, @() series(G, H), @() K * G, @() G ^ power});
    quotients = made({@() G / H, @() G \ H});
    loops = made({@() feedback(G, H), @() feedback(G, H, 1), @() feedback(G, I)});
    inverses = made({@() inv(G), @() inv(G) * G, @() inv(inv(G)), @() G ^ -1});
    transposes = made({@() G.', @() G'});
    parts = made({@() G(row, col), @() G(row, :), @() G(:, col), @() G(n:-1:1, :)});
    assigned = made({@() assign(G, row, col, E)});
    joined = made({@() append(G, H), @() blkdiag(G, H)});
    ok = true(1, numel(names));
    loop = 4 + 6 * (n > 1);
    % Points five times as far as the farthest pole, where the polynomials keep their digits
    for s = 5 * max(abs([g.poles, h.poles, e.poles])) * exp(1i * [0.4 1.3 2.5])
        a = value(g, s);
        b = value(h, s);
        c = value(e, s);
        % The size of each result's error is that of the terms it is made from. An inverse is that of
        % a matrix a + d with d of the size of eps * norm(a), which changes inv(a) by inv(a) * d * inv(a),
        % so cond(a) appears once, in inv(a) * a and in the inverse of the inverse too
        na = norm(a);
        nb = norm(b);
        nk = norm(K);
        ok(1) = ok(1) && near(sums, {a + b, a - b, a + b, a + K, K - a}, ...
            [na + nb, na + nb, na + nb, na + nk, na + nk], s, ts);
        ok(2) = ok(2) && near(products, {a * b, b * a, b * a, K * a, a ^ power}, ...
            [na * nb, na * nb, na * nb, nk * na, na ^ power], s, ts);
        ok(3) = ok(3) && near(quotients, {a / b, a \ b}, ...
            [na * norm(inv(b)) + norm(a / b) * cond(b), nb * norm(inv(a)) + norm(a \ b) * cond(a)], s, ts);
        ok(loop) = ok(loop) && near(loops, {(I + a * b) \ a, (I - a * b) \ a, (I + a) \ a}, ...
            [loop_size(a, b), loop_size(a, -b), loop_size(a, I)], s, ts);
        ok(5) = ok(5) && near(inverses, {inv(a), I, a, inv(a)}, ...
            [norm(inv(a)) * cond(a), cond(a), na * cond(a), norm(inv(a)) * cond(a)], s, ts);
        % The conjugate transpose is the model at the mirrored point
        if ts == 0, mirrored = -conj(s); else, mirrored = 1 / conj(s); end
        t = value(g, mirrored);
        ok(6) = ok(6) && near(transposes, {a.', t'}, [na, norm(t)], s, ts);
        d = [a, zeros(n); zeros(n), b];
        ok(7) = ok(7) && near(joined, {d, d}, [na + nb, na + nb], s, ts);
        ok(8) = ok(8) && near(parts, ...
            {a(row, col), a(row, :), a(:, col), a(n:-1:1, :)}, na * ones(1, 4), s, ts);
        v = a;
        v(row, col) = c;
        ok(9) = ok(9) && near(assigned, {v}, na + abs(c), s, ts);
    end
    for i = find(~ok), fprintf('WRONG %s: %s\n', names{i}, label); end
    counted = true(1, numel(names));
    counted(14 - loop) = false;
    right = right + (ok & counted);
    count = count + counted;
end
for i = 1:numel(names), fprintf('%s: %d of %d\n', names{i}, right(i), count(i)); end
clear

% A stable model of n inputs and n outputs, and the numbers it is made from
function [G, d] = model(class, kind, n, ts)
d.a = [];
d.poles = [];
if strcmp(class, 'ss')
    order = ceil(4 * rand);
    p = roots_of(kind, order, ts);
    d.a = zeros(order);
    i = 1;
    while i <= order
        if imag(p(i)) ~= 0
            d.a(i:i+1, i:i+1) = [real(p(i)), imag(p(i)); -imag(p(i)), real(p(i))];
            i = i + 2;
        else
            d.a(i, i) = p(i);
            i = i + 1;
        end
    end
    % The states mixed by a rotation, which keeps the size of the numbers
    [q, ~] = qr(rand(order) - 0.5);
    d.a = q * d.a * q';
    d.b = 4 * rand(order, n) - 2;
    d.c = 4 * rand(n, order) - 2;
    % Half of the models have no direct term, unless the states are too few for an inverse
    d.d = (order < n || rand < 0.5) * (4 * rand(n) - 2);
    d.poles = p;
    G = ss(d.a, d.b, d.c, d.d, ts);
    return
end
d.z = cell(n);
d.p = cell(n);
d.k = zeros(n);
num = cell(n);
den = cell(n);
for i = 1:n^2
    order = ceil(3 * rand);
    d.p{i} = roots_of(kind, order, ts);
    m = floor((order + 1) * rand);
    z = roots_of('separate', m, 0) - 0.35;
    if ts > 0, z = exp(ts * z); end
    d.z{i} = z;
    d.k(i) = (0.5 + 4 * rand) * sign(rand - 0.3);
    num{i} = d.k(i) * poly(d.z{i});
    den{i} = real(poly(d.p{i}));
    d.poles = [d.poles, d.p{i}];
end
if strcmp(class, 'tf')
    G = tf(num, den, ts);
else
    G = zpk(d.z, d.p, d.k, ts);
end
end

% n poles or zeros, of a continuous model or of its samples
function p = roots_of(kind, n, ts)
p = -(1:n) - 0.6 * rand(1, n);
if strcmp(kind, 'integrator') && n > 0, p(1) = 0; end
if strcmp(kind, 'pairs')
    for i = 1:2:n-1
        w = i + rand;
        p(i:i+1) = [-0.3 + 1i, -0.3 - 1i] * w;
    end
end
if ts > 0, p = exp(ts * p); end
end

% The value at s of the model made from the numbers d
function v = value(d, s)
if ~isempty(d.a)
    v = d.d + d.c * ((s * eye(size(d.a, 1)) - d.a) \ d.b);
    return
end
v = zeros(size(d.k));
for i = 1:numel(v)
    v(i) = d.k(i) * prod(s - d.z{i}) / prod(s - d.p{i});
end
end

% The model G with the model E in one channel
function G = assign(G, row, col, E)
G(row, col) = E;
end

% The result of each operation, empty for one that gives an error
function r = made(operations)
r = cell(size(operations));
for i = 1:numel(r)
    try
        r{i} = operations{i}();
    catch
        r{i} = [];
    end
end
end

% How much an error of the values a and b may grow in (I + a b)^-1 a
function r = loop_size(a, b)
s = norm(inv(eye(size(a)) + a * b));
r = s * norm(a) * (1 + s * (1 + norm(a) * norm(b)));
end

% Whether the models have this sample time and these values at s, each within the rounding error of
% its size. With s five times as far as the roots, the terms of a polynomial of degree N add up to at
% most ((1 + 1/5) / (1 - 1/5))^N times its value. The largest degree here, of the G^3 of a 2x2 tf, is
% 30, and 1.5^30 * 2.2e-16 = 4e-11
function ok = near(models, values, sizes, s, ts)
ok = true;
for i = 1:numel(models)
    if isempty(models{i}), ok = false; return, end
    v = evalfr(models{i}, s);
    ok = ok && models{i}.Ts == ts && isequal(size(v), size(values{i})) && ...
        all(abs(v(:) - values{i}(:)) <= 5e-11 * sizes(i));
end
end
