#!/usr/bin/python3
"""实际 QE 文件层级的独立进程替身；不计算物理量或产生科学参考。"""
import math, re, struct, sys, shutil
from pathlib import Path
import xml.etree.ElementTree as ET
ROOT = Path(__file__).resolve().parent
kind, *args = sys.argv[1:]
text = Path(args[args.index('-inp')+1]).read_text() if '-inp' in args else sys.stdin.read()
text='\n'.join(line for line in text.splitlines() if not line.lstrip().startswith('!'))+'\n'
def value(name, default=None):
    m = re.search(r'\b'+name+r"\s*=\s*('(?:[^']|'')*'|[^,\n]+)", text, re.I)
    return m.group(1).strip().strip("'") if m else default
def matrix_records(source):
    for node in source.iter():
        if not node.tag.startswith('PHI.'): continue
        assert node.text.startswith('\n'), 'QE READ starts on the record after the opening tag'
        lines=[line for line in node.text.splitlines() if line.strip()]
        assert len(lines)==9 and all(len(line.split())==2 for line in lines)
        assert all(math.isfinite(float(v)) for line in lines for v in line.split())
if kind in ('q2r', 'matdyn'):
    with (ROOT/'scientific-calls').open('a') as f: f.write(kind+'\n')
    if (ROOT/'comparison-failure').exists() and (ROOT/'comparison-failure').read_text().strip() == kind:
        print('Error in routine comparison fixture'); sys.exit(2)
    if kind == 'q2r' and (ROOT/'post-failure').exists():
        print('Error in routine fixture'); sys.exit(2)
    if kind == 'q2r':
        grid_file = Path(value('fildyn').replace('.dyn.xml', '.dyn0'))
        if grid_file.is_file():
            grid_lines = grid_file.read_text().splitlines()
            assert len(grid_lines) >= 2 and len(grid_lines[0].split()) == 3
            assert len(grid_lines) >= int(grid_lines[1]) + 2
            for path in Path.cwd().glob('*.dyn*.xml'): matrix_records(ET.parse(path).getroot())
        else:
            cards=text.split('/\n',1)[1].strip().splitlines()
            assert len(cards[0].split())==3 and len(cards[2:])==int(cards[1])
            for name in cards[2:]:
                path=Path(name+'.xml'); assert path.is_file(); matrix_records(ET.parse(path).getroot())
        target = Path(value('flfrc'))
        if value('fildyn').endswith('.xml'): target=Path(str(target)+'.xml')
        target.write_text('fixture force constants')
    else:
        force = Path(value('flfrc'))
        assert force.is_file()
        prefix = force.name.split('.fc')[0]
        if Path('matdyn.in').exists():
            nat = int(ET.parse(next(iter(list(Path.cwd().glob('*.dyn*.xml'))+list(Path.cwd().glob('save/*.dyn_q*.xml'))+list(Path.cwd().parent.glob('force-constants/*.dyn*.xml'))))).getroot().find('GEOMETRY_INFO/NUMBER_OF_ATOMS').text)
            assert value('asr') == 'no' and value('amass\\(1\\)') is not None
        else:
            nat = int(ET.parse(next(iter(list(Path.cwd().glob('save/*.dyn_q*.xml'))+list(Path.cwd().glob('*.dyn*.xml'))))).getroot().find('GEOMETRY_INFO/NUMBER_OF_ATOMS').text)
        if value('fldos'):
            Path(value('fldos')).write_text(''.join(str(i)+' '+str(nat*.1)+' '+' '.join(['0.1']*nat)+'\n' for i in range(3)))
        else:
            tail = text.split('/\n', 1)[1].strip().splitlines()
            nodes = [list(map(float, line.split())) for line in tail[1:1+int(tail[0])]]
            points = []
            if value('q_in_band_form') == '.false.':
                points = nodes
            else:
                for a,b in zip(nodes,nodes[1:]):
                    n = int(a[3])
                    points.extend([[a[j]+(b[j]-a[j])*i/n for j in range(3)] for i in range(n)])
                points.append(nodes[-1][:3])
            explicit_path = value('q_in_band_form') == '.false.'
            # QE 7.4.1 显式路径的 wq 未初始化；原生固定宽度会把星号紧接第三坐标。
            records=[]
            for p in points:
                coords = ' '*10+''.join(f'{x:10.6f}' for x in p[:3])+'**********' if explicit_path else ' '.join(map(str,p))+' 0'
                freq=['100']*(3*nat)
                if explicit_path and (ROOT/'bad-path-frequencies').exists(): freq[0]='NaN'
                records.append(coords+'\n'+' '.join(freq)+'\n')
            Path(value('flfrq')).write_text('&plot nbnd='+str(3*nat)+', nks='+str(len(points))+' /\n'+''.join(records))
    print('JOB DONE.'); sys.exit(0)
