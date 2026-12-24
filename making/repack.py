# puts new or changed pieces into cinema.pack without making the rest again: repack.py PACK name=file ...
import sys,json,struct,zlib
p=sys.argv[1]; b=open(p,'rb').read(); n=struct.unpack('<I',b[4:8])[0]; j=json.loads(b[8:8+n]); base=8+n; E={k:(b[base+o:base+o+l],raw) for k,(o,l,raw) in j.items()}
for a in sys.argv[2:]:
    k,f=a.split('=',1)
    if not f: E.pop(k,None); continue
    d=open(f,'rb').read(); pic=d[:4]==b'\x89PNG' or d[:2]==b'\xff\xd8' or d[:4]==b'RIFF'
    z=d if pic else zlib.compress(d,9); E[k]=(d,0) if pic or len(z)>len(d)*.97 else (z,len(d))
idx={}; o=0; out=[]
for k,(d,raw) in E.items(): idx[k]=[o,len(d),raw]; out.append(d); o+=len(d)
h=json.dumps(idx,separators=(',',':')).encode(); h+=b' '*(-len(h)%4); open(p,'wb').write(b'MDNT'+struct.pack('<I',len(h))+h+b''.join(out)); print(len(E),'pieces',round((8+len(h)+o)/1e6,1),'MB')
