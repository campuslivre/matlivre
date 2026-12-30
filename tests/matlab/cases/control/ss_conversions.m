% ss: the realizations made from tf and zpk, and back
G = ss(tf([1 2], [1 3 4 5]))
D = ss(tf([1 0.5], [1 -1.2 0.5], 0.1))
F = ss(tf([2 3 4], [1 5 6]))
Z = ss(zpk(-3, [-1 -2], 4))
Y = ss(zpk([], [-1+2i -1-2i -3], 5))
M = ss(tf({1; [1 2]}, {[1 1]; [1 3 2]}))
R = ss(tf({1 [1 2]}, {[1 1] [1 3 2]}))
H = ss(-1, 2, 3, 4);
[a, b, c, d, ts] = ssdata(H)
T = tf(H)
P = zpk(H)
S = ss2ss(ss([1 2; 3 4], [1; 0], [1 1], 0), [1 1; 0 1])
Co = ctrb(ss([1 2; 3 4], [1; 0], [1 1], 0))
Ob = obsv(ss([1 2; 3 4], [1; 0], [1 1], 0))
o = order(M)
get(H)
clear G D F Z Y M R H T P S
