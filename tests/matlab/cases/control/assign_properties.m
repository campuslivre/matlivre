% `end` in the properties of models, units of time, `set`, and models read and changed by functions
setup = ['G = tf([1 2], [1 3]); M = tf({[1 2] 2; 3 4}, [1 1]); M.u = {''p'', ''q''}; Z = zpk([-1 -2], [-3 -4 -5], 2); S = ss([1 2; 3 4], [1; 1], [1 0], 0); s = struct(''G'', G); c = {G, M}; ' ...
    'g = tf(1, [1 1], ''TimeUnit'', ''minutes''); h = tf(1, [1 1], ''TimeUnit'', ''hours''); K = tf([1 2; 3 4]); L = tf(5); L.TimeUnit = ''hours''; R = M; ' ...
    'F = zpk(.5, .3, 2, .1, ''DisplayFormat'', ''frequency''); V = zpk(.2, .1, 1, .1, ''Variable'', ''z^-1''); F2 = [F F];'];
% The expression after the assignment is shown.
src = {'G.num{1}(end) = 9', 'G.num{1}'; 'G.num{end}(end+1) = 9', 'G.num{1}'; 'M.num{end,1}(end) = 9', 'M.num{2,1}'; 'M.num{end}(1) = 9', 'M.num{2,2}'; 'M(1,end).num{1}(end) = 9', 'M.num{1,2}'; 'M(end,1).num{1}(end) = 9', 'M.num{2,1}'; ...
    'M.InputName{end} = ''w''', 'M.InputName'; 'M.u{end} = ''w''', 'M.InputName'; 'M.InputName(end) = {''w''}', 'M.InputName'; 'M.InputName{end+1} = ''w''', 'M.InputName'; 'M(end+1,1) = 5', 'size(M)'; 'M(end,end) = 5', 'M.num{2,2}'; 'M(:,end) = []', 'M.InputName'; ...
    'Z.z{1}(end) = []', 'Z.Z{1}'; 'Z.p{1}(end+1) = -6', 'Z.P{1}'; 'Z.k(end) = 7', 'Z.K'; 'S.a(end) = 7', 'S.A'; 'S.a(end,1) = 7', 'S.A'; 'S.a(end+1,:) = [1 1]', 'S.A'; 'S.b(end) = 7', 'S.B'; 'S.StateName{end} = ''v''', 'S.StateName'; ...
    's.G.num{1}(end+1) = 9', 's.G.num{1}'; 'c{1}.num{1}(end) = 9', 'c{1}.num{1}'; 'c{end}(1,end).num{1}(end) = 9', 'c{2}.num{1,2}'; 'G.InputGroup.a(end+1) = 1', 'G.InputGroup'; 'G.UserData.x(end+1) = 4', 'G.UserData.x'; 'G.UserData{end+1} = 4', 'size(G.UserData)'; 'G.num{2}(end+1) = 9', 'size(G)'; ...
    '[M.InputName{1:2}] = deal(''a'', ''b'')', 'M.InputName'; '[M.InputName{:}] = deal(''a'')', 'M.InputName'; '[G.num{1}, x] = deal([5 6], 1)', 'G.num{1}'; ...
    'M(1,1) = g', 'M.TimeUnit'; 'K(1,1) = g', 'K.TimeUnit'; 'K(1,1) = L', 'K.TimeUnit'; 'g(2,2) = K(1,1)', 'g.TimeUnit'; 'g(2,2) = L', 'g.TimeUnit'; 'g(1,1) = G', 'g.TimeUnit'; 'g(2,2) = h', 'g.TimeUnit'; 'g(1,1) = 5', 'g.TimeUnit'; 'K(1,1).TimeUnit = ''hours''', 'K.TimeUnit'; 'M(1,1) = tf(1,[1 1],.1,''TimeUnit'',''hours'')', 'M.TimeUnit'; 'N(2,2) = g', 'N.TimeUnit'; ...
    'x = K*g', 'x.TimeUnit'; 'x = K.*g', 'x.TimeUnit'; 'x = g\K', 'x.TimeUnit'; 'x = L*g', 'x.TimeUnit'; 'x = L*K', 'x.TimeUnit'; 'x = K*L', 'x.TimeUnit'; 'x = L*[1 2;3 4]', 'x.TimeUnit'; 'x = [K; 1 2]*g', 'x.TimeUnit'; 'x = [K K*g]', 'x.TimeUnit'; 'x = [K; K*g]', 'x.TimeUnit'; 'x = append(K,g)', 'x.TimeUnit'; 'x = [L K]', 'x.TimeUnit'; 'x = K*g*h', 'x.TimeUnit'; 'x = ss(K)*g', 'x.TimeUnit'; 'x = zpk(K)*g', 'x.TimeUnit'; ...
    'set(G,''Ts'',nowhere)', 'G.Ts'; 'set(s.G,''Ts'',.5)', 's.G.Ts'; 'set(c{1},''Ts'',.5)', 'c{1}.Ts'; 'set(M(1,1),''Ts'',.5)', 'M.Ts'; 'set(tf(1),''Ts'',.5)', 'G.Ts'; 'set(G,''Ts'',.5)', 'G.Ts'; 'set(G,''UserData'',set(Z,''Ts'',2))', 'class(G.UserData)'; 'set(G,''UserData'',table(1))', 'class(G.UserData)'; 'x = set(s.G,''Ts'',.5)', 'x.Ts'; 'set(G,''num'',{[7 8]},''UserData'',get(Z,''K''))', 'G.num{1}'; ...
    'x = F*V', 'x.DisplayFormat'; 'x = V*F', 'x.DisplayFormat'; 'x = F2*V', 'x.DisplayFormat'; 'x = V*F2', 'x.DisplayFormat'; 'x = F+V', 'x.DisplayFormat'; 'x = F2+V', 'x.DisplayFormat'; 'x = [F V]', 'x.DisplayFormat'; 'x = append(F,V)', 'x.DisplayFormat'; 'x = feedback(F,V)', 'x.DisplayFormat'; 'x = F/V', 'x.DisplayFormat'; 'F2(1,1) = V', 'F2.DisplayFormat'; 'x = 2*F2', 'x.DisplayFormat'; ...
    'x = getfield(G,''num'')', 'x'; 'x = getfield(G,''num'',{1})', 'x'; 'x = getfield(M,{1,2},''num'')', 'x'; 'x = getfield(G,''n'')', 'x'; 'x = getfield(G,''foo'')', 'x'; 'x = getfield(s,''G'',''den'')', 'x'; 'x = setfield(G,''num'',{1},{[7 8]})', 'x.num{1}'; 'x = setfield(M,{1,2},''InputName'',''w'')', 'x.InputName'; 'x = setfield(s,''G'',''Ts'',2)', 'x.G.Ts'; 'x = isfield(G,''num'')', 'x'; 'x = isprop(G,''Numerator'')', 'x'};
