function [res, J] = perfect_foresight_problem(y, y0, yT, exo, params, steady_state, periods, M_, options_) %#ok<INUSD>
% Residuals and Jacobian of a perfect-foresight model stacked over the periods.
%   y        endogenous variables, one period after the other (ny*periods-by-1)
%   y0, yT   endogenous variables before the first and after the last period
%   exo      exogenous variables, one row per period (the initial periods included)
% Row (t-1)*ny+i is equation i in period t, column (t-1)*ny+j variable j in period t. Same
% calls as Dynare's MEX file of this name, computed from the model's sparse M-files.
ny = M_.endo_nbr;
package = M_.fname;
if exist(['+' M_.fname '/+sparse'], 'dir')            % up to Dynare 6
    package = [package '.sparse'];
end
resid = str2func([package '.dynamic_resid']);
jacobian = str2func([package '.dynamic_g1']);
path = [y0(:); y(:); yT(:)];
res = zeros(ny*periods, 1);
withJacobian = nargout > 1;
if withJacobian
    row = double(M_.dynamic_g1_sparse_rowval(:));
    col = double(M_.dynamic_g1_sparse_colval(:));
    keep = find(col <= 3*ny);                        % columns 3*ny+1, ... are exogenous
    row = row(keep);
    col = col(keep);
    n = numel(keep);
    I = zeros(n, periods);
    J = zeros(n, periods);
    V = zeros(n, periods);
end
for t = 1:periods
    at = (t-1)*ny;
    window = path(at+(1:3*ny));                      % periods t-1, t and t+1
    x = exo(t+M_.maximum_lag, :);
    [r, order, T] = resid(window, x, params, steady_state);
    res(at+(1:ny)) = r;
    if withJacobian
        g = jacobian(window, x, params, steady_state, M_.dynamic_g1_sparse_rowval, ...
                     M_.dynamic_g1_sparse_colval, M_.dynamic_g1_sparse_colptr, order, T);
        I(:, t) = row+at;
        J(:, t) = col+at-ny;
        V(:, t) = nonzeros_at(g, row, col);
    end
end
if withJacobian
    inside = J >= 1 & J <= ny*periods;               % y0 and yT are given
    J = sparse(I(inside), J(inside), V(inside), ny*periods, ny*periods);
end
end

function v = nonzeros_at(g, row, col)
v = full(g(row+(col-1)*size(g, 1)));
v = v(:);
end
