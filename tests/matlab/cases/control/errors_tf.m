% Texts and identifiers of the errors of tf and of its access and arithmetic
G = tf(1, [1 2]);
src = {'tf(1,[0 0])', 'tf(1,[])', 'tf([1;2],[1 2])', 'tf({1 2},{1;2})', 'tf(''w'')', 'tf(''s'',0.1)', 'tf(1,[1 2],''Variable'',''z'')', ...
    'tf(1,[1 2],-3)', 'tf(1,{})', 'tf(''a'',1)', 'tf(1,[1 2],''Foo'',1)', 'tf(1,[1 2],''Ts'')', 'G.foo', 'G.n', 'G.InputName', 'setfield(G,''foo'',1)', ...
    'setfield(G,''Variable'',''z'')', 'setfield(G,''Ts'',-3)', 'setfield(G,''den'',[0 0])', 'set(G,''Ts'')', 'set(tf(1,[1 2]),''Ts'',1)', 'size(G,0)', 'isct(G,1)', ...
    'G*tf(1,[1 2],0.1)', 'tf(ones(2))+tf(ones(3))', 'tf(ones(2))*tf(ones(3))', '1/tf(0)', 'inv(tf(ones(2)))', 'inv(tf(eye(2)))', 'G^0.5', 'G*''a''', 'G*{1}', ...
    'feedback(tf(-1),1)', 'feedback(tf(ones(2)),1)', 'series(G,G,2,1)', 'series(G)', 'parallel(G)', 'G==G', 'isequal(G,G)', 'G>1', 'abs(G)', 'double(G)', ...
    'dsort(magic(3))', 'esort()', 'esort(1,2)', 'ctrb([1 2],[1;2])', 'ctrb(eye(2),[1 2 3])', 'obsv(eye(2),[1 2 3])', 'ctrb(eye(2))', 'obsv(1,2,3)'};
for j = 1:numel(src)
    try
        r = eval(src{j});
        fprintf('%s -> %s [%s]\n', src{j}, class(r), num2str(size(r)));
    catch err
        fprintf('%s -> %s | %s\n', src{j}, err.identifier, err.message);
    end
end
clear G r err src j
