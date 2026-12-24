function D = sparse_hessian_times_B_kronecker_C(A, B, varargin)
% D = A*kron(B, C) for a sparse A with few nonzero columns (a stacked Hessian).
%   sparse_hessian_times_B_kronecker_C(A, B, threads)     C = B
%   sparse_hessian_times_B_kronecker_C(A, B, C, threads)
% Same calls as Dynare's MEX file of this name; the number of threads is not used.
if numel(varargin) >= 2
    C = varargin{1};
else
    C = B;
end
[mB, nB] = size(B);
[mC, nC] = size(C);
assert(size(A, 2) == mB*mC, 'sparse_hessian_times_B_kronecker_C:size', 'Input dimension error!')
% Only the rows of kron(B, C) that meet a nonzero column of A are formed.
used = find(any(A, 1));
rowC = mod(used - 1, mC) + 1;
rowB = (used - rowC)/mC + 1;
K = zeros(numel(used), nB*nC);
for j = 1:nB
    K(:, (j-1)*nC+(1:nC)) = B(rowB, j).*C(rowC, :);
end
D = full(A(:, used)*K);
end
