% Texts and identifiers of the errors of ss
G = ss(-1, 1, 1, 0);
src = {'ss(1,2)', 'ss([1 2],1,1,0)', 'ss(eye(2),1,[1 1],0)', 'ss(eye(2),[1;1],1,0)', 'ss(1,1,1,[1 2])', 'ss(1,1,1,[1;2])', 'ss(''a'',1,1,0)', 'ss({1})', ...
    'ss(1,1,1,0,-2)', 'ss(1,1,1,0,''Variable'',''s'')', 'ss(tf([1 0],1))', 'ss(zpk([1 2],3,1))', 'G.foo', 'G.Variable', 'setfield(G,''A'',[1 2])', 'ss2ss(G,0)', 'ss2ss(G,[1 2])', ...
    'ss2ss(tf(1,[1 1]),1)', 'ctrb(tf(1,[1 1]))', 'pole(ss(NaN,1,1,0))', 'ss(ones(2))+ss(ones(3))', 'ss(ones(2,3))*ss(ones(2,3))', 'G+ss(1,1,1,0,0.1)', 'G+''a''', ...
    'inv(G)', 'inv(ss([1 2;2 4]))', 'inv(ss([1 2]))', 'G^0.5', 'ss([1 2])^2', 'G+tf([1 0 0],[1 1])', 'ss(0,1,1,0,0.1)''', 'feedback(ss(-1,1,1,1),-1)', ...
    'feedback(G,ss(ones(2)))', 'initial(G)', 'initial(G,[1 2],1)', 'initial(tf(1,[1 1]),1,1)', 'lsim(G,0:2,0:2,[1 2])', 'step(ss(NaN,1,1,0),1)'};
for j = 1:numel(src)
    try
        r = eval(src{j});
        fprintf('%s -> %s [%s]\n', src{j}, class(r), num2str(size(r)));
    catch err
        fprintf('%s -> %s | %s\n', src{j}, err.identifier, err.message);
    end
end
close all
clear G r err src j
