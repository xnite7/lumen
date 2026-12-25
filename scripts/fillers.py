# makes worker/src/fillers.ts from the SkipTheFiller open dataset (CC BY 4.0), numbered the way couch's catalogue numbers episodes
import json,urllib.request,re,difflib,datetime as D,sys
d=json.load(open('/tmp/filler/anime.json')); d=d if isinstance(d,list) else d.get('anime') or list(d.values())
IDS={'ace-of-diamond':['tt3105422'],'attack-on-titan':['tt2560140'],'black-clover':['tt7441658'],'bleach':['tt0434665','tt14986406'],'blue-exorcist':['tt1799631'],'boruto':['tt6342474'],
'cardcaptor-sakura':['tt0221735','tt6279576'],'d-gray-man':['tt0899258','tt5954268'],'detective-conan':['tt0131179'],'dragon-ball':['tt0088509','tt0280249'],'dragon-ball-super':['tt4644488'],
'dragon-ball-z':['tt0121220','tt0214341'],'fairy-tail':['tt1528406','tt15414478'],'fist-of-the-north-star':['tt0091211'],'gintama':['tt0988818'],'haikyuu':['tt3398540'],'hajime-no-ippo':['tt0481256','tt1992744','tt3514596'],
'hunter-x-hunter':['tt2098220'],'inuyasha':['tt0290223','tt1534184'],'jojos-bizarre-adventure':['tt2359704'],'katekyo-hitman-reborn':['tt1224144'],'kingdom':['tt2404499'],'kuroko-no-basketball':['tt2348803'],'monster':['tt0434706'],
'my-hero-academia':['tt5626028'],'naruto':['tt0409591'],'naruto-shippuden':['tt0988824'],'one-piece':['tt0388629'],'ranma-1-2':['tt0096686','tt0096685'],'rurouni-kenshin':['tt0182629'],'sailor-moon':['tt0103369','tt0114327'],
'slime-isekai':['tt9054364'],'sword-art-online':['tt2250192'],'the-seven-deadly-sins':['tt3909224'],'urusei-yatsura-1981':['tt0081954'],'yowamushi-pedal':['tt2942228'],'yu-gi-oh':['tt0249327','tt0247902'],'yu-yu-hakusho':['tt0185133'],'zatch-bell':['tt0455295'],
'digimon-adventure':['tt0210418'],'food-wars':['tt4731072'],'dr-stone':['tt9679542'],'certain-magical-index':['tt1308089'],'bobobo-bo-bobo':['tt0450373']}
def get(u):
    for _ in range(3):
        try: return json.load(urllib.request.urlopen(urllib.request.Request(u,headers={'user-agent':'couch'}),timeout=30))
        except Exception as e: err=e
    print('!!',u,err); return {}
norm=lambda s: re.sub(r'[^a-z0-9]+',' ',(s or '').lower()).strip()
def day(s):
    try: return D.date.fromisoformat(s[:10])
    except Exception: return None
def sim(a,b):
    a,b=norm(a),norm(b)
    if not a or not b: return None
    return difflib.SequenceMatcher(None,a,b).ratio()
def ranges(eps):
    by={}
    for s,e in eps: by.setdefault(s,[]).append(e)
    out=[]
    for s in sorted(by):
        l=sorted(set(by[s])); r=[]; a=p=l[0]
        for x in l[1:]+[None]:
            if x is not None and x==p+1: p=x; continue
            r.append(f'{a}-{p}' if p>a else f'{a}'); a=p=x
        out.append(f'{s}:'+','.join(r))
    return ' '.join(out)
