% Assignments to parts of models: end, names of channels, units of time, set, names that are lost
fail = @(label, e) fprintf('%s: %s | %s\n', label, e.identifier, e.message);
% end
G = tf([1 2], [1 3]); G.num{1}(end+1) = 5; disp(G.num{1})
G = tf([1 2], [1 3]); G.Numerator{1}(end+1) = 5; disp(G.num{1})
G = zpk([], [-1 -2], 1); G.p{1}(end+1) = -3; disp(G.P{1})
G = tf(1, [1 3]); G.UserData = [1 2 3]; G.UserData(end+1) = 4; disp(G.UserData)
try, G = tf(1, [1 3]); G.Notes = {'first note'}; G.Notes{end+1} = 'second'; disp(G.Notes), catch e, fail('Notes{end+1}', e); end
try, G = tf([1 2], [1 3]); G.num{end} = [9 9]; disp(G.num{1}), catch e, fail('num{end}', e); end
try, G = ss([1 2; 3 4], [1; 1], [1 0], 0); G.a(end, end) = 100; disp(G.A), catch e, fail('a(end,end)', e); end
try, G = tf(1, [1 3]); G.InputName{end} = 'z'; disp(G.InputName), catch e, fail('InputName{end}', e); end
% Names as subscripts
M = tf({1 2; 3 4}, [1 1]); M.OutputName = {'y1', 'y2'};
try, G = M; G('y1', 1) = 5; disp(size(G)), disp(G.num(:, 1)), catch e, fail('G(''y1'',1) = 5', e); end
try, G = M; G("y1", 1) = 5; disp(size(G)), catch e, fail('G("y1",1) = 5', e); end
try, G = M; G('no', 1) = 5; disp(size(G)), catch e, fail('G(''no'',1) = 5', e); end
try, G = M; G('y1', :) = []; disp(size(G)), disp(G.OutputName), catch e, fail('G(''y1'',:) = []', e); end
try, G = M; G('y1', 1).num = 5; disp(G.num(:, 1)), catch e, fail('G(''y1'',1).num = 5', e); end
try, G = M({'y1', 'y2'}, 1); disp(size(G)), catch e, fail('G({''y1'',''y2''},1)', e); end
try, G = M(["y2", "y1"], 1); disp(size(G)), disp(G.OutputName), catch e, fail('G(["y2","y1"],1)', e); end
% Units of time
g = tf(1, [1 1], 'TimeUnit', 'minutes');
try, G = tf({1 2; 3 4}, [1 1]); G(1, 1) = g; disp(G.TimeUnit), catch e, fail('G(1,1) = g', e); end
try, G = tf(ones(2)); G(1, 1) = g; disp(G.TimeUnit), catch e, fail('static(1,1) = g', e); end
K = tf([1 2; 3 4]);
src = {'K*g', 'g*K', 'K/g', '[1 2;3 4]*g', 'g+K', '[K K*g]'};
for k = 1:numel(src)
    try, G = eval(src{k}); fprintf('%s -> %s\n', src{k}, G.TimeUnit); catch e, fail(src{k}, e); end
end
% set
G = tf(1, [1 1]); s.G = tf(5, [1 5]);
try, set(G, 'Ts', undefinedvar), catch e, fail('set with an error', e); end
try, set(s.G, 'Ts', 0.5), catch e, fail('set of a field', e); end
disp(G.num{1}), disp(G.Ts), disp(s.G.Ts)
a = 3; H = tf(1, [1 2]);
try, set(G, 'UserData', set(H, 'Ts', 2)); disp(class(G.UserData)), catch e, fail('set in set', e); end
try, set(G, 'UserData', table(a)); disp(class(G.UserData)), catch e, fail('table in set', e); end
% Properties of a part
try, G = tf({1 2}, [1 1]); G(1, 2).InputName = 'x'; disp(G.InputName'), catch e, fail('G(1,2).InputName', e); end
try, G = tf({1 2}, [1 1]); G(1, 2).InputUnit = 'V'; disp(G.InputUnit'), catch e, fail('G(1,2).InputUnit', e); end
try, G = tf(1, [1 1]); G(1, 1).TimeUnit = 'hours'; disp(G.TimeUnit), catch e, fail('G(1,1).TimeUnit', e); end
try, G = ss(-1, 1, 1, 0); G(1, 1).StateName = 'q'; disp(G.StateName), catch e, fail('G(1,1).StateName', e); end
try, G = tf(1, [1 1]); G(1, 1).UserData = 5; disp(G.UserData), catch e, fail('G(1,1).UserData', e); end
try, G = tf({1 2}, [1 1]); G(1, 2) = tf(1, [1 1], 'InputName', 'x'); disp(G.InputName'), catch e, fail('G(1,2) = named', e); end
% Names of states that are replaced
G = append(ss(-1, 1, 1, 0), ss(-2, 1, 1, 0)); G.StateName = {'p', 'v'};
G(1, 1) = ss(-5, 1, 1, 0);
disp(diag(G.A)'), disp(G.StateName')
G = ss([0 1; -2 -3], [0; 1], [1 0], 0, 'StateName', {'pos', 'vel'});
G(1, 1) = ss([-5 1; 0 -6], [0; 1], [1 0], 0, 'StateName', {'T1', 'T2'});
disp(G.A), disp(G.StateName')
% Warnings of functions
A = tf(1, [1 1], 'OutputName', 'ya'); B = tf(1, [1 2], 'OutputName', 'yb');
C = horzcat(A, B); disp('after horzcat')
C = [A B]; disp('after [A B]')
G = tf({1 2; 3 4}, [1 1]); C = setfield(G, 'InputName', {'a', 'a'}); disp('after setfield')
D = tf(1); disp('after tf')
% DisplayFormat with z^-1
try
    G = zpk({1 2}, {0.5 0.3}, [1 2], 0.1, 'DisplayFormat', 'frequency') * zpk(0.2, 0.1, 1, 0.1, 'Variable', 'z^-1');
    disp({G.Variable G.DisplayFormat})
    G.Name = 'x'; disp(G.Name)
catch e, fail('DisplayFormat with z^-1', e); end
% Reading by functions
G = tf(1, [1 1]);
try, C = setfield(G, 'num', [7 8]); disp(C.num{1}), catch e, fail('setfield', e); end
try, C = getfield(G, 'num'); disp(C{1}), catch e, fail('getfield', e); end
fprintf('exist: %d %d %d %d %d\n', exist('tf') > 0, exist('stepinfo') > 0, exist('bode') > 0, exist('feedback') > 0, exist('damp') > 0);
% feedback of models with several channels
M = tf({1, 0; 0, 1}, [1 1]);
try, G = feedback(M, eye(2)), catch e, fail('feedback of a tf', e); end
try, G = feedback(M, tf(1), 1, 1), catch e, fail('feedback of a channel', e); end
% Display of roots under a very large one, and of roots that are not finite
G = zpk([], -1, .1) + zpk([], -2, .2) - zpk([], -3, .3)
G = zpk([], [-1 -1e17], 1e17)
try, G = zpk(tf([1 NaN], [1 1])), catch e, fail('NaN in zpk', e); end
try, G = zpk(tf([1 Inf], [1 1])), catch e, fail('Inf in zpk', e); end
clear fail G M g K src k s a H A B C D e
