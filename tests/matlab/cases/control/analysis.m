% Poles, zeros, gains, damping and the order in which they come
G = tf([4.2 0.25 -0.004], [1 9.6 17]);
p = round(pole(G), 6, 'significant')
[z, k] = zero(G);
z = round(z, 6, 'significant')
k
M = tf({1 2; 3 4}, {[1 1] [1 0.5 4]; [1 2] [1 3]});
pm = round(pole(M), 6, 'significant')
zm = round(zero(M), 6, 'significant')
dm = round(dcgain(M), 6, 'significant')
di = dcgain(tf(1, [1 0]))
dn = dcgain(tf([1 0], [1 0]))
e = evalfr(tf(1, [1 1]), 1i)
ei = evalfr(tf(1, [1 1]), -1)
st = [isstable(G) isstable(tf(1, [1 0])) isstable(tf(5)) isstable(tf(1, [1 -0.5], 0.1)) isstable(tf(1, [1 -2], 0.1))]
damp(tf(1, [1 2 5 0]))
damp(tf(1, [1 -1.2 0.5], 0.1))
[wn, zeta, pd] = damp(tf([2 5 1], [1 0 2 -6]));
wn = round(wn, 6, 'significant')
zeta = round(zeta, 6, 'significant')
pd = round(pd, 6, 'significant')
[ds, dx] = dsort([0.2; 0.9; -0.5+0.5i; -0.5-0.5i])
[es, ex] = esort([-3; -1+2i; -1-2i; 0.5])
ps = pole(ss([1 2; 3 4], [1; 0], [1 1], 0));
ps = round(ps, 6, 'significant')
clear G M
