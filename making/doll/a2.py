from show import *; from garment import *
import time; S=stage(); t=time.time()
G=tee(); print('tee',time.time()-t,sum(len(p.V) for p in G)); G+=pants(); print('pants',time.time()-t)
import pickle; pickle.dump(G,open('out/g1.pkl','wb'))
A=body()+ears()+button(-.42,.05,.026)+button(.42,.05,.026,tilt=.5)+nose()+mouth("smirk")+brows()+seams()+hair("mop")+G+shoe(-1)+shoe(1)
put(A,dress(skin=('knit','#c99a6b'),thread2=('matte','#b3402c')),(0,0,0),.0)
shot(S,'out/b_full.png',(-.9,-3.4,1.15),(0,0,.86),52,640,860); shot(S,'out/b_top.png',(-.55,-1.7,1.35),(0,0,1.18),52,860,860)
