from show import *; from garment import *
S=stage(); 
def eyes(r=.027,h=4,shut=.36,x=.44,ph=.03,t=.10): return button(-x,ph,r,h)+button(x,ph,r,h,tilt=.5)+(lid(-x,ph,r,shut,tilt=t)+lid(x,ph,r,shut,tilt=-t) if shut else [])
A=body()+ears()+eyes()+nose()+mouth('smirk')+brows()+seams()+hair('mop')+tee(seed=1)+pants(seed=1)+shoe(-1)+shoe(1)
put(A,dress(skin=('knit','#c08a5a'),lid=('felt','#a8734a'),thread2=('matte','#b3402c'),yarn=('yarn','#4a2716')),(0,0,0),.0)
shot(S,'out/c_full.png',(-.75,-3.3,1.2),(0,0,.83),52,640,860); shot(S,'out/c_top.png',(-.40,-1.45,1.42),(0,0,1.26),52,860,860)
