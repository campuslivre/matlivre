% Texts and identifiers of the errors of zpk
G = zpk(1, 2, 3);
src = {'zpk(1,2)', 'zpk({1},{1 2},1)', 'zpk(1,2,''a'')', 'zpk(magic(3),1,1)', 'zpk(''w'')', 'G.foo', 'G.DisplayFormat', 'zpkdata(G,1)', 'G+zpk(1,2,3,0.1)', ...
    'zpk(ones(2))+zpk(ones(3))', 'zpk(ones(2))*zpk(ones(3))', 'G^0.5', 'inv(zpk(1,2,0))', 'inv(zpk(ones(2)))', 'feedback(G,zpk(ones(2)))', 'feedback(zpk(-1),1)', ...
    'series(G,G,1)', 'G+''a''', 'zpk(NaN,1,1)', 'zpk(Inf,1,1)'};
for j = 1:numel(src)
    try
        r = eval(src{j});
        fprintf('%s -> %s [%s]\n', src{j}, class(r), num2str(size(r)));
    catch err
        fprintf('%s -> %s | %s\n', src{j}, err.identifier, err.message);
    end
end
clear G r err src j