for k = 1:size(src, 1)
    clear N x
    eval(setup);
    fprintf('--- %s\n', src{k, 1});
    try
        eval([src{k, 1} ';']);
        disp(eval(src{k, 2}))
    catch err
        fprintf('%s | %s\n', err.identifier, err.message);
    end
end
% When the warnings of functions are shown
A = tf(1, [1 1], 'OutputName', 'ya'); B = tf(1, [1 2], 'OutputName', 'yb'); M = tf({1 2; 3 4}, [1 1], 'InputName', {'p', 'q'});
C = horzcat(A, B); disp('after horzcat')
C = cat(2, A, B); disp('after cat')
C = vertcat(A.', B.'); disp('after vertcat')
C = isempty([A B]); disp('after isempty')
C = {[A B]}; disp('after a cell')
C = setfield(M, 'InputName', {'a', 'a'}); disp('after setfield')
C = struct('G', M); C.G.InputName = {'a', 'a'}; disp('after a field')
C = cellfun(@(G) isempty([G B]), {A}); disp('after cellfun')
try, C = [A B] + ones(3); catch err, disp('after an error'), end
try, M(1, 1) = tf(1, [1 1], .1, 'InputName', 'z'); catch err, disp(err.message), end
C = tf(1); disp('after tf')
clear src setup k err C A B M G Z S s c g h K L R F V F2 x N ans
