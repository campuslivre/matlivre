% Changing channels, and models side by side, one above the other and on a diagonal
G = tf(1, [1 1]);
N = G;
N(2, 2) = tf(3, [1 3])
N(1, 2) = 0.5
N(2, :) = []
N(:, 1) = []
Q = G;
Q(1, 1) = zpk(-1, -2, 3)
Z = zpk(-1, -2, 3);
Z(1, 2) = G
E = [];
try, E(1, 2) = G; catch err, disp(err.message), end
ce = class(E)
S = ss(-1, 1, 1, 0);
S(2, 2) = ss(-3, 1, 1, 0)
S(1, 1) = 5
S(:, 2) = []
R = [G tf(2, [1 5])]
C = [G; 1]
A = append(G, tf(1, [1 5]))
B = blkdiag(ss(-1, 2, 3, 4), 7)
X = [ss(-1, 2, 3, 4) ss(-5, 6, 7, 8)]
Y = [ss(-1, 2, 3, 4); ss(-5, 6, 7, 8)]
V = [tf(1, [1 0.5], 0.1) tf(1, [1 2], 0.1, 'Variable', 'z^-1')]
W = [G zpk([], -2, 1)]
clear err A B C E G N Q R S V W X Y Z ce
