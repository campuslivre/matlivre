% margin, bandwidth and bode where the crossings are hard to find: discrete models near the Nyquist
% frequency or far below it, rounding at z = 1, multiple poles on the boundary
warning('off', 'Control:analysis:MarginUnstable');
show = @(label, v) fprintf('%s: %s\n', label, mat2str(v, 5));
fail = @(label, e) fprintf('%s: %s | %s\n', label, e.identifier, e.message);
for K = [0.9 1.1 1.5 1.9]
    [g, p, wg, wp] = margin(tf(K, [1 -.99], 1)); show(sprintf('%g/(z-0.99)', K), [g p wg wp]);
end
[g, p, wg, wp] = margin(tf(1, conv([1 -.995], [1 -.99]), 1)); show('two lags', [g p wg wp]);
[g, p, wg, wp] = margin(tf(.1, [1 -.9999], 1)); show('0.1/(z-0.9999)', [g p wg wp]);
G = tf(.01, [1 -.99], 1);
show('bandwidth at -39, -41 and -45 dB', [bandwidth(G, -39) bandwidth(G, -41) bandwidth(G, -45)]);
for K = [1 0.1 0.05 0.01]
    [g, p, wg, wp] = margin(tf(K * 1e-6, [1 -1], 1e-6)); show(sprintf('integrator of gain %g at 1 MHz', K), [g p wg wp]);
end
% The same plant in the three classes
G = tf([4.9209904949609751e-05 -4.9892611432511558e-05 -4.7649262961968475e-05 4.8332066986622735e-05], [1 -3.9512294245007142 5.8536882735021418 -3.8536882735021418 0.95122942450071402], 1e-3);
[g, p, wg, wp] = margin(G); show('three integrators, tf', [g p wg wp]);
[g, p, wg, wp] = margin(zpk(G)); show('three integrators, zpk', [g p wg wp]);
[g, p, wg, wp] = margin(ss(G)); show('three integrators, ss', [g p wg wp]);
G = tf([5560706.0238107853 -31382889.889841612 73586631.196642295 -91731540.036500618 64093146.587936975 -23787984.542041779 3661930.6600615168], [1 -4.8247022528007477 9.5465789530866179 -9.858058889501331 5.5540859962420255 -1.5957582892938005 0.17792556489828884], 1);
[g, p, wg, wp] = margin(G); show('sixth order, tf', [g p wg wp]);
[g, p, wg, wp] = margin(zpk(G)); show('sixth order, zpk', [g p wg wp]);
% The denominator is not exactly zero at z = 1
G = tf([1 0 0], conv([1 -1], [1 -.3]), .1);
Z = zpk([0 0], [1 .3], 1, .1);
show('integrator with rounding, dcgain of tf and zpk', [dcgain(G) dcgain(Z)]);
[g, p, wg, wp] = margin(G * .05); show('integrator with rounding, margin of tf', [g p wg wp]);
[g, p, wg, wp] = margin(Z * .05); show('integrator with rounding, margin of zpk', [g p wg wp]);
show('integrator with rounding, bandwidth of tf', bandwidth(G));
show('integrator with rounding, bandwidth of zpk', bandwidth(Z));
% Phase with triple poles on the boundary
w = [.01 .1 1 3];
[m, f] = bode(tf(1, [1 -3 3 -1], 1), w); show('triple integrator, phase of tf', f(:)');
[m, f] = bode(zpk([], [1 1 1], 1, 1), w); show('triple integrator, phase of zpk', f(:)');
w = [.5 2 5];
[m, f] = bode(tf(1, conv([1 0 1], conv([1 0 1], [1 0 1]))), w); show('triple resonance, phase of tf', f(:)');
[m, f] = bode(zpk([], [1i -1i 1i -1i 1i -1i], 1), w); show('triple resonance, phase of zpk', f(:)');
% High orders and high frequencies
H = tf(1, poly(-(1:20)));
[r, i, w] = nyquist(H); fprintf('nyquist of order 20: %d NaN\n', sum(isnan(r(:))));
[m, f] = bode(tf(poly(-(1:20)), poly(-(2:21))), [1e10 1e16]); show('bode of order 20 at 1e10 and 1e16', m(:)');
try
    [m, f] = bode(tf([1 2], [1 -.5], .1), [1 Inf]); show('bode of a discrete model at Inf', m(:)');
catch e, fail('bode of a discrete model at Inf', e); end
% Samples that start or end at 0 dB
[g, p, wg, wp] = margin([1 .5], [-90 -120], [1 2]); show('samples from 0 dB', [g p wg wp]);
[g, p, wg, wp] = margin([.5 1], [-90 -120], [1 2]); show('samples to 0 dB', [g p wg wp]);
[g, p, wg, wp] = margin([2 1 .5], [-80 -90 -120], [1 2 3]); show('samples through 0 dB', [g p wg wp]);
% NaN among poles
show('esort', esort([1 NaN 2]));
show('dsort', dsort([1 NaN 2]));
clear show fail K g p wg wp G Z w m f H r i e
