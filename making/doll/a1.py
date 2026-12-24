from show import *
S=stage()
A=body()+ears()+button(-.40,.07)+button(.40,.07,tilt=.5)+nose()+mouth()+brows()+hair('mop')+headseam()+seams()+shirt()+trousers()+shoe(-1)+shoe(1)
put(A,dress(),(0,0,0),.0)
shot(S,'out/a_full.png',(-.55,-3.5,1.15),(0,0,.86),50,640,860); shot(S,'out/a_face.png',(-.30,-1.15,1.50),(0,0,1.43),60,860,860)
