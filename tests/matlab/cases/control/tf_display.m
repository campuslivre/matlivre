% tf: how models are displayed, continuous and discrete, one channel and several
G1 = tf(1, [1 2 3])
G2 = tf([2 1], [1 0.5], 'Variable', 'p')
D1 = tf([1 0.5], [1 -1.2 0.5], 0.1)
D2 = tf(1, [1 -0.5], 0.1, 'Variable', 'z^-1')
D3 = tf(1, [1 -0.5], -1)
K = tf(5)
Z = tf(0)
E = tf
s = tf('s')
C = tf([1i 1], [1 2+3i])
F = tf([0.001234567 12345.678], [1 1e-5 1e6])
N = tf([-1 0 -1], [-1 1])
L = tf(1:12, 13:26)
M = tf({1 2; 3 4}, {[1 1] [1 0.5 4]; [1 2] [1 3]})
R = tf({1 [1 2]}, [1 5], 0.1)
disp(G1)
clear C D1 D2 D3 E F G1 G2 K L M N R Z s
