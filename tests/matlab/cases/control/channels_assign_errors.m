% What MATLAB does with assignments to channels that may be wrong
src = {'G(1) = 5', 'G(2) = 5', 'G(3,3) = 1', 'G(1,1) = ''a''', 'G(1,1) = {1}', 'G(1:2,1:2) = 3', 'G(1:2,1:2) = tf(1,[1 9])', ...
    'G(1,:) = [1 2 3]', 'G(1,1) = []', 'G(:,:) = []', 'G(5,:) = []', 'G(1,1) = tf(1,[1 1],0.1)', 'G(0,1) = 1', 'G(1,1,2) = 1', 'G(1,1).num = 5', 'G(1,2).Ts = 1'};
models = {tf({1 2; 3 4}, [1 1]), zpk(tf({1 2; 3 4}, [1 1])), ss(tf({1 2; 3 4}, [1 1]))};
for k = 1:3
    fprintf('--- %s\n', class(models{k}));
    for j = 1:numel(src)
        G = models{k};
        try
            eval([src{j} ';']);
            fprintf('%s -> %s [%s]\n', src{j}, class(G), num2str(size(G)));
        catch err
            fprintf('%s -> %s | %s\n', src{j}, err.identifier, err.message);
        end
    end
end
clear models G err src k j