prefix = value('prefix')
out = Path(value('outdir'))
save = out/(prefix+'.save')
mode = (ROOT/'fixture-failure').read_text().strip() if (ROOT/'fixture-failure').exists() else ''
with (ROOT/'scientific-calls').open('a') as f: f.write(kind+'\n')
def dot(a,b): return sum(x*y for x,y in zip(a,b))
def cross(a,b): return [a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]]
def s(v): return ' '.join(format(x,'.17e') for x in v)
BOHR=.529177210903
if kind=='pw':
    species = re.search(r'ATOMIC_SPECIES\s*\n(.*?)ATOMIC_POSITIONS', text, re.S).group(1)
    for line in species.strip().splitlines():
        _, _, pseudo = line.split(None, 2)
        # QE atom_pfile 为 80 字节；列表定向读取要求引用含斜杠的字符串。
        if pseudo.startswith("'"):
            assert pseudo.endswith("'")
            pseudo = pseudo[1:-1].replace("''", "'")
        else:
            assert '/' not in pseudo, 'unquoted pseudopotential path'
        assert len(pseudo.encode()) <= 80, 'QE pseudopotential filename exceeds 80 bytes'
        assert (Path(value('pseudo_dir', './'))/pseudo).is_file()
    cell = re.search(r'CELL_PARAMETERS[^\n]*\n([^\n]+)\n([^\n]+)\n([^\n]+)', text, re.I)
    lattice = [[float(x)/BOHR for x in cell.group(i).split()] for i in (1,2,3)]
    alat = math.sqrt(dot(lattice[0],lattice[0]))
    vol=dot(lattice[0],cross(lattice[1],lattice[2]))
    bg=[[alat*x/vol for x in cross(lattice[(i+1)%3],lattice[(i+2)%3])] for i in range(3)]
    at_block=re.search(r'ATOMIC_POSITIONS[^\n]*\n((?:\s*[A-Z][a-z]?\s+[^\n]+\n)+)',text)
    atoms=[]
    for line in at_block.group(1).splitlines():
        name,*xyz=line.split();xyz=list(map(float,xyz[:3])); atoms.append((name,[sum(xyz[i]*lattice[i][j] for i in range(3)) for j in range(3)]))
    nscf=value('calculation') in ('nscf','bands')
    points=[[0.,0.,0.,1.]];bands=2
    epc_dense=value('la2F')=='.true.'
    if nscf:
        assert (save/'charge-density.dat').read_bytes()==b'fixture-density', 'NSCF 未收到 SCF 电荷'
        block=re.search(r'K_POINTS\s+crystal\s*\n\s*(\d+)\s*\n(.*)',text,re.S|re.I)
        if epc_dense:
            grid=list(map(int,re.search(r'K_POINTS\s+automatic\s*\n([^\n]+)',text,re.I).group(1).split()[:3]))
            points=[[i/grid[0],j/grid[1],k/grid[2],1/math.prod(grid)] for i in range(grid[0]) for j in range(grid[1]) for k in range(grid[2])]
        else:
            points=[list(map(float,l.split())) for l in block.group(2).splitlines()[:int(block.group(1))]]
        bands=int(value('nbnd'))
        if mode=='duplicate_k':points[-1]=points[0]
        if mode=='extra_k':points += [[.125,.125,i/16,points[0][3]] for i in range(4)]
        if mode=='missing_k':points.pop()
        if mode=='reorder_k':points[0],points[1]=points[1],points[0]
        if mode=='unequal_weight':points[-1][3] *= 2
        if mode=='off_grid':points[-1][0] += .01
    elif (ROOT/'scf-k-count').exists():
        points=[[0.,0.,0.,1/16]]*16
    save.mkdir(parents=True,exist_ok=True)
    root=ET.Element('espresso'); output=ET.SubElement(root,'output')
    atomic_species=ET.SubElement(output,'atomic_species')
    for line in species.strip().splitlines():
        name, mass, pseudo=line.split(None,2)
        pseudo=pseudo.strip("'").replace("''", "'")
        entry=ET.SubElement(atomic_species,'species',name=name)
        ET.SubElement(entry,'pseudo_file').text=pseudo
        ET.SubElement(entry,'mass').text=mass
        shutil.copyfile(Path(value('pseudo_dir', './'))/pseudo, save/pseudo)
    conv=ET.SubElement(output,'convergence_info');ET.SubElement(conv,'convergence_achieved').text='true'
    structure=ET.SubElement(output,'atomic_structure',nat=str(len(atoms)),alat=str(alat))
    pos=ET.SubElement(structure,'atomic_positions')
    for name,xyz in atoms:ET.SubElement(pos,'atom',name=name).text=s(xyz)
    lat=ET.SubElement(structure,'cell')
    for i,row in enumerate(lattice,1):ET.SubElement(lat,'a'+str(i)).text=s(row)
    basis=ET.SubElement(output,'basis_set');dense=ET.SubElement(basis,'fft_grid',nr1='2',nr2='2',nr3='2');smooth=ET.SubElement(basis,'fft_smooth',nr1='2',nr2='2',nr3='2');rec=ET.SubElement(basis,'reciprocal_lattice')
    if nscf and mode=='fft_dense':dense.set('nr2','3')
    if nscf and mode=='fft_smooth':smooth.set('nr2','3')
    if nscf and mode=='missing_fft_smooth':basis.remove(smooth)
    for i,row in enumerate(bg,1):ET.SubElement(rec,'b'+str(i)).text=s(row)
    energy=ET.SubElement(output,'total_energy');ET.SubElement(energy,'etot').text='-4' if mode=='energy' else '-5'
    band=ET.SubElement(output,'band_structure')
    for flag in ['lsda','noncolin','spinorbit']:ET.SubElement(band,flag).text='false'
    for name,v in [('nbnd',bands),('nks',len(points)),('fermi_energy',.1)]:ET.SubElement(band,name).text=str(v)
    if nscf and mode=='inconsistent_nks':band.find('nks').text=str(len(points)+1)
    for i,(x,y,z,w) in enumerate(points,1):
        cart=[x*bg[0][j]+y*bg[1][j]+z*bg[2][j] for j in range(3)]
        ks=ET.SubElement(band,'ks_energies');ET.SubElement(ks,'k_point',weight=str(w)).text=s(cart)
        ET.SubElement(ks,'eigenvalues',size=str(bands)).text=s([.01*j for j in range(bands)])
        (save/('wfc'+str(i)+'.dat')).write_bytes(b'fixture-wfc')
    if mode=='missing_wfc' and nscf:(save/('wfc'+str(len(points))+'.dat')).unlink()
    ET.ElementTree(root).write(save/'data-file-schema.xml')
    if epc_dense:
        # 第 4 步共同电子输入的原生格式替身；数值仅供进程/I/O 契约。
        (out/(prefix+'.a2Fsave')).write_text(' '.join(map(str,[bands,len(points)]+[.1]*(bands*len(points))+[0.]*(3*len(points))+[1/len(points)]*len(points)+grid+[1])))
    (save/'charge-density.dat').write_bytes(b'fixture-density')
    if not nscf:(out/'outside-save.wfc').write_bytes(b'fixture-outside-save-wfc')
    print('convergence has been achieved\n! total energy = -10.0 Ry\nJOB DONE.')
