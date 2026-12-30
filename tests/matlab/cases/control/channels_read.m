% Reading the channels of a model: G(i,j)
M = tf({1 [1 3] 2; [1 0] 5 [2 1]}, {[1 1] [1 0.5 4] 1; [1 2] [1 3 2] [1 2]});
P1 = M(1, 2)
P2 = M(end, end)
P3 = M(:, 2)
P4 = M(2, [3 1])
P5 = M(1, [])
sz = size(M(1, []))
P6 = M(1, 2, 1)
P7 = M(logical([0 1]), logical([1 0 1]))
G = tf(1, [1 2]);
P8 = G(1)
S = ss([1 2; 3 4], [5 6; 7 8], [1 0; 0 1], [9 10; 11 12], 0.5);
P9 = S(2, 1)
T = zpk(M(1, 1:2))
clear M G S T P1 P2 P3 P4 P5 P6 P7 P8 P9
