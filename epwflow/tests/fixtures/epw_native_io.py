#!/usr/bin/python3
"""独立进程协议替身；仅检验原生布局和执行顺序，不作为科学参考。"""
# 能力门的测试标记，仅用于 IO 契约：dis_proj_min dis_proj_max dis_froz_proj
import json, math, re, struct, sys
from functools import reduce
from operator import mul
def product(v):return reduce(mul,v,1)
from pathlib import Path
import xml.etree.ElementTree as ET
ROOT=Path(__file__).resolve().parent
assert sys.argv[1]=='--io-contract', 'Program.args 未传递'
text=Path(sys.argv[sys.argv.index('-inp')+1]).read_text() if '-inp' in sys.argv else sys.stdin.read()
def value(name):
    return re.search(r'(?m)^\s*'+re.escape(name)+r"\s*=\s*('(?:[^']|'')*'|[^\n]+)",text).group(1).strip().strip("'")
def window_min():
    # 部署 EPW 5.9 忽略 namelist 下界；write_winfil 随后逐行写出 wdata。
    extra=re.findall(r"(?m)^\s*wdata\(\d+\)\s*=\s*'dis_win_min\s*=\s*([^']+)'",text)
    assert len(extra)<=1, '外窗下界重复'
    return extra[0] if extra else value('dis_win_min')
prefix=value('prefix');out=Path(value('outdir'));n=int(value('nbndsub'))
# EPW readin 在检查 band_plot/elph 之前也会打开所有声明的点文件。
for name in ['filkf', 'filqf']:
    match=re.search(r"(?m)^\s*"+name+r"\s*=\s*'([^']*)'",text)
    if match and match.group(1).strip():
        assert Path(match.group(1)).is_file(), 'readin: opening file '+match.group(1)
mode=(ROOT/'epw-failure').read_text().strip() if (ROOT/'epw-failure').exists() else ''
HA=27.211386245988;RY=13.605693122994
coarse=value('epwread')=='.false.'
reread=not coarse and 'band_plot = .true.' in text
if reread and (ROOT/'comparison-failure').exists() and (ROOT/'comparison-failure').read_text().strip() == 'epw':
    print('Error in routine comparison EPW fixture'); sys.exit(2)
with (ROOT/'epw-calls').open('a') as f:f.write(('coarse' if coarse else 'reread' if reread else 'fine')+' '+str(Path.cwd())+'\n')
def integer(v):return struct.pack('<'+'i'*len(v),*v)
def real(v):return struct.pack('<'+'d'*len(v),*v)
def bands(name, points, vals):
    Path(name).write_text(f'&plot nbnd= {len(vals)}, nks= {len(points)} /\n'+''.join(' '.join(map(str,q))+'\n'+' '.join(map(str,vals))+'\n' for q in points))
def embedded_bands(bg):
    """模拟 W90 按倒格度量及首段间隔取点，供坐标映射契约核验。"""
    data=re.findall(r"(?m)^\s*wdata\(\d+\)\s*=\s*'([^']*)'",text)
    if 'bands_plot = true' not in data:return
    rows=data[data.index('begin kpoint_path')+1:data.index('end kpoint_path')]
    def length(a,b):return math.sqrt(sum(sum((b[i]-a[i])*bg[i][j] for i in range(3))**2 for j in range(3)))
    density=int(next(row.split('=',1)[1] for row in data if row.startswith('bands_num_points =')))
    coords=[];axis=[];labels=[];reference=None;distance=0.;previous=None
    for row in rows:
        v=row.split();a=list(map(float,v[1:4]));b=list(map(float,v[5:8]))
        size=length(a,b)
        if reference is None:reference=size
        count=int(math.floor(density*size/reference+0.5))
        assert count>0,'W90 路径分段取成零点'
        fresh=previous is None or previous[0]!=v[0] or sum((previous[1][j]-a[j])**2 for j in range(3))>1.e-6
        if fresh:
            coords.append(a);axis.append(distance)
            labels.append((v[0],len(coords),distance,a))
        for i in range(1,count+1):
            coords.append([a[j]+(b[j]-a[j])*i/count for j in range(3)])
            axis.append(distance+size*i/count)
        distance+=size
        labels.append((v[4],len(coords),distance,b));previous=(v[4],b)
    Path(prefix+'_band.kpt').write_text(str(len(coords))+'\n'+''.join(' '.join(f'{x:.6f}' for x in p)+' 1.0\n' for p in coords))
    Path(prefix+'_band.dat').write_text(''.join(''.join(f'{x:.12f} {HA*.01*b:.12f}\n' for x in axis)+'\n' for b in range(8,8+n)))
    Path(prefix+'_band.labelinfo.dat').write_text(''.join(f'{label} {index} {x} '+ ' '.join(map(str,p))+'\n' for label,index,x,p in labels))
