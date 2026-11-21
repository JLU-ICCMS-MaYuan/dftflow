#!/usr/bin/python3
"""第九步原生 I/O 替身：仅协议数据，不是科学数值参考。"""
import pathlib
import re
import sys

root = pathlib.Path(__file__).resolve().parent
role = pathlib.Path.cwd().name
text = pathlib.Path(sys.argv[sys.argv.index('-inp') + 1]).read_text() if '-inp' in sys.argv else sys.stdin.read()
with (root / 'path-coupling-calls').open('a') as stream:
    stream.write(role + '\n')
if (root / ('fail-' + role)).exists():
    sys.exit(17)

def value(key):
    return re.search(r'(?m)^\s*' + key + r'\s*=\s*([^\n]+)', text)[1].strip().strip("'")

if role == 'qe-g':
    assert value('electron_phonon') == 'prt'
    assert value('qplot') == '.true.' and value('q_in_band_form') == '.false.'
    assert value('ldisp') == '.true.'
    tail = text.split('/\n', 1)[1].splitlines()
    assert int(tail[0]) == len(tail[1:])
    points = [list(map(float, row.split()[:3])) for row in tail[1:]]
    k = [float(value(axis)) for axis in ['kx', 'ky', 'kz']]
    bands = 2
    print('Program PHONON v.7.6 starts')
else:
    assert value('epwread') == '.true.' and value('epwwrite') == '.false.'
    assert value('wannierize') == '.false.' and value('selecqread') == '.false.'
    assert not pathlib.Path('selecq.fmt').exists(), 'selection must be written by native EPW'
    assert pathlib.Path('out/scf.epmatwp').is_symlink()
    points = [list(map(float, line.split()[:3])) for line in pathlib.Path('qpoints.dat').read_text().splitlines()[1:]]
    if role == 'epw-g':
        assert value('prtgkk') == '.true.' and value('nest_fn') == '.false.'
        assert not re.search(r'\bnkf[123]\s*=', text)
        rows = pathlib.Path('kpoints.dat').read_text().splitlines()
        assert rows[0] == '1 crystal' and len(rows) == 2
        k = list(map(float, rows[1].split()[:3]))
    else:
        assert role == 'epw-nesting'
        assert value('prtgkk') == '.false.' and value('nest_fn') == '.true.'
        assert value('nsmear') == '1'
        assert 'filkf' not in text and not pathlib.Path('kpoints.dat').exists()
        assert all(int(value('nkf' + str(i))) == 2 for i in [1, 2, 3])
    pathlib.Path('selecq.fmt').write_text(f'{len(points)}\n{len(points)}\n' + ' '.join(str(i+1) for i in range(len(points))) + '\n')
    bands = 5
    print('Program EPW v.6.1 starts')

if (root / 'missing-path-point').exists():
    points = points[:-1]
for iq, q in enumerate(points, 1):
    if role == 'epw-nesting':
        print(f'iq = {iq} coord.:', *q, 'wt: 1.0')
        print(f'Nesting function (q)= {iq * 0.25:.6E} [Adimensional]')
        continue
    print('Electron-phonon vertex |g| (meV)')
    print(('q coord.:' if role == 'qe-g' else f'iq = {iq} coord.:'), *q)
    print(('k coord.:' if role == 'qe-g' else 'ik = 1 coord.:'), *k)
    spin = role == 'qe-g'
    print('ibnd jbnd' + (' ispn' if spin else '') + ' imode enk[eV] enk+q[eV] omega(q)[meV] |g_sym|[meV] |g|[meV] Re(g)[meV] Im(g)[meV]')
    print('-' * 78)
    for i in range(1, bands + 1):
        for j in range(1, bands + 1):
            for mode in range(1, 7):
                omega = -0.1 if mode == 1 else mode * 3.0
                if (root / 'literal-matrix').exists():
                    # 原生数值原样出图；频率依次为负、零、近零和正值，不决定耦合曲线。
                    omega = [-0.1, 0.0, 0.00001, 3.0][min(iq - 1, 3)]
                    print(i, j, *([1] if spin else []), mode, 'not-read', 'not-read', omega, 0.0 if iq == 1 else mode + iq * 0.1, 80, 60, 50)
                else:
                    print(i, j, *([1] if spin else []), mode, i * 0.2, j * 0.2 + iq * 0.01, omega, 0.0 if omega < 0 else mode + iq * 0.1, 80, 60, 50)
    print('-' * 78)
print('JOB DONE.' if role == 'qe-g' else 'Total program execution\nEPW : 1s CPU 2s WALL')
