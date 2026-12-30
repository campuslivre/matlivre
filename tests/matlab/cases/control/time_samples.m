% How many samples step and impulse choose, and how far apart they are
lag = @(r) tf(r, [1 r]); all = {};
for r = [1.5 3 10 30 100], all(end+1, :) = {sprintf('lags at 1 and %g', r), lag(1) * lag(r)}; end
for n = 2:5, all(end+1, :) = {sprintf('%d equal lags', n), zpk([], -ones(1, n), 1)}; end
for z = [.9 .7 .5 .3 .1 .03 .01], all(end+1, :) = {sprintf('damping %g', z), tf(1, [1 2*z 1])}; end
for b = [-.5 -.2 .05 .1 .2 .5], all(end+1, :) = {sprintf('parts 1 and %g', b), lag(1) + b * lag(3)}; end
for b = [.2 .1 .05 .03 .01], all(end+1, :) = {sprintf('slow tail of %g', b), (1 - b) * lag(1) + b * lag(.05)}; end
for r = [1e6 1e9 1e10 1e11], all(end+1, :) = {sprintf('poles 1 and %g', 1 / r), zpk([], [-1 -1/r], 1/r)}; end
all(end+1, :) = {'one zero of seven poles', zpk(-6, [-8+16i -8-16i -2+11i -2-11i -8+5i -8-5i -21], 1)};
all(end+1, :) = {'states', ss([-1 2; 0 -3], [0; 1], [1 0], 0)};
all(end+1, :) = {'states as tf', tf(2, [1 4 3])};
all(end+1, :) = {'two channels', [lag(1) lag(10)]};
for p = [.5 .9 .99], all(end+1, :) = {sprintf('discrete pole %g', p), tf(1 - p, [1 -p], 1)}; end
for r = [.9 .98], all(end+1, :) = {sprintf('discrete pair %g', r), zpk([], r * exp([.3i -.3i]), 1, 1)}; end
all(end+1, :) = {'discrete slow tail', tf(.95 * .2, [1 -.8], 1) + tf(.05 * .005, [1 -.995], 1)};
for k = 1:size(all, 1)
    [~, t] = step(all{k, 2}); [~, u] = impulse(all{k, 2});
    fprintf('%s: step %d of %.5g, impulse %d of %.5g\n', all{k, 1}, numel(t), t(2), numel(u), u(2));
end
clear lag all r n z b p k t u