if coarse or reread:
    if coarse and value('elph')=='.true.':
        # 原生 EPW 在粗网格到实空间变换时写出这四份诊断。
        for name in ('decay.H','decay.dynmat','decay.epmate','decay.epmatp'):
            Path(name).write_text('# R [Ang] max matrix element [Ry]\n0.0 1.0\n2.0 1.0D-2\n2.0 2.0D-2\n4.0 0.0\n')
    if coarse:
        # 实际 EPW 在写完粗矩阵后仍加载插值网格，不能靠替身放过缺失网格。
        if value('elph')=='.true.' and not re.search(r'(?m)^\s*interpolate\s*=\s*\.false\.',text):
            for axis in (1,2,3):
                assert int(value('nkf'+str(axis)))==int(value('nk'+str(axis)))>0, '粗阶段缺少同源 NSCF k 网格'
                assert int(value('nqf'+str(axis)))==int(value('nq'+str(axis)))>0, '粗阶段缺少同源 PH q 网格'
        assert (out/(prefix+'.save')/'charge-density.dat').read_bytes()==b'fixture-density'
        assert (Path(value('dvscf_dir'))/(prefix+'.dvscf_q2')).is_file(), 'PH 未交付'
    else:
        assert not (out/(prefix+'.save')).exists(), '重读不需要 QE 保存树'
        assert value('wannierize')=='.false.' and 'dis_froz_max' not in text
    if coarse:
        mesh_xml=out/(prefix+'.save')/'data-file-schema.xml'
    else:
        candidates=[parent/'nscf/out'/(prefix+'.save')/'data-file-schema.xml' for parent in Path.cwd().parents]
        # 独立重读单测把目标放在科学目录之外；仍只允许同一 fixture 的原 run。
        candidates.append(ROOT/'run/nscf/out'/(prefix+'.save')/'data-file-schema.xml')
        candidates={p.resolve() for p in candidates if p.is_file()}
        assert len(candidates)==1, '重读须来自唯一 fixture 科学目录的 NSCF'
        mesh_xml=next(iter(candidates))
    xml=ET.parse(mesh_xml).getroot()
    kpoints=[[float(x) for x in node.text.split()] for node in xml.findall('output/band_structure/ks_energies/k_point')]
    coarse_nk=len(kpoints)
    bg=[[float(x) for x in xml.find('output/basis_set/reciprocal_lattice/b'+str(i)).text.split()] for i in (1,2,3)]
    if coarse and 'elph = .false.' in text:embedded_bands(bg)
    def cart(c):return [sum(c[i]*bg[i][j] for i in range(3)) for j in range(3)]
    if reread:
        kpoints=[cart(list(map(float,l.split()[:3]))) for l in Path('kpoints.dat').read_text().splitlines()[1:]]
        qcr=[list(map(float,l.split()[:3])) for l in Path('qpoints.dat').read_text().splitlines()[1:]]
        qpoints=list(map(cart,qcr))
        # 模拟 EPW qwindow：filqf 已提供实际 q 点，selecqread=false 时由原生程序写出选择表。
        assert value('selecqread') == '.false.', '第 6 步必须让 EPW 生成 selecq.fmt'
        selected=len(qpoints)
        Path('selecq.fmt').write_text(f'{selected}\n{selected}\n'+' '.join(map(str,range(1,selected+1)))+'\n')
    modes=6
    if coarse:
        Path('epwdata.fmt').write_text('0.2\n'+f'{n} 1 {modes} 1 1\n'+'0\n'*27+'(0,0)\n'*(n*n+modes*modes))
        Path('crystal.fmt').write_text('2\n6\n2 0\n'+' '.join(map(str,[1.,0.,0.,0.,1.,0.,0.,0.,1.]))+'\n'+' '.join(str(x) for row in bg for x in row)+'\n1\n1\n')
        Path('wigner.fmt').write_text('1 1 1 1 1\n'+('0 0 0 0\n1\n')*3)
        Path('vmedata.fmt').write_text('(0,0)\n'*(6*n*n));Path('dmedata.fmt').write_text('(0,0)\n'*(3*n*n))
        (out/(prefix+'.epmatwp')).write_bytes(real([0.]*(2*n*n*modes)))
        if mode=='coarse-truncated':(out/(prefix+'.epmatwp')).write_bytes(b'broken')
    wout='Using band disentanglement : T\n<<< Disentanglement convergence criteria satisfied >>>\nCycle: 14\n<<< Wannierisation convergence criteria satisfied >>>\nFinal State\n'
    wout+=''.join(f'WF centre and spread {i} ( 0 0 0 ) 1.25\n' for i in range(1,n+1))
    if coarse and value('wannierize')=='.true.':
        lower=window_min()
        if mode=='coarse-window':lower=str(float(lower)+0.02)
        wout+=f'| Outer: {lower} to {value("dis_win_max")} (eV)\n'
        if mode!='coarse-window-missing':
            wout+=f'| Inner: {value("dis_froz_min")} to {value("dis_froz_max")} (eV)\n'
    if coarse and value('wannierize')=='.true.': Path(prefix+'.wout').write_text(wout)
    kept=list(range(8,17));nk=coarse_nk
    if coarse and value('wannierize')=='.true.': Path(prefix+'.ukk').write_text('9 7\n'+'\n'.join(map(str,kept))+'\n'+'(0,0)\n'*(9*n*nk)+'T\n'*(9*nk)+'T\n'*7+'F\n'*9+'0 0 0\n'*n)
    if mode=='coarse-ukk':Path(prefix+'.ukk').write_text('9 7\n8\n')
    if reread:bands('band.eig',kpoints,[HA*.01*i+(0.1 if mode=='large-difference' else 0) for i in range(8,13)])
    if reread:bands('phband.freq',qpoints,[100/8.065543937+(20 if mode=='large-difference' else 0)]*6)
    if reread and (ROOT/'bad-path-frequencies').exists():
        lines=Path('phband.freq').read_text().splitlines()
        row=lines[2].split(); row[0]='NaN'; lines[2]=' '.join(row)
        Path('phband.freq').write_text('\n'.join(lines)+'\n')
