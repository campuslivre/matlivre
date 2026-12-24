function D = A_times_B_kronecker_C(A, B, C)
% D = A*kron(B, C), or A*kron(B, B) with two arguments, without forming the product.
% Same calls as Dynare's MEX file of this name.
if nargin < 3
    C = B;
end
[mB, nB] = size(B);
[mC, nC] = size(C);
mA = size(A, 1);
assert(size(A, 2) == mB*mC, 'A_times_B_kronecker_C:size', 'Input dimension error!')
% A(i, :) read as an mC-by-mB matrix X gives D(i, :) = C'*X*B.
X = reshape(full(A).', mC, mB*mA);                   % [X_1(:,1:mB) X_2 ...]
X = reshape(C.'*X, nC, mB, mA);
D = zeros(mA, nB*nC);
for i = 1:mA
    D(i, :) = reshape(X(:, :, i)*B, 1, []);
end
end
