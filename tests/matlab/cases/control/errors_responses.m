% Texts and identifiers of the errors of the time and frequency responses
G = tf(1, [1 2]);
src = {'step(tf([1 0 0],[1 1]))', 'step(G,[0 1 3])', 'step(G,-1)', 'step(tf(1,[1 2],0.1),0:0.2:1)', 'step(G,G)', 'step(tf([1i 1],[1 2]))', 'lsim(G,1:3,0:3)', ...
    'lsim(G,1:3,0:2,5)', 'lsim(G)', 'stepinfo(1)', 'stepinfo(G,''Foo'',1)', 'bode(G,{10,1})', 'bode(G,1i)', 'bode(G,G)', 'bandwidth(G,3)', 'bandwidth(tf(ones(2)))', ...
    'margin(tf(ones(2)))', 'margin(1,2)', 'margin([1 2],[1 2],1)', 'evalfr(G)', 'dcgain(1)', 'pole(1)', 'zero(tf({1 2},[1 1]))', 'impulse(tf([1 0],[1 1]))'};
for j = 1:numel(src)
    try
        r = eval(src{j});
        fprintf('%s -> %s [%s]\n', src{j}, class(r), num2str(size(r)));
    catch err
        fprintf('%s -> %s | %s\n', src{j}, err.identifier, err.message);
    end
end
close all
clear G r err src j
