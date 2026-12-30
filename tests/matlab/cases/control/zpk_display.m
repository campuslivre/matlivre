% zpk: how models are displayed
Z1 = zpk(-3, [-1 -2], 4)
Z2 = zpk([], [-1 -1 -1], 1)
Z3 = zpk([0 1+2i 1-2i], [-3 -0.5+4i -0.5-4i], -2.5)
Z4 = zpk(0.5, [0.2 0.9], 3, 0.1)
Z5 = zpk(0.5, [0.2 0.9], 3, 0.1, 'Variable', 'z^-1')
Z6 = zpk([], [], 7)
Z7 = zpk([1 2], 3, 0)
Z8 = zpk(1i, [-1 -2i], 1)
Z9 = zpk
s = zpk('s')
H = (s+1)/(s^2+2*s+5)
M = zpk({[] -1; 1 2}, {-1 [-2 -3]; [-1+1i -1-1i] 0}, [1 2; 3 0])
P = zpk(tf([2 -2], [1 5 11 15]))
clear H M P Z1 Z2 Z3 Z4 Z5 Z6 Z7 Z8 Z9 s
