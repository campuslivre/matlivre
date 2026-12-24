# Dynare without MEX files

MatLivre cannot load MEX files yet (issue #20). Dynare ships M-file replacements for some of
its own; this folder adds the ones still needed for second-order perturbation and perfect
foresight, written from the mathematics of what they compute (MIT, no Dynare code).

```matlab
addpath contrib/dynare
dynare_without_mex('/usr/lib/dynare/matlab')   % the folder that holds dynare.m
dynare mymodel
```

| File | Replaces the MEX file for |
| --- | --- |
| `sparse_hessian_times_B_kronecker_C.m` | `stoch_simul(order=2)` (the M-file in Dynare 6.0 reads its last argument as a matrix and fails) |
| `A_times_B_kronecker_C.m` | `stoch_simul(order=2)` |
| `perfect_foresight_problem.m` | `perfect_foresight_solver` |

Checked with Dynare 6.0 and 7.1 on Linux, against the same models in Octave: first and second
order, estimation (mode, smoother, shock decomposition, Metropolis-Hastings), perfect foresight,
OccBin and Ramsey policy; with 7.1 also identification, forecasts, optimal simple rules and
discretionary policy. Not covered, because Dynare has no M-file for them: `order=3` and above
(`k_order_perturbation`), `block`, `bytecode` and the particle filters.
