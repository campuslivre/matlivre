function dynare_without_mex(dynare_matlab_folder)
% Prepares the search path to run Dynare without its MEX files.
%   dynare_without_mex('/usr/lib/dynare/matlab')
%   dynare_without_mex                             (when Dynare is on the path already)
% Adds Dynare's matlab folder, the M-file replacements that Dynare ships for some of its MEX
% files (missing/mex), and, before them, the ones in this folder. Run it once per session,
% then use dynare as usual.
if nargin < 1
    dynare_matlab_folder = fileparts(which('dynare'));
end
if isempty(dynare_matlab_folder) || ~exist(fullfile(dynare_matlab_folder, 'dynare.m'), 'file')
    error('Give the matlab folder of the Dynare installation, the one that holds dynare.m.')
end
addpath(dynare_matlab_folder)
missing = fullfile(dynare_matlab_folder, 'missing', 'mex');
d = dir(missing);
for k = 1:numel(d)
    if d(k).isdir && d(k).name(1) ~= '.'
        addpath(fullfile(missing, d(k).name))
    end
end
addpath(fileparts(mfilename('fullpath')))
end
