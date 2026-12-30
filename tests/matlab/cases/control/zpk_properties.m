% zpk: data, conversions to and from tf
Z = zpk(-3, [-1 -2], 4);
[z, p, k] = zpkdata(Z)
[zv, pv, kv, ts] = zpkdata(Z, 'v')
[num, den] = tfdata(tf(Z), 'v')
T = tf([1 0], [1 3 2]);
[zt, pt, kt] = zpkdata(T, 'v')
B = zpk(tf([1 -0.5], [1 0.25], 0.1, 'Variable', 'z^-1'))
[zb, pb, kb] = zpkdata(B, 'v')
X = zpk(1, 2, 3);
Y = tf(1, [1 1]);
classes = {class(X+Y), class(Y*X), class([X Y]), class(ss(1)*X), class(2*Y)}
S = zpk([], -1, 1) + zpk([], -2, 1)
W = zpk([], -1, 1) - zpk([], -1, 1)
Q = Z/Z
U = Z^2
I = inv(Z)
O = -Z'
get(Z)
clear Z T B X Y S W Q U I O
