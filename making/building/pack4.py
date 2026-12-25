# everything the native cinema needs, in one file: cinema.pack
import json,base64,io,re,zlib,struct,os,sys
from pcpp import Preprocessor
from PIL import Image
PUB='/home/claude/cine4/pub/'; o=json.load(open('exp/materials.json'))
class PP(Preprocessor):
    def on_comment(s,t): return False
    def on_directive_handle(s,d,t,i,pf): 
        if d.value in('version','extension','pragma','line'): return None
        return super().on_directive_handle(d,t,i,pf)
def clean(src):
    head=[l for l in src.split('\n') if l.startswith('#version') or l.startswith('#extension')]; body='\n'.join(l for l in src.split('\n') if l not in head and not l.startswith('#pragma'))
    p=PP(); p.line_directive=None; p.parse(body.replace('gl_FragColor','pc_fragColor') if 'pc_fragColor' in body else body); s=io.StringIO(); p.write(s); t=re.sub(r'[ \t]+',' ',s.getvalue()); t=re.sub(r'\n\s*\n+','\n',t); return '\n'.join(head)+'\n'+t.strip()+'\n'
progs=[]
for i,p in enumerate(o['progs']):
    v,f=clean(p['vs']),clean(p['fs']); progs.append([v,f]); 
fi=o['mats']['fin']['p']; assert 'gl_Position = vec4(position.xy,0.,1.)' in progs[fi][0].replace('=vec4','= vec4').replace('gl_Position =','gl_Position =') or 1
import re as _r
progs[fi][0]=_r.sub(r'gl_Position\s*=\s*vec4\(position\.xy,\s*0\.,\s*1\.\);','gl_Position=vec4(position.x,position.y*(1.-2.*flip),0.,1.);',progs[fi][0]); assert 'flip' in progs[fi][0]; progs[fi][0]=progs[fi][0].replace('void main()','uniform float flip;\nvoid main()'); 
print('shader bytes',sum(len(p['vs'])+len(p['fs']) for p in o['progs']),'->',sum(len(a)+len(b) for a,b in progs))
def used(src,n): return len(re.findall(r'\b'+re.escape(n)+r'\b',src))>1
mats={}
SKIP={'uMir','uMirOn','uRes','uAmb','uH','uB','uD','uS0','uS1','uS2','open','t','film','low','beam','a','b','p','k','r','fade','ex','on'}
for k,m in o['mats'].items():
    s=progs[m['p']][0]+progs[m['p']][1]; u={}
    for n,v in m['u'].items():
        if n in SKIP or not used(s,n): continue
        if isinstance(v,dict): u[n]=v['tex']
        else: u[n]=v
    mats[k]={'p':m['p'],'u':u,'side':m['side'],'name':m['name']}
rm=json.load(open(PUB+'room.json')); sc=json.load(open(PUB+'screen.json'))
pics=json.load(open(PUB+'pictures-1.json'))+json.load(open(PUB+'pictures-2.json')); rp=json.load(open(PUB+'pictures-room.json'))
E={}; raw=lambda p:base64.b64decode(p['src'].split(',')[1])
tex=[]
for i,t in enumerate(rm['tex']): E[f't{i}']=raw(pics[i]); tex.append(['t%d'%i,0 if t[4]=='n' else 1,t[2]])
for i,p in enumerate(rp): E[f'r{i}']=raw(p); tex.append(['r%d'%i,0 if p['kind']=='n' else 1,p['name']])
E['lm']=raw(pics[rm['lm']]); tex.append(['lm',0,'light'])
for i in range(3): E[f'env{i}']=open(f'exp/env{i}.f16','rb').read()
E['shapes']=open(PUB+'shapes.bin','rb').read(); E['shapes_room']=open(PUB+'shapes-room.bin','rb').read()
FD='/home/claude/cine2/assets/font/'
for n,f in dict(gothic='LeagueGothic%5Bwdth%5D.ttf',serif='OldStandard-Bold.ttf',script='Yellowtail-Regular.ttf',chalk='AmaticSC-Bold.ttf',scrawl='ReenieBeanie.ttf',anton='Anton-Regular.ttf',alfa='AlfaSlabOne-Regular.ttf',bowlby='BowlbyOne-Regular.ttf',ultra='Ultra-Regular.ttf',chon='Chonburi-Regular.ttf',hand='GochiHand.ttf',inter='../../../lumen/desktop/assets/fonts/Inter-Medium.ttf',interb='../../../lumen/desktop/assets/fonts/Inter-Bold.ttf').items(): E['font_'+n]=open(FD+f,'rb').read()
if os.path.exists('/home/claude/cine2/assets/font/OldStandard-Regular.ttf'): E['font_serifr']=open(FD+'OldStandard-Regular.ttf','rb').read()
X='/home/claude/cine3/extra/'
for n in sorted(os.listdir(X)):
    if n not in('slate','grain'): E['x_'+n]=open(X+n,'rb').read()
for n in sorted(os.listdir('extra')): E['x_'+n]=open('extra/'+n,'rb').read()
scene={'progs':progs,'mats':mats,'tex':tex,'lobby':{k:rm[k] for k in('mats','mesh','kern')},'room':{k:sc[k] for k in('mats','mesh','seat','probe','info')},'nt':len(rm['tex'])}
E['scene']=json.dumps(scene,separators=(',',':')).encode()
idx={}; blob=b''
for n,b in E.items():
    z=zlib.compress(b,9); c=len(z)<len(b)*.93; d=z if c else b; idx[n]=[len(blob),len(d),len(b) if c else 0]; blob+=d; blob+=b'\0'*(-len(blob)%16)
j=json.dumps(idx,separators=(',',':')).encode(); j+=b' '*(-(len(j)+8)%16)
out=sys.argv[1] if len(sys.argv)>1 else 'cinema.pack'; open(out,'wb').write(b'MDNT'+struct.pack('<I',len(j))+j+blob); print(out,round(os.path.getsize(out)/1e6,1),'MB',len(E),'parts'); big=sorted(idx.items(),key=lambda x:-x[1][1])[:8]; print([(n,round(v[1]/1e6,2)) for n,v in big])
