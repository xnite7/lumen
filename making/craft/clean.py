# the table without the box's own print, the odd tape and the bits lying about; and the card couch's menu is written on
import sys,os,shutil,subprocess
if len(sys.argv)<2:
    src=open('base.py').read(); p=open('paint.py').read()
    p=p.replace("pm=np.asarray(pr.filter(","pm=0*np.asarray(pr.filter("); open('/tmp/paint_clean.py','w').write(p)
    q=src.replace("import paint as Q; from paint import *","sys.path.insert(0,'/tmp'); sys.path.insert(0,'.'); import paint_clean as Q; from paint_clean import *").replace("b*=(1-.10*np.exp(-((d-118)/5)**2)-.035*(d<118))[...,None]","pass").replace("tex/card_base.png","tex/card_clean.png"); open('/tmp/base_clean.py','w').write(q)
    subprocess.check_call(['python3','/tmp/base_clean.py']); [subprocess.Popen(['python3','clean.py',w]).wait() for w in('plate','menu')]
else:
    w=sys.argv[1]; sys.argv=['x']; src=open('parts.py').read().replace('tex/card_base.png','tex/card_clean.png').replace(",(-.84,1.05,.34,.12,.08,5)):","):"); a=src.index("    pc=wood('pencil','c9962f',(10,10,2),.1); lathem('pencil',[(.022,0),(.022,.62)],pc,(1.30,-.36,.022),(math.pi/2,0,1.72),6)"); b=src.index("def flag(n,i,fb,c):"); src=src[:a]+src[b:]; exec(src[:src.index("if __name__=='__main__':")])
    OUT='/home/claude/th/clean/'; os.makedirs(OUT,exist_ok=True); MAN={}; begin(); t,c,wl,bend=ground()
    if w=='plate':
        things(bend); frame(6.0,6/3.3); r=S.render; r.film_transparent=False; r.image_settings.file_format='PNG'; r.image_settings.color_mode='RGB'; S.cycles.samples=44; S.cycles.use_adaptive_sampling=True; S.cycles.adaptive_threshold=.03; S.cycles.adaptive_min_samples=20; S.cycles.max_bounces=5; r.use_border=True; r.use_crop_to_border=False; r.border_min_x,r.border_max_x,r.border_min_y,r.border_max_y=.115,.425,.115,.985; r.filepath=OUT+'plate.png'; bpy.ops.render.render(write_still=True); print('plate',round(time.time()-T0),flush=True)
    else:
        with Group() as g:
            m=pic('mc',C+'tex/card_clean.png',C+'tex/card_b.png',.92,.55,.008); f2=lambda x,z:-.030*math.sin((z-.1)*1.7)-.016*math.sin(x*2.3+.6)
            sheet('menu',-.86,.86,.02,1.98,.30,m,f2,70,80,.026,(0,-.012,0),uv=(.36,.04,.80,.90),seed=9); tape(-.80,1.93,.42,.125,.70,.266,11); tape(.82,1.92,.40,.125,-.78,.250,12)
        save('menu',[wl],g,64)
