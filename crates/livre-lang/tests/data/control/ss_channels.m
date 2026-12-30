% Which states stay when channels of an ss change, and in what order
A = [-1 1; 0 -2]; full = [-1 1; 3 -5];
D2 = ss(diag([-1 -2]), eye(2), eye(2), 0); T2 = ss(A, eye(2), eye(2), 0); F2 = ss(full, [1 2; 3 4], [5 6; 7 8], 0);
Z2 = ss(diag([-1 -2 -3]), [1 0; 0 1; 0 0], [1 0 0; 0 1 1], 0); H = ss(-9, 1, 1, 0); S1 = ss(diag([-1 -4]), [1; 0], [1 1], 0);
do = {'D2', 'P(1,1) = 5;', 'D2', 'P(2,1) = 5;', 'D2', 'P(1,2) = H;', 'D2', 'P(2,1) = H;', 'D2', 'P(2,2) = H;', 'D2', 'P(1,:) = [1 2];', 'D2', 'P(:,1) = [1;2];', 'D2', 'P(:,:) = 3;', 'D2', 'P(:,:) = H;', ...
    'T2', 'P(1,1) = 5;', 'T2', 'P(2,1) = 5;', 'T2', 'P(1,2) = 7;', 'T2', 'P(1,2) = H;', 'T2', 'P(2,2) = H;', ...
    'F2', 'P(1,1) = 5;', 'F2', 'P(2,1) = 5;', 'F2', 'P(1,2) = H;', 'F2', 'P(1,:) = [H H];', 'F2', 'P(:,2) = [H; H];', 'F2', 'P(1:2,1) = H;', 'F2', 'P(3,3) = H;', 'F2', 'P(1,1) = P(1,1);', ...
    'Z2', 'P(1,1) = 5;', 'Z2', 'P(1,2) = 5;', 'Z2', 'P(3,3) = 1;', 'Z2', 'P(:,1) = [];', ...
    'S1', 'P(1,1) = 5;', 'S1', 'P(2,2) = 1;', 'S1', 'P(1,2) = H;', 'S1', 'P(1,1) = tf(2,[1 3]);', 'S1', 'P(1,2) = inv(H);', 'H', 'P(2,1) = tf([1 0],1);', 'F2', 'P(1,1).A = -7;', 'F2', 'P(1,1).D = 1;', 'F2', 'P(1,:) = [1;2];'};
for j = 1:2:numel(do)
    fprintf('=== %s: %s\n', do{j}, do{j+1});
    try
        P = eval(do{j});
        eval(do{j+1});
        for n = 'ABCDE'
            fprintf('%s = %s\n', n, mat2str(P.(n), 6));
        end
    catch err
        fprintf('%s | %s\n', err.identifier, err.message);
    end
end
clear A full D2 T2 F2 Z2 H S1 do j P n err
