% What MATLAB does with subscripts and brackets that may be wrong: the error, or the result
M = tf({1 [1 3] 2; [1 0] 5 [2 1]}, {[1 1] [1 0.5 4] 1; [1 2] [1 3 2] [1 2]});
models = {M, zpk(M), ss(M)};
src = {'G(3,1)', 'G(1,4)', 'G(0,1)', 'G(1.5,1)', 'G(1)', 'G(2)', 'G(7)', 'G(:)', 'G(1,1,2)', 'G(''a'',1)', ...
    '[G G(1,:)]', '[G; G(:,1)]', '[G 1]', '[G; 1]', '[1 G]', '[G ''ab'']', '[G {1}]', '[G [tf(1,[1 1],0.1); 1]]', ...
    '[tf G]', '[G tf]', '[tf; G]', '[ss G]', '[zpk G]', '[[] G]', '[G zeros(2,0)]', '[G zeros(0,3)]', ...
    'cat(3,G,G)', 'cat(1,G,G)', 'append(G,1)', 'append(G)', 'append()', 'blkdiag(G,2)', 'append(G,''a'')', 'G{1}'};
for k = 1:3
    G = models{k};
    fprintf('--- %s\n', class(G));
    for j = 1:numel(src)
        try
            r = eval(src{j});
            fprintf('%s -> %s [%s]\n', src{j}, class(r), num2str(size(r)));
        catch err
            fprintf('%s -> %s | %s\n', src{j}, err.identifier, err.message);
        end
    end
end
clear M models G r err src k j
