% step, impulse, lsim, initial and stepinfo: automatic times, sizes and values
G = tf([1 5], [1 2 10]); F = tf(1, [1 1]); D = tf([0.06 0.05], [1 -1.56 0.67], 0.05); S = ss([-1 2; 0 -3], [0; 1], [1 0], 0);
names = {'G', 'F', 'D', 'S', 'tf(1,[1 0])', 'tf(1,[1 -1])', 'tf(3)', 'tf(1,[1 0.02 1])', 'zpk([],[-1 -100],100)', 'tf(1,[1 1001 1000])'};
for j = 1:numel(names)
    H = eval(names{j});
    [y, t] = step(H);
    fprintf('step %s: n=%d tend=%.6g dt=%.6g yend=%.6g size=%s\n', names{j}, numel(t), t(end), t(2)-t(1), y(end), mat2str(size(y)));
    [y, t] = impulse(H);
    fprintf('impulse %s: n=%d tend=%.6g dt=%.6g y1=%.6g yend=%.6g\n', names{j}, numel(t), t(end), t(2)-t(1), y(1), y(end));
end
[y, t] = step(G, 2);
n2 = numel(t)
ys = round(step(G, 0:0.5:2), 6, 'significant')
yi = round(impulse(G, 0:0.5:2), 6, 'significant')
yl = round(lsim(G, sin(0:0.1:0.5), 0:0.1:0.5), 6, 'significant')
yd = round(step(D, 0:0.05:0.3), 6, 'significant')
id = round(impulse(D, 0:0.05:0.3), 6, 'significant')
[yx, tx, x] = initial(S, [1; 2], 0:0.5:1);
yx = round(yx, 6, 'significant')
x = round(x, 6, 'significant')
i1 = stepinfo(G)
i2 = stepinfo(D)
i3 = stepinfo(tf(1, [1 -1]))
i4 = stepinfo(G, 'SettlingTimeThreshold', 0.05, 'RiseTimeLimits', [0.05 0.95])
sm = size(step(tf({1 2; 3 4}, [1 1]), 0:0.1:1))
clear G F D S H names j y t i1 i2 i3 i4