OUT={}; N={}
for a in d:
    for t in IDS.get(a['slug'],[]): N[t]=a['title']
    bad=[e for e in a['episodes'] if e['type']!='Canon']
    if not bad or a['slug'] not in IDS: print('--',a['slug'],'no filler' if not bad else 'NO ID'); continue
    for tt in IDS[a['slug']]:
        m=get(f'https://v3-cinemeta.strem.io/meta/series/{tt}.json').get('meta') or {}
        vs=[v for v in m.get('videos',[]) if (v.get('season') or 0)>0]
        vs.sort(key=lambda v:(v['season'],v.get('episode') or v.get('number') or 0))
        if not vs: print('--',a['slug'],tt,'no episodes'); continue
        E=[(v['season'],v.get('episode') or v.get('number'),day(v.get('released') or ''),v.get('name') or v.get('title')) for v in vs]
        eps=sorted(a['episodes'],key=lambda e:e['number'])
        # 1. the same place in the line
        def agree(off):
            ok=n=0
            for e in eps:
                i=e['number']-1+off
                if not 0<=i<len(E): continue
                dt=day(e.get('airDate') or ''); s=sim(e['title'],E[i][3])
                near=dt and E[i][2] and abs((dt-E[i][2]).days)<=2
                if dt or s is not None:
                    n+=1; ok+= bool(near or (s or 0)>.72)
            return ok,n
        ok,n=agree(0)
        where={}
        # 2. each by its own name or day (only where there's one answer)
        for e in eps:
            i=e['number']-1; dt=day(e.get('airDate') or '')
            def good(j):
                s=sim(e['title'],E[j][3]) or 0; near=dt and E[j][2] and abs((dt-E[j][2]).days)<=2
                return s>.72
            if 0<=i<len(E) and good(i): where[e['number']]=i; continue
            c=[j for j in range(len(E)) if (sim(e['title'],E[j][3]) or 0)>.8]
            if len(c)==1: where[e['number']]=c[0]; continue
        # 3. both lists run in the same order, so an episode sits as far along as the ones around it do
        #    (one that says otherwise by itself only shares its name with another)
        from collections import Counter
        o={q:where[q]-(q-1) for q in where}; where={}
        if len(E)==len(eps): where={e['number']:e['number']-1 for e in eps} if len(o)<30 or sum(v==0 for v in o.values())>.5*len(o) else {}
        else:
            sure={}
            for e in eps:
                q=e['number']; c=Counter(o[x] for x in range(q-9,q+10) if x in o)
                if c:
                    k,v=c.most_common(1)[0]
                    if v>=3 and v>=.5*sum(c.values()): sure[q]=k
            for e in eps:
                # (no names to go by just here: what both sides of the gap say)
                q=e['number']; l=max((x for x in sure if x<=q),default=None); r=min((x for x in sure if x>=q),default=None)
                k=sure[l] if l is not None and (r is None and q-l<40 or r is not None and sure[l]==sure[r]) else sure[r] if l is None and r is not None and r-q<40 else None
                if k is not None and 0<=q-1+k<len(E): where[q]=q-1+k
        off=[(q,where[q]) for q in where if where[q]!=q-1]
        # (two in one place: one of them isn't in the catalogue. The closer name stays)
        T={e['number']:e['title'] for e in eps}; best={}
        for q,i in list(where.items()):
            c=(sim(T[q],E[i][3]) or 0,q)
            if i in best and best[i]>=c: del where[q]; continue
            if i in best: del where[best[i][1]]
            best[i]=c
        gaps=[e['number'] for e in eps if e['number'] not in where]
        if off or gaps: print('   elsewhere',len(off),off[:4],'| not found',gaps[:12],len(gaps))
        dup=len(where)-len(set(where.values()))
        if dup: print('   twice',dup)
        have=len(where); f=[E[where[e['number']]][:2] for e in eps if e['type']=='Filler' and e['number'] in where]; mx=[E[where[e['number']]][:2] for e in eps if e['type']=='Mixed' and e['number'] in where]
        nf=sum(e['type']=='Filler' for e in eps); nm=sum(e['type']=='Mixed' for e in eps)
        print(f"{a['slug']:26} {tt} eps {len(eps)} / catalogue {len(E)}; same place {ok}/{n}; found {have}; filler {len(f)}/{nf} part {len(mx)}/{nm}")
        if (f or mx) and have>=.5*min(len(eps),len(E)): OUT[tt]={'f':ranges(f),'m':ranges(mx)}
for v in OUT.values():
    for k in list(v):
        if not v[k]: del v[k]
OUT.pop('tt14986406',None)
# (One Piece 590 isn't in the catalogue, and the one after it is no filler)
OUT['tt0388629']['f']=OUT['tt0388629']['f'].replace('16:12,47-48','16:47-48')
open('/home/claude/lumen/worker/src/fillers.ts','w').write('''// Which episodes of the long-running anime aren't from the manga ("filler": f), and which only partly
// are (m), as season:episodes the way the catalogue numbers them.
// From the open Anime Filler List Data by SkipTheFiller (https://skipthefiller.com), CC BY 4.0
// (https://creativecommons.org/licenses/by/4.0/), August 2026. Changed: only the filler and mixed
// episodes are kept, matched by name and place to the catalogue's seasons.
export const FILLERS: Record<string, { f?: string; m?: string }> = {
'''+''.join(f'  {k}: {json.dumps(v)}, // {N[k]}\n' for k,v in sorted(OUT.items(),key=lambda x:N[x[0]]))+'''};
''')
json.dump(OUT,open('/tmp/filler/out.json','w'),separators=(',',':'))
print(len(OUT),'shows',len(json.dumps(OUT)),'bytes')
