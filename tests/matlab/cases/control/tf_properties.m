% tf: tfdata, get, set, size and the questions about a model
G = tf([1 2], [1 3 4 5]);
[num, den] = tfdata(G)
[nv, dv, ts] = tfdata(G, 'v')
T = tf(1, [1 -0.5], 0.1, 'Variable', 'z^-1');
[nz, dz] = tfdata(T, 'v')
G.num = [1 4];
n1 = G.Numerator{1}
G.den = [1 5];
n2 = G.Numerator{1}
d2 = G.Denominator{1}
V = tf(1, [1 2]);
V.Ts = 0.1;
variable = V.Variable
M = tf({1 2 3; 4 5 6}, [1 1]);
size(M)
sz = size(M)
[ny, nu] = size(M)
size(G)
nd = ndims(M)
o = order(M)
o1 = order(tf({1, 1; 1, 1}, {1, [1 1 0]; [1 2], [1 3 2 0]}))
q = [isct(G) isdt(G) issiso(G) issiso(M) isproper(G) isproper(tf([1 0], 1)) isstatic(tf(5)) isreal(G) isfinite(G) isempty(tf) isempty(G)]
a = [isa(G, 'tf') isa(G, 'lti') isa(G, 'numlti') isa(G, 'DynamicSystem') isobject(G)]
names = fieldnames(get(G))
get(G)
clear G T V M
