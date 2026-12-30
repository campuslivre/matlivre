% bode, nyquist, bandwidth and margin: automatic frequencies, sizes and values
names = {'tf(1,[1 1])', 'tf([1 5],[1 2 10])', 'tf(1,[1 0.02 1])', 'tf([0.06 0.05],[1 -1.56 0.67],0.05)', 'tf(1,[1 2 1 0])', 'ss([-1 2;0 -3],[0;1],[1 0],0)', 'tf(3)'};
for j = 1:numel(names)
    H = eval(names{j});
    [m, p, w] = bode(H);
    fprintf('bode %s: n=%d w=[%.6g %.6g] size=%s p1=%.6g pend=%.6g\n', names{j}, numel(w), w(1), w(end), mat2str(size(m)), p(1), p(end));
    [re, im, w] = nyquist(H);
    fprintf('nyquist %s: n=%d w=[%.6g %.6g]\n', names{j}, numel(w), w(1), w(end));
end
[m, p] = bode(tf(1, [1 2 1 0]), [0.1 1 10]);
m = round(squeeze(m), 6, 'significant')
p = round(squeeze(p), 6, 'significant')
[m, p] = bode(tf(-1, [1 1]), [0.1 1 10]);
pn = round(squeeze(p), 6, 'significant')
bw = round([bandwidth(tf(1, [1 1])) bandwidth(tf(1, [1 1]), -6) bandwidth(tf([1 0], [1 1])) bandwidth(tf(1, [1 0]))], 6, 'significant')
[gm, pm, wg, wp] = margin(tf(1, [1 2 1 0]));
m1 = round([gm pm wg wp], 6, 'significant')
[gm, pm, wg, wp] = margin(tf(0.5, [1 1]));
m2 = [gm pm wg wp]
[gm, pm, wg, wp] = margin(tf([0.04798 0.0464], [1 -1.81 0.9048], 0.1));
m3 = round([gm pm wg wp], 6, 'significant')
[gm, pm, wg, wp] = margin(tf(10, [1 2 1 0]));
m4 = round([gm pm wg wp], 6, 'significant')
clear names j H m w re im gm pm wg wp
