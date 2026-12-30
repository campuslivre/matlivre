% Time responses of high-order discrete zpk filters, slow tails, very light damping, very different
% speeds, and plots of models with other time units
show = @(label, v) fprintf('%s: %s\n', label, mat2str(v, 5));
fail = @(label, e) fprintf('%s: %s | %s\n', label, e.identifier, e.message);
% Butterworth filters from their formula (order n, cutoff c)
for c = [4 .05; 6 .005; 8 .005]'
    n = c(1);
    s = 2 * tan(pi * c(2) / 2) * exp(1i * pi * (2 * (1:n/2) + n - 1) / (2 * n));
    p = (2 + s) ./ (2 - s);
    p = reshape([p; conj(p)], 1, []);
    Z = zpk(-ones(1, n), p, real(prod(1 - p)) / 2^n, 1);
    y = step(Z, 0:5000);
    x = step(ss(Z), 0:5000);
    fprintf('butterworth %d %g, step at 1000 and 5000: zpk %.5f %.5f, ss %.5f %.5f\n', n, c(2), y(1001), y(5001), x(1001), x(5001));
    y = lsim(Z, ones(5001, 1), 0:5000);
    fprintf('butterworth %d %g, lsim at 5000: %.5f\n', n, c(2), y(5001));
    q = stepinfo(Z); fprintf('butterworth %d %g, stepinfo of zpk: settling %g, overshoot %.4f\n', n, c(2), q.SettlingTime, q.Overshoot);
    q = stepinfo(ss(Z)); fprintf('butterworth %d %g, stepinfo of ss: settling %g, overshoot %.4f\n', n, c(2), q.SettlingTime, q.Overshoot);
end
% A slow tail
T = feedback(tf([20 2], [1 0]) * tf(1, [1 1]), 1);
q = stepinfo(T); show('slow tail, settling and peak', [q.SettlingTime q.Peak]);
[y, t] = step(T); show('slow tail, end of step', [numel(t) t(end) y(end)]);
for K = [.9 .95 .96 .97 .99]
    q = stepinfo(tf(K, [1 1]) + tf((1 - K) * .05, [1 .05])); show(sprintf('tail of %g, rise and settling', 1 - K), [q.RiseTime q.SettlingTime]);
end
for h = [1e-3 5e-4 1e-4]
    q = stepinfo(tf(1, [1 1]), 'SettlingTimeThreshold', h); show(sprintf('threshold %g', h), q.SettlingTime);
end
% Very light damping
for z = [1e-3 1e-4]
    G = tf(1, [1 2*z 1]);
    [y, t] = step(G);
    q = stepinfo(G);
    fprintf('damping %g: step of %.4g, rise %.4g, peak time %.4g\n', z, t(2), q.RiseTime, q.PeakTime);
end
% Poles ten decades apart
q = stepinfo(zpk([], [-0.1 -1e8], 1e7)); show('poles -0.1 and -1e8, rise', q.RiseTime);
q = stepinfo(zpk([], [-0.1 -1e10], 1e9)); show('poles -0.1 and -1e10, rise', q.RiseTime);
% A range of times
G = tf(1, [1 1]);
[y, t] = step(G, [1 3]); show('step from 1 to 3', [numel(t) t(1) t(end)]);
[y, t] = step(G, [10 10.5]); show('step from 10 to 10.5', [numel(t) t(1) t(end)]);
[y, t] = step(G, [1 1.001]); show('step from 1 to 1.001', [numel(t) t(1) t(end)]);
% A slow discrete model
[y, t] = step(tf(3e-6, [1 -(1 - 3e-6)], 1)); show('slow discrete model', [numel(t) t(end)]);
clear show fail c n s p Z y x q T t K h z G k
