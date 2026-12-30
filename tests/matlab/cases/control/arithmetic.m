% Arithmetic between models and connections
A = tf(1, [1 1]); B = tf([1 3], [1 4]);
sum_of = A + B
difference = A - B
product = A*B
right = A/B
left = A\B
cube = A^3
back = A^-2
inverse = inv(B)
conjugate = A'
transposed = tf({1 2}, [1 1]).'
common = tf(1, [1 1]) + tf(2, [1 1])
cancelled = A - A
negative = feedback(A, B)
positive = feedback(A, B, +1)
row = [1 2]*tf({1; 2}, [1 1])
discrete = tf(1, [1 -0.5], 0.1)' 
mixed = tf(1, [1 -0.5], 0.1) + tf(1, [1 -0.5], -1)
S = ss(-1, 1, 1, 0); T = ss(-2, 1, 1, 1);
sp = S + T
sm = S*T
sf = feedback(S, T)
si = inv(T)
sc = T'
sg = 2*S
st = S + A
clear A S back cancelled common conjugate cube difference discrete inverse left mixed negative positive product right row sc sf sg si sm sp st sum_of transposed
