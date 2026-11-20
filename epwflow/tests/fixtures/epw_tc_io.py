#!/usr/bin/python3
"""两模式原生 IO 替身；边界数值只验证搜索与交付，不能作为科学 Tc。"""
import sys,re,math,pathlib,struct,json
text=pathlib.Path(sys.argv[sys.argv.index('-inp')+1]).read_text() if '-inp' in sys.argv else sys.stdin.read()
def value(name):
    return re.search(r'(?m)^\s*'+re.escape(name)+r'\s*=\s*([^\n]+)',text).group(1).strip()
prefix=value('prefix').strip("'")
temperatures=[float(value('temps('+str(i)+')')) for i in range(1,int(value('nstemp'))+1)]
assert 1<=len(temperatures)<=50
assert value('imag_read')=='.false.'
assert value('epwread')=='.true.' and value('epbread')=='.false.'
assert value('epwwrite')=='.false.' and value('wannierize')=='.false.'
spectrum=re.search(r"(?m)^\s*fila2f\s*=\s*([^\n]+)",text)
spectrum=spectrum.group(1).strip().strip("'") if spectrum else ''
if spectrum:
    assert spectrum=='source.a2f'
    assert pathlib.Path(spectrum).is_file(), '显式谱路线必须有输入谱'
else:
    # 仅模拟原生矩阵路线的 I/O；此数值标签不是科学参考。
    matrix=pathlib.Path(value('outdir').strip("'"))/(prefix+'.ephmat')
    for name in ['egnv','freq','ikmap','ephmat1']: assert (matrix/name).is_file()
    for name in ['crystal.fmt','selecq.fmt']: assert pathlib.Path(name).is_file()
    width=re.search(r'(?m)^\s*degaussq\s*=\s*([^\n]+)',text)
    scale=float(width.group(1)) if width else .5
    count=int(value('nqstep'))
    content='w[meV] a2f and integrated 2*a2f/w for 1 smearing values\n'
    for i in range(1,count+1): content+=f'{i} {i*scale} {2*i*scale}\n'
    content+=f'Integrated el-ph coupling\n # {2*count*scale}\nSummed el-ph coupling {2*count*scale}\n'
    pathlib.Path(prefix+'.a2f').write_text(content)
iso=value('liso')=='.true.'
if iso and value('fbw')=='.true.':
    assert pathlib.Path(prefix+'.dos').is_file(), 'iso fbw 必须在当前目录读取 DOS'
linear=value('tc_linear')=='.true.'
kb=1.380649e-23/1.602176634e-19
print('Program EPW v.5.9 starts')
with (pathlib.Path(__file__).resolve().parent/'epw-invocations.jsonl').open('a') as f:
    f.write(json.dumps({'mode':'iso' if iso else 'aniso','temperatures':temperatures,'work':str(pathlib.Path.cwd())})+'\n')
for itemp,t in enumerate(temperatures,1):
    nf=int(.5*(float(value('wscut'))/(math.pi*kb*t)-1))+1
    boundary=32 if iso else 36
    with (pathlib.Path(__file__).resolve().parent/'tc-calls.jsonl').open('a') as f:
        f.write(json.dumps({'mode':'iso' if iso else 'aniso','temperature_k':t,'linear':linear,'work':str(pathlib.Path.cwd())})+'\n')
    # 测试自有标志模拟暂态进程失败，不改动冻结的程序与输入身份。
    if iso and ((pathlib.Path(__file__).resolve().parent/'tc-failure').exists() or (t==30 and (pathlib.Path(__file__).resolve().parent/'gap-fail30').exists())):
        print('fixture transient failure', file=sys.stderr)
        sys.exit(17)
    energies=[]
    if not iso:
        if '--engine-fixture-states' in sys.argv:
            # 旧 Engine 单测显式使用两态映射；完整入口必须读取实际 binary egnv。
            energies=[-.01,.02]
        else:
            data=(pathlib.Path(value('outdir').strip("'"))/(prefix+'.ephmat')/'egnv').read_bytes()
            nks,nx,ny,nz,nk,bands=struct.unpack_from('<6i',data,0)
            ef,ef0,dos,smear,thick=struct.unpack_from('<5d',data,24)
            offset=64
            for _ in range(nk):
                weight,x,y,z=struct.unpack_from('<4d',data,offset);offset+=32
                ik,ix=struct.unpack_from('<2i',data,offset);offset+=8
                for energy in struct.unpack_from('<'+'d'*bands,data,offset):
                    if abs(energy-ef0)<thick:energies.append((energy-ef0)*13.605693122994)
                offset+=8*bands
            assert offset==len(data) and energies, '原生 egnv 记录不完整'

    if linear:
        print('Start: Solving (isotropic) linearized Eliashberg equation with solver = lapack')
        print(f'For the first Temp. {t:.2f} K')
        print(f'Total number of frequency points nsiw({itemp}) = {nf}')
        print('Temp. Max. nsiw wscut Nr. of iters')
        rho=1.2 if t<boundary else .8
        cut=(2*nf+1)*math.pi*kb*t
        print(f'{t:.2f} {rho:.7f} {nf} {cut:.4f} 1')
        print('Finish: Solving (isotropic) linearized Eliashberg equation')
    else:
        print(f'temp({itemp}) = {t:.5f} K')
        print('Solve '+('isotropic' if iso else 'anisotropic')+' Eliashberg equations on imaginary-axis')
        print(f'Total number of frequency points nsiw({itemp}) = {nf}')
        d=2.0 if t<boundary else 1e-6
        print('iter ethr znormi deltai [meV]')
        print(f'1 1e-2 1.5 {d}')
        print(f'2 1e-10 1.5 {d}')
        fault=(pathlib.Path(__file__).resolve().parent/'gap-fault')
        fault=fault.read_text().strip() if fault.exists() else ''
        print('Convergence was not reached' if fault=='unconverged' else 'Convergence was reached in nsiter = 2')
        name=prefix+'.imag_'+('iso' if iso else 'aniso')+f'_{t:06.2f}'
        with open(name,'w') as f:
            f.write('w [eV] znorm(w) delta(w) [eV]\n' if iso else '# w [eV] Enk-Ef [eV] znorm(w) delta(w) [eV]\n')
            for n in range(nf):
                w=(2*n+1)*math.pi*kb*t
                for e in ([None] if iso else energies):
                    f.write(f'{w:.10e} '+('' if e is None else f'{e:.10e} ')+f'1.5 {d/1000:.10e}\n')
    if not linear:
        if fault=='missing':pathlib.Path(name).unlink()
        if fault=='nan':pathlib.Path(name).write_text(pathlib.Path(name).read_text().replace('1.5 ', 'NaN '))
        if fault=='no-ending':sys.exit(0)
    if not linear and fault=='unconverged':break
print('Total program execution')
print('EPW : 0.01s CPU 0.02s WALL')
