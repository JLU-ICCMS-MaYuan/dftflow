#!/usr/bin/python3
"""lambda.x 标准输入和文件格式替身；不用于任何科学验收。"""
from pathlib import Path
import sys,re
text=sys.stdin.read().splitlines();emax=float(text[0].split()[0]);n=int(text[1])
weights=[float(r.split()[3]) for r in text[2:2+n]]
files=[Path(r.split('!')[0].strip()) for r in text[2+n:2+2*n]]
mu=float(text[2+2*n]);direct=None;sigmas=None
for weight,path in zip(weights,files):
    source=path.read_text();values=[float(x) for x in re.findall(r'lambda\(\s*\d+\)\s*=\s*([\d.Ee+\-]+)',source)]
    sigmas=[float(x) for x in re.findall(r'Gaussian Broadening:\s*([\d.Ee+\-]+)',source)]
    modes=len(values)//len(sigmas)
    if direct is None:direct=[0.]*len(sigmas)
    for i in range(len(sigmas)):direct[i]+=sum(values[i*modes:(i+1)*modes])*weight/sum(weights)
Path('lambda.dat').write_text('# degauss lambda integral omega DOS\n'+''.join(f'{s:.3f} {l:.6f} {l:.6f} 100.000 1.000000\n' for s,l in zip(sigmas,direct)))
print('lambda        omega_log          T_c')
for value in direct:print(f'{value:10.5f}     {100.:9.3f}          {10.:9.3f}')
Path('alpha2F.dat').write_text('# E(THz) fixture\n'+''.join(f'{i*emax/1999:.7f} '+ ' '.join('0.10000' for _ in sigmas)+'\n' for i in range(2000)))
