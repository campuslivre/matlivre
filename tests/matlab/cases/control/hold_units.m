% Plots added with `hold on` to the plot of a model with another unit of time
S = tf(1, [1 1]); M = tf(1, [1 1], 'TimeUnit', 'minutes'); A = ss(-1, 1, 1, 0); B = ss(-1, 1, 1, 0, 'TimeUnit', 'minutes'); w = logspace(-4, 2, 601);
rise = @(l) l.XData(find(l.YData >= .632, 1)); fall = @(l) l.XData(find(l.YData <= .368 * l.YData(1), 1)); corner = @(l) l.XData(find(l.YData <= -3.02, 1)); height = @(l) l.YData(1);
all = {
    'step in seconds, then minutes', @() step(S, 0:.01:9), @() step(M, 0:.01:9), rise
    'step in minutes, then seconds', @() step(M, 0:.01:9), @() step(S, 0:.01:9), rise
    'impulse in seconds, then minutes', @() impulse(S, 0:.01:9), @() impulse(M, 0:.01:9), fall
    'impulse in seconds, then minutes, height', @() impulse(S, 0:.01:9), @() impulse(M, 0:.01:9), height
    'initial in minutes, then seconds', @() initial(B, 1, 0:.01:9), @() initial(A, 1, 0:.01:9), fall
    'lsim in seconds, then minutes', @() lsim(S, ones(1, 901), 0:.01:9), @() lsim(M, ones(1, 901), 0:.01:9), rise
    'bode in seconds, then minutes', @() bode(S, w), @() bode(M, w), corner
    };
for k = 1:size(all, 1)
    try
        figure('Visible', 'off'); all{k, 2}(); hold on; all{k, 3}(); drawnow
        l = findall(gcf, 'Type', 'line'); v = [];
        for j = 1:numel(l)
            if numel(l(j).XData) > 20 && ~any(isnan(l(j).YData)), v = [v all{k, 4}(l(j))]; end
        end
        fprintf('%s: %s\n', all{k, 1}, mat2str(sort(v), 3));
    catch e, fprintf('%s: %s | %s\n', all{k, 1}, e.identifier, e.message); end
    close all
end
clear -regexp ^(?!dt__)
