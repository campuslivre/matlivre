% Eigenvalues of a matrix pencil, and exponentials of matrices with very different entries
t = @(v) mat2str(v, 5);
P = {[2 -1; -1 1], [1 0; 0 2]; [2 -1; -1 1], [2 1; 1 2]; [1 2; 3 4], [1 0; 0 2]; [1 2; -3 4], [1 .5; 0 2]; [1 0; 0 2], [1 0; 0 0]
    [1 2; 3 4], [1 2; 3 4]; [0 1; -1 0], eye(2); [4 1 0; 1 3 1; 0 1 2], [2 0 0; 0 -1 0; 0 0 1]; [1 2 3; 4 5 6; 7 8 10], [2 0 1; 0 1 0; 1 0 3]; [1 2i; -2i 3], [2 0; 0 1]; [1 2i; 3 4], [1 1; 0 1]
    3, 2; [4 1 0; 1 3 1; 0 1 2], diag([1 2 3]); [1 NaN; 1 1], eye(2); magic(4), diag(1:4); [1 0; 0 0], [1 0; 0 0]; diag([3 1 2]), eye(3); [2 1; 0 3], [1 1; 0 1]; [], []};
for k = 1:size(P, 1)
    [A, B] = P{k, :}; e = eig(A, B); fprintf('%d: sorted %s\n', k, t(sort(e))); fprintf('%d: %s\n', k, t(e))
    [V, D] = eig(A, B); fprintf('%d: matrix of eigenvalues %d, zero residual %d\n', k, isequal(size(D), size(A)) && isdiag(D), all(isinf(e)) || norm(A * V(:, ~isinf(e)) - B * V(:, ~isinf(e)) * D(~isinf(e), ~isinf(e))) < 1e-13 * norm(A))
    fprintf('%d: size of the vectors, by the largest entry %s\n', k, t(max(abs(real(V)) + abs(imag(V)), [], 1))); fprintf('%d: by the second matrix %s\n', k, t(real(diag(V' * B * V)).'))
    fprintf('%d: vectors %s\n', k, t(abs(V)))
end
A = [2 -1; -1 1]; B = [1 0; 0 2]; G = [1 2; 3 4];
src = {'eig(A,B,''qz'')', 'sort(eig(A,B,''qz''))', 'eig(A,B,''chol'')', 'eig(A,B,''matrix'')', 'eig(A,B,''Vector'')', 'eig(A,B,"chol")', 'eig(A,''matrix'')', 'eig(G,''vector'')', 'eig(G,''nobalance'')', 'eig(G,''balance'',''matrix'')', 'eig(G,B,''chol'')', ...
    'eig(single(A),B)', 'eig(G,single(B))', 'eig(A,B,''qz'',''vector'')', 'eig(sparse(A))', 'eig(true)', 'eig(3)', 'eig(3,''matrix'')'};
for k = 1:numel(src)
    try, x = eval(src{k}); fprintf('%s: %s %s\n', src{k}, class(x), t(x)), catch e, fprintf('%s: %s | %s\n', src{k}, e.identifier, e.message), end
end
src = {'eig(A,B,''other'')', 'eig(A,''other'')', 'eig(A,''chol'')', 'eig(A,1)', 'eig(A,eye(3))', 'eig(ones(2,3))', 'eig(ones(2,3),B)', 'eig(A,ones(2,3))', 'eig(ones(2,2,2))', 'eig()', 'eig(A,B,''qz'',''matrix'',1)', 'eig(A,B,''qz'',''chol'')', 'eig(A,B,''qz'',''qz'')', ...
    'eig(A,''vector'',''matrix'')', 'eig(A,{1})', 'eig(A,B,3)', 'eig({1})', 'eig(int8(A))', 'eig(A,int8(B))', 'eig(sparse(A),B)'};
for k = 1:numel(src)
    try, x = eval(src{k}); fprintf('%s: %s %s\n', src{k}, class(x), t(x)), catch e, fprintf('%s: %s | %s\n', src{k}, e.identifier, e.message), end
end
[V, D] = eig(A, B, 'vector'); fprintf('vector: %s %s\n', t(abs(V)), t(D))
[V, D] = eig(A, 'vector'); fprintf('vector: %s %s\n', t(abs(V)), t(D))
[V, D] = eig(A, B, 'qz'); fprintf('qz: %s %s\n', t(max(abs(V))), t(sort(diag(D))))
[V, D, W] = eig(G); fprintf('left: %s %s\n', t(abs(W)), t(D))
[V, D, W] = eig(G, B); fprintf('left of a pencil: %s %s\n', t(abs(W)), t(D))
[V, D, W] = eig(A, B); fprintf('left of a symmetric pencil: %d\n', isequal(V, W))
[V, D, W] = eig(A); fprintf('left of a symmetric matrix: %d\n', isequal(V, W))
for a = [1 1e4 1e8 1e12], fprintf('expm %g: %s\n', a, mat2str(expm([-.8 0; a -1.2]), 8)), end
fprintf('expm: %s\n', mat2str(expm([1 1e6; 0 1]), 8), mat2str(expm([0 1e10; 0 0]), 8), mat2str(expm([-1 1e8 0; 0 -2 1e8; 0 0 -3]), 8), mat2str(expm([-1e5 1; 0 -1]), 8), mat2str(real(expm([1i 1e8; 0 -1])), 8), mat2str(expm([-49 24; -64 31]), 8), mat2str(expm([0 1e6; -1e-6 0]), 8), mat2str(expm([1 1e5 1; 1e-5 2 0; 0 1 3]), 8))
l = plot([1 2; 3 5; 4 9]); x = [l.YData]; c = {l.LineWidth}; fprintf('handles: %s %s %s\n', t(size(x)), t(size(c)), t([l.LineWidth]))
for q = l', fprintf('%d ', numel(q.YData)), end, fprintf('\n')
y = l.YData; fprintf('first of several: %s\n', t(y)), [y, z] = l.YData; fprintf('second: %s\n', t(z)), n = numel([l(1).YData l(2).YData]); fprintf('%d\n', n)
[l.LineWidth] = deal(2, 3); fprintf('widths: %s\n', t([l.LineWidth])), s = struct('a', {l.Marker}); fprintf('%s ', s.a), fprintf('\n')
close all, clear -regexp ^(?!dt__)
