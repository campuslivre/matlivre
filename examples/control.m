%% Control systems
% A DC motor, from the voltage (V) to the speed (rad/s): the model, its analysis, a PI
% controller, the time and frequency responses, and the zpk and state-space forms. Run
% everything with F5.

%% The plant
J = 0.01; b = 0.1; K = 0.01; R = 1; L = 0.5;
s = tf('s');
G = K/((J*s + b)*(L*s + R) + K^2)

%% Other ways to create a model
G1 = tf(1, [1 2 3])
G2 = tf([2 1], [1 0.5], 'Variable', 'p')
D1 = tf([1 0.5], [1 -1.2 0.5], 0.1)
D2 = tf(1, [1 -0.5], 0.1, 'Variable', 'z^-1')
gain = tf(5)

%% Coefficients and properties
[num, den] = tfdata(G, 'v')
get(G1)
first_den = G1.Denominator{1}
G1.num = [1 4];
set(G1, 'den', [1 5 6])
G1
G3 = set(G1, 'Ts', 0.1)

%% Questions about a model
size(G)
n = order(G)
dims = ndims(G)
continuous = isct(G)
discrete = isdt(D1)
one_channel = issiso(G)
proper = isproper(G)
static = isstatic(gain)
real_coefficients = isreal(G)
finite_coefficients = isfinite(G)
no_channels = isempty(tf)

%% Poles, zeros and gains
p = pole(G)
[z, k] = zero(tf([4.2 0.25 -0.004], [1 9.6 17]))
steady_gain = dcgain(G)
at_1_rad = evalfr(G, 1i)
stable = isstable(G)
damp(G)

%% Sorting poles by stability
continuous_poles = esort([-3; -1+2i; -1-2i; 0.5])
discrete_poles = dsort([0.2; 0.9; -0.5+0.5i; -0.5-0.5i])

%% Arithmetic between models
A = tf(1, [1 1]);
B = tf([1 3], [1 4]);
sum_of_models = A + B
difference = A - B
product = A*B
right_division = A/B
left_division = A\B
cube = A^3
inverse = inv(B)
opposite = -A
conjugate = A'

%% Connections
in_series = series(A, B)
in_parallel = parallel(A, B)
negative_loop = feedback(A, B)
positive_loop = feedback(A, B, +1)

%% PI controller
Kp = 100; Ki = 200;
C = Kp + Ki/s
T = feedback(C*G, 1)
steady_error = 1 - dcgain(T)

%% Performance without and with the controller
before = stepinfo(G)
after = stepinfo(T, 'SettlingTimeThreshold', 0.05)

%% Step response
figure
step(G, T, 'r--', 5)
legend('motor', 'motor with PI')
grid on

%% Impulse response
figure
impulse(T, 2)
grid on

%% Response to a square wave
t = 0:0.01:8;
u = double(mod(t, 4) < 2);
y = lsim(T, u, t);
largest_speed = max(y)
figure
lsim(T, u, t)

%% Frequency response
figure
bode(G, T, 'r--')
legend('motor', 'motor with PI')
grid on
[mag, phase] = bode(G, 1)
motor_bandwidth = bandwidth(G)
controlled_bandwidth = bandwidth(T)

%% Nyquist diagram of the open loop
figure
nyquist(C*G)

%% Stability margins
[Gm, Pm, Wcg, Wcp] = margin(C*G)
figure
margin(C*G)

%% A discrete-time model
D = tf([0.06 0.05], [1 -1.56 0.67], 0.05)
damp(D)
figure
step(D)

%% Several inputs and outputs
M = tf({1 2; 3 4}, {[1 1] [1 0.5 4]; [1 2] [1 3]})
size(M)
gains = dcgain(M)
transposed = size(M.')
figure
step(M, 10)

%% Channels of a model
% M(i,j) is the model from input j to output i.
from_second_input = M(:, 2)
last_channel = M(end, end)
order_of_first = order(M(1, 1))
figure
step(M(1, 2), 10)

%% Models side by side and one above the other
two_inputs = [G tf(1, [1 5])]
two_outputs = [G; 1]
size([two_inputs; M])
independent = append(G, tf(1, [1 5]))
same_as_append = isequal(blkdiag(G, 2).num, append(G, 2).num)

%% Changing channels
% A model can be built channel by channel. The channels not given are zero.
N = tf(1, [1 1]);
N(2, 2) = tf(3, [1 3])
N(1, 2) = 0.5;
N(2, :) = []

%% Zeros, poles and gain
Gz = zpk(G)
Z1 = zpk(-3, [-1 -2], 4)
[zeros_of_Z1, poles_of_Z1, gain_of_Z1] = zpkdata(Z1, 'v')
back_to_tf = tf(Z1)
factored_product = Gz*Z1

%% State-space model
% The states are the speed (rad/s) and the current (A).
Gs = ss([-b/J K/J; -K/L -R/L], [0; 1/L], [1 0], 0)
[As, Bs, Cs, Ds] = ssdata(Gs)
same_function = tf(Gs)
from_tf = ss(G)
current_in_mA = ss2ss(Gs, diag([1 1000]))

%% Operations with state-space models
% The result is a state-space model, also when the other model is a tf.
Ts = feedback(C*Gs, 1)
states_of_loop = order(Ts)
[y, t, x] = step(Gs, 3);
figure
plot(t, x)
legend('speed (rad/s)', 'current (A)')
xlabel('Time (seconds)')
grid on

%% Response to an initial state
% The motor turns at 10 rad/s when the voltage is cut.
figure
initial(Gs, [10; 0], 1)
grid on

%% Controllability and observability
Am = [0 1; -2 -3]; Bm = [0; 1]; Cm = [1 0];
controllable = rank(ctrb(Am, Bm)) == 2
observable = rank(obsv(Am, Cm)) == 2
motor_controllable = rank(ctrb(Gs)) == order(Gs)
