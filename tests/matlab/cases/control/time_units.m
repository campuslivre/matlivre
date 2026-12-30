% Responses of models whose unit of time is not the second, and of models whose units differ
S = tf(1, [1 1]); M = tf(1, [1 1], 'TimeUnit', 'minutes'); K = tf(3); u = ones(1, 9);
A = ss(-1, 1, 1, 0); B = ss(-1, 1, 1, 0, 'TimeUnit', 'minutes');
calls = {@() step(S, M, 9), @() step(M, K, 9), @() step(K, M, 9), @() impulse(S, M, 0:9), @() initial(A, B, 1, 9)
    @() lsim(S, M, u, 0:8), @() bode(S, M, 1:9), @() bode(S, M, {1, 9}), @() bode(M, K, 1:9), @() nyquist(S, M, 1:9)};
for k = 1:numel(calls)
    try, calls{k}(); disp('no error'), catch e, fprintf('%s | %s\n', e.identifier, e.message); end
end
close all
fprintf('bandwidth in minutes: %.4g\n', bandwidth(M));
q = stepinfo(M); fprintf('stepinfo in minutes: %.4f %.4f\n', q.RiseTime, q.SettlingTime);
[y, t] = step(M); fprintf('step in minutes: %d samples to %.5g\n', numel(t), t(end));
[y, t] = step(M, 0:.5:2); fprintf('step in minutes at given times: %s\n', mat2str(y', 4));
clear S M K A B u calls k e q y t