else:
    config=ROOT/'input.toml'
    stage=re.search(r'(?s)\[stages\."7\.epw-fine"\.epw\.INPUTEPW\](.*?)(?:\n\[|$)',config.read_text()) if config.is_file() else None
    expected_temperature=float(re.search(r'(?m)^temps\s*=\s*\[\s*([-+0-9.eE]+)',stage.group(1)).group(1)) if stage else 5.
    assert value('nstemp')=='1' and float(value('temps(1)'))==expected_temperature, '未显式采用第 7 步自身温度，EPW 会默认 300 K'
    assert Path(prefix+'.ukk').is_file(), 'epwread 仍须 loadbm 读取原 ukk'
    if mode=='fine-require-wigner':
        assert Path('wigner.fmt').read_text().splitlines()[0]=='1 1 1 1 1', 'EPW 6.1 重启必须读取配套 WS 数据'
    assert Path('epwdata.fmt').exists() and (out/(prefix+'.epmatwp')).stat().st_size==16*n*n*6
    assert not Path('save').exists(), '细网格应重读粗网格，无需复制响应势'
    assert not Path('selecq.fmt').exists(), '不能复用粗网格验证点选择'
    if mode=='fine-exit' or (mode=='fine-second-exit' and Path.cwd().name=='smearing-0002'):print('fine failed evidence');sys.exit(17)
    matrix=out/(prefix+'.ephmat');matrix.mkdir()
    grid=[int(value('nkf'+str(i))) for i in (1,2,3)];qgrid=[int(value('nqf'+str(i))) for i in (1,2,3)]
    e=integer([2,*grid,2,n])+real([0.2,0.2,2.,float(value('degaussw'))/RY,float(value('fsthick'))/RY])
    for k in (1,2):e+=real([.5,0,0,0])+integer([k,k])+real([.2]*n)
    (matrix/'egnv').write_bytes(e)
    nq=product(qgrid);freq=integer([nq,*qgrid,6])
    for a in range(qgrid[0]):
        for b in range(qgrid[1]):
            for c in range(qgrid[2]):
                freq+=real([a/qgrid[0],b/qgrid[1],c/qgrid[2],.001,.002,.003,.004,.005,.006])
    (matrix/'freq').write_bytes(freq);(matrix/'npool').write_bytes(integer([1]));(matrix/'ikmap').write_bytes(integer([1]*(2*product(grid))))
    (matrix/'ephmat1').write_bytes(integer([1,2])+real([.001]))
    if mode=='fine-truncated':(matrix/'ephmat1').write_bytes(integer([1,2]))
    selected=nq-1
    Path('restart.fmt').write_text(str(selected)+'\n0\n0\n1\n1\n0\n')
    Path('selecq.fmt').write_text(f'{selected}\n{nq}\n'+ ' '.join(map(str,range(1,selected+1)))+'\n')
    if mode.startswith('fine-61'):
        (matrix/'npool').unlink();Path('restart.fmt').unlink()
        pools=2 if mode=='fine-61-pools' else 1
        images=2 if mode=='fine-61-images' else 1
        (matrix/'ephmat1').write_bytes(integer([1,2])+real([.001,.002]))
        (matrix/'restart_0.fmt').write_text(f'{selected}\n0\n0\n{pools}\n{images}\n2\n0\n')
        if mode=='fine-61-truncated':(matrix/'ephmat1').write_bytes(integer([1,2]))
        if mode=='fine-61-missing':(matrix/'ephmat1').unlink()
    if mode=='fine-selection':Path('selecq.fmt').write_text(f'{selected}\n{nq+1}\n'+ ' '.join(map(str,range(1,selected+1)))+'\n')
    scale=float(value('degaussq'))
    samples=int(value('nqstep'))
    a2f='w[meV] a2f and integrated 2*a2f/w for 1 smearing values\n'
    for i in range(1,samples+1):a2f+=f'{i} {i*scale} {2*i*scale}\n'
    a2f+=f'Integrated el-ph coupling\n # {2*samples*scale}\nSummed el-ph coupling {2*samples*scale}\n'
    Path(prefix+'.a2f').write_text(a2f)
print(f'Program EPW v.5.9 starts\nibndmin = 1 ebndmin = -1.0 eV\nibndmax = {n} ebndmax = 1.0 eV\nTotal program execution\nEPW : 1s CPU 2s WALL')
