# what export4 wrote, cut into what the page (and the pack) read: shapes without the pictures, pictures in two files
import json,base64
W='/home/claude/cine4/web/'; P='/home/claude/cine4/pub/'; m=json.load(open(W+'room.json')); b=open(W+'room.bin','rb').read()
pics=[b[t[0]:t[0]+t[1]] for t in m['tex']]; ts=[(t[0],t[0]+t[1]) for t in m['tex']]; lm=m['lm']
j=lambda x:x if isinstance(x,int) else x[0]
# how long the light's picture is: a webp says so itself
import struct; n=struct.unpack('<I',b[j(lm)+4:j(lm)+8])[0]+8; ts.append((j(lm),j(lm)+n)); pics.append(b[j(lm):j(lm)+n]); ts.sort()
out=bytearray(); mp=[]; pos=0
for a,e in ts+[(len(b),len(b))]:
    s=pos+(-pos%8)
    if a>s:
        while len(out)%8: out.append(0)
        mp.append((s,a,len(out)-s)); out+=b[s:a]
    pos=max(pos,e)
def f(v):
    for a,e,d in mp:
        if a<=v<e: return v+d
    raise SystemExit('lost %d'%v)
for g in m['mesh']:
    for k in 'pnuilc':
        if k in g: g[k]=f(g[k])
for g in m['kern']['geo']:
    for k in(1,2,4): g[k]=f(g[k])
m['lm']=len(m['tex']); m['tex']=[['',0,t[2],t[3],t[4]] for t in m['tex']]; m['size']=len(out); open(P+'shapes.bin','wb').write(out); json.dump(m,open(P+'room.json','w'),separators=(',',':'))
L=[json.dumps({'name':str(i),'src':'data:image/webp;base64,'+base64.b64encode(p).decode()}) for i,p in enumerate(pics)]; h=len(L)//2
for k,q in((1,L[:h]),(2,L[h:])): open(P+f'pictures-{k}.json','w').write('['+',\n'.join(q)+']')
print('shapes',len(out)/1e6,'pictures',len(pics),sum(map(len,pics))/1e6)