else:
    assert (save/'charge-density.dat').read_bytes()==b'fixture-density', 'PH 未收到 SCF 电荷'
    assert (save/'wfc1.dat').read_bytes()==b'fixture-wfc', 'PH 未收到必要 SCF 波函数'
    xml=ET.parse(save/'data-file-schema.xml').getroot().find('output')
    structure=xml.find('atomic_structure');alat=float(structure.attrib['alat']);lattice=[[float(x) for x in structure.find('cell').find('a'+str(i)).text.split()] for i in (1,2,3)]
    bg=[[float(x) for x in xml.find('basis_set/reciprocal_lattice').find('b'+str(i)).text.split()] for i in (1,2,3)]
    atoms=[(a.attrib['name'],[float(x) for x in a.text.split()]) for a in structure.find('atomic_positions')]
    modes=3*len(atoms)
    is_coords=value('ldisp')=='.false.'
    grid=[int(value('nq'+str(i),'1')) for i in (1,2,3)]
    points=[[0.,0.,0.],[.5*x for x in bg[0]]]
    full_points=points
    if is_coords:points=[[float(x) for x in text.strip().splitlines()[-1].split()]]
    phsave=out/('_ph0/'+prefix+'.phsave');phsave.mkdir(parents=True,exist_ok=True)
    control=ET.Element('Root');qp=ET.SubElement(control,'Q_POINTS');ET.SubElement(qp,'NUMBER_OF_Q_POINTS').text=str(len(points));ET.SubElement(qp,'MESH_DIMENSIONS').text=' '.join(map(str,grid));ET.SubElement(qp,'Q-POINT_COORDINATES').text='\n'.join(s(q) for q in points)
    ET.ElementTree(control).write(phsave/'control_ph.xml')
    if not is_coords:
        Path(prefix+'.dyn0').write_text(' '.join(map(str,grid))+'\n2\n'+'\n'.join(s(q) for q in points)+'\n')
    if value('only_init')!='.true.':
        indices=[int(value('start_q'))] if value('start_q') else list(range(1,len(points)+1))
        for index in indices:
            q=points[index-1]
            root=ET.Element('Root');geo=ET.SubElement(root,'GEOMETRY_INFO');ET.SubElement(geo,'NUMBER_OF_ATOMS').text=str(len(atoms));ET.SubElement(geo,'AT').text=s([v/alat for row in lattice for v in row])
            species_list=list(xml.find('atomic_species'))
            for t,entry in enumerate(species_list,1):
                ET.SubElement(geo,'MASS.'+str(t)).text=entry.findtext('mass','28.0855')
            for i,(name,xyz) in enumerate(atoms,1):ET.SubElement(geo,'ATOM.'+str(i),SPECIES=name,INDEX=str(next(t for t,e in enumerate(species_list,1) if e.attrib['name']==name)),TAU=s([v/alat for v in xyz]))
            ET.SubElement(root,'NUMBER_OF_Q').text='1'
            dyn=ET.SubElement(root,'DYNAMICAL_MAT_.1');ET.SubElement(dyn,'Q_POINT').text=s([.1,0,0] if mode=='wrong_q' else q)
            for i in range(1,len(atoms)+1):
                for j in range(1,len(atoms)+1):ET.SubElement(dyn,'PHI.'+str(i)+'.'+str(j)).text='\n'+''.join('  0.0 0.0\n' for _ in range(9))+'    '
            freq=ET.SubElement(root,'FREQUENCIES_THZ_CMM1')
            for i in range(1,modes+1):
                ET.SubElement(freq,'OMEGA.'+str(i)).text=f'{100*.0299792458:.17e} 100'
                vec=[0.]*(2*modes);vec[2*(i-1)]=1.
                ET.SubElement(freq,'DISPLACEMENT.'+str(i)).text=s(vec)
            ET.ElementTree(root).write(prefix+'.dyn'+('' if is_coords else str(index))+'.xml')
            pat=ET.Element('Root');info=ET.SubElement(pat,'IRREPS_INFO');ET.SubElement(info,'QPOINT_NUMBER').text=str(index);ET.SubElement(info,'NUMBER_IRR_REP').text=str(modes)
            for m in range(modes):
                rep=ET.SubElement(info,'REPRESENTION.'+str(m+1));ET.SubElement(rep,'NUMBER_OF_PERTURBATIONS').text='1';pert=ET.SubElement(rep,'PERTURBATION.1');vec=[0.]*(2*modes);vec[2*m]=1.
                ET.SubElement(pert,'DISPLACEMENT_PATTERN').text=s(vec)
            ET.ElementTree(pat).write(phsave/('patterns.'+str(index)+'.xml'))
            dv_dir=out/'_ph0'
            if not is_coords and any(abs(x)>1e-9 for x in q):dv_dir=dv_dir/(prefix+'.q_'+str(index))
            dv_dir.mkdir(parents=True,exist_ok=True)
            data=struct.pack('<d',.001)*(8*modes*2)
            if mode=='truncated_dvscf':data=data[:-8]
            (dv_dir/(prefix+'.dvscf1')).write_bytes(data)
            if value('electron_phonon')=='interpolated':
                elph=Path('elph_dir');elph.mkdir(exist_ok=True)
                ns=10;w2=(100/109737.3156816)**2;sigmas=[.02*(i+1) for i in range(ns)]
                records=[f'{q[0]:14.6f}{q[1]:14.6f}{q[2]:14.6f}{ns:6d}{modes:6d}',s([w2]*modes)]
                for sigma in sigmas:
                    records += [f'     Gaussian Broadening: {sigma:7.3f} Ry, ngauss={0:4d}',f'     DOS ={1.:10.6f} states/spin/Ry/Unit Cell at Ef={1.:10.6f} eV']
                    records += [f'     lambda({i:5d})={.2:8.4f}   gamma={1.:8.2f} GHz' for i in range(1,modes+1)]
                (elph/f'elph.inp_lambda.{index}').write_text('\n'.join(records)+'\n')
                masses={sp.attrib['name']:float(sp.findtext('mass','28.0855')) for sp in xml.find('atomic_species')}
                # 这里只构造自洽的 I/O 矩阵；真实物理验收使用原生 MgB2。
                atomic_masses=[]
                for name,_ in atoms:
                    atomic_masses.append(masses[name])
                stars=1 if all(abs(v)<1e-9 for v in q) else math.prod(grid if not is_coords else [2,2,2])-1
                for isig,sigma in enumerate(sigmas,51):
                    rows=[f'{sigma} {1/13.605693122994} 1.0',str(stars)]
                    for _ in range(stars):
                        rows += ['', 'Dynamical Matrix in cartesian axes','',f'q = ( {q[0]} {q[1]} {q[2]} )','']
                        for a in range(len(atoms)):
                            for b in range(len(atoms)):
                                rows.append(f'{a+1} {b+1}')
                                for i in range(3):
                                    values=[]
                                    for j in range(3):
                                        g=2*.2*w2*atomic_masses[a]*(1.66053906660e-27/9.1093837015e-31/2) if a==b and i==j else 0.
                                        values += [g,0.]
                                    rows.append(' '.join(f'{v:.8f}' for v in values))
                    (elph/f'a2Fq2r.{isig}.{index}').write_text('\n'.join(rows)+'\n')
    # 修改独立副本，测试必须证明快照与其他任务保存树没有被更改。
    (save/'stage-local-marker').write_text(str(Path.cwd()))
    print('JOB DONE.')
