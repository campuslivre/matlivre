% Models with E: their matrices
G = ss([-1 2; 0 -3], [1; 1], [1 1], 0); K = ss(-1, 1, 1, 1); s = tf('s');
src = {'ss(tf([1 0],1))', 'ss(tf([1 0 0],1))', 'ss(tf([2 3 4],[5 6]))', 'ss(tf([1 0 0],[1 1]))', 'ss(tf([1 0 0 1],[1 1]))', 'ss(zpk([1 2],3,1))', 'ss(zpk([1 2],3,8))', 'ss(zpk([],[],2))', 'ss(zpk([1 2 3],[],1))', 'ss(zpk([1i -1i],-3,1))', ...
    'ss(tf({[1 0] 1;0 [1 2]},{1 [1 1];1 [1 3]}))', 'ss(tf({[1 0] [1 0]},{1 1}))', 'ss(tf({[1 0];[1 0 0]},{1;1}))', 'ss(tf([1 0 0],[1 0.5],0.1))', ...
    'inv(G)', 'inv(K)', 'inv(inv(G))', 'inv(ss(2))', 'inv(ss([1 2;2 4]))', 'inv(ss(-1,1,0,0))', 'inv(ss(-1,[1 1],[1;1],0))', 'inv(ss(-1,1,1,1,0.1))', ...
    'G/K', 'K\G', 'K^-1', 'K^-2', '1/G', '2/K', 'G/ss(0)', 'G+tf([1 0 0],[1 1])', 'G*ss(s)', 'ss(s)^2', 'ss(s)''', 'ss(s).''', ...
    'ss(0,1,1,0,0.1)''', 'ss([0 1;0 0],[0;1],[1 0],2,0.1)''', 'ss([0 0;0 0.5],[1 2;3 4],eye(2),0,0.1)''', 'ss(0.5,1,1,0,0.1)''', ...
    'feedback(K,-1)', 'feedback(K,1,1)', 'feedback(ss(-1),1)', 'feedback(ss([1 0;0 -1]),eye(2))', 'feedback(G,ss(s))', 'feedback(1,ss(s))'};
for j = 1:numel(src)
    fprintf('=== %s\n', src{j});
    lastwarn('');
    try
        P = eval(src{j});
        for n = 'ABCDE'
            fprintf('%s = %s\n', n, mat2str(P.(n), 17));
        end
        fprintf('order %d, proper %d\n', order(P), isproper(P));
        try, fprintf('dcgain %s, at Inf %s\n', mat2str(dcgain(P), 10), mat2str(evalfr(P, Inf), 10)); catch err, fprintf('values: %s\n', err.message); end
    catch err
        fprintf('%s | %s\n', err.identifier, err.message);
    end
    [m, id] = lastwarn;
    if ~isempty(m), fprintf('lastwarn %s | %s\n', id, m); end
end
clear G K s src j P n m id err ans
