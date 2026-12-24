# blank paper, worn ink, an empty chalkboard: the native cinema writes tonight's films on them itself
import sys,os; os.chdir('/home/claude/cine2'); src=open('art.py').read().split("if __name__")[0]; exec(src); O='/home/claude/cine3/extra/'; os.makedirs(O,exist_ok=True)
paper=np.asarray(Image.open('assets/tex/Paper005/Paper005_1K-JPG_Color.jpg').convert('L').resize((720,1080)),float)/255; paper=paper/paper.mean(); h,w=1080,720
yy,xx=np.mgrid[0:h,0:w]; ed=np.minimum.reduce([yy,xx,h-yy,w-xx]); p=(paper**1.3)*(1-.06*np.clip(noise(h,w,120,44),-1,2))*(1-.22*np.exp(-ed/34.)); Image.fromarray((np.clip(p*200/255,0,1)*255).astype('u1')).save(O+'paper',format='PNG')
g=np.clip(1.12-.34*np.clip(noise(h,w,.8,60)-.6,0,3)-.22*np.clip(noise(h,w,5,61)-1,0,3),0,1)*.95; Image.fromarray((g*255).astype('u1')).save(O+'wear',format='PNG')
# the board with only what never changes: the heading, the moon, the popcorn, the circles, the lines
full=ROOMS; b=open('art.py').read(); i=b.index('def board():'); j=b.index('def menu():'); s=b[i:j]
a=s.index("        a0,a1=C.text(n"); z=s.index("    C.stroke([(1300,360)"); s=s[:a]+s[z:]
k=s.index("    C.text('horror night"); k2=s.index("\n",k); s=s[:k]+s[k2+1:]; s=s.replace("'art/board.jpg'","O+'slate.jpg'").replace("save(np.sqrt","save2(np.sqrt")
def save2(a,p): Image.fromarray((np.clip(a,0,1)*255).astype('uint8')).resize((2048,1182),3).save(O+'slate',format='JPEG',quality=92)
exec(s); board()
gr=np.clip(.5+.33*noise(512,512,.9,8,True)+.16*noise(512,512,3,9,True),0,1); Image.fromarray((gr*255).astype('u1')).save(O+'grain',format='PNG')
print(os.listdir(O))
