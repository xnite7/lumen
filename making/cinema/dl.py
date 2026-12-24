import subprocess,json,os,zipfile,glob
from concurrent.futures import ThreadPoolExecutor as TP
os.makedirs('tex',exist_ok=True);os.makedirs('mdl',exist_ok=True)
def J(u): return json.loads(subprocess.run(['curl','-sL','-m','60',u],capture_output=True).stdout)
def get(u,p):
    if os.path.exists(p) and os.path.getsize(p)>0: return
    os.makedirs(os.path.dirname(p),exist_ok=True); subprocess.run(['curl','-sL','-m','200','--retry','3','-o',p,u])
PT={'rosewood_veneer1':'2k','lacquered_cherry_wood':'1k','velour_velvet':'1k','quatrefoil_jacquard_fabric':'1k','white_plaster_02':'1k','dirty_carpet':'1k','plastered_wall_04':'1k'}
jobs=[]
for n,r in PT.items():
    f=J(f'https://api.polyhaven.com/files/{n}')
    for k,o in (('Diffuse','d'),('nor_gl','n'),('Rough','r'),('Displacement','h')):
        if k in f: jobs.append((f[k][r]['jpg']['url'],f'tex/{n}_{o}.jpg'))
MD='CashRegister_01 Chandelier_02 sofa_02 ornate_mirror_01 filmstrip_projector_8mm korean_fire_extinguisher_01 korean_public_payphone_01 potted_plant_02 pachira_aquatica_01 brass_vase_03 wall_clock wine_bottles_01 vintage_video_camera brass_vase_01 security_camera_01'.split()
for n in MD:
    f=J(f'https://api.polyhaven.com/files/{n}')['gltf']['1k']['gltf']
    jobs.append((f['url'],f'mdl/{n}/{n}.gltf'))
    for p,i in f['include'].items(): jobs.append((i['url'],f'mdl/{n}/{p}'))
for n,r in (('Marble006','2K'),('Marble016','2K'),('Tiles074','2K'),('Metal048C','1K'),('Metal055A','1K'),('Leather037','1K'),('Paper005','1K'),('Paper006','1K'),('Smear001','1K'),('Fingerprints006','1K'),('Scratches005','1K')):
    jobs.append((f'https://ambientcg.com/get?file={n}_{r}-JPG.zip',f'tex/{n}.zip'))
f=J('https://api.polyhaven.com/files/cobblestone_street_night'); jobs.append((f['tonemapped']['url'],'tex/street.jpg')); jobs.append((f['hdri']['1k']['hdr']['url'],'tex/street.hdr'))
G='https://raw.githubusercontent.com/google/fonts/main/'
for u in ['ofl/amaticsc/AmaticSC-Bold.ttf','ofl/anton/Anton-Regular.ttf','ofl/bowlbyone/BowlbyOne-Regular.ttf','ofl/oldstandardtt/OldStandard-Bold.ttf','ofl/leaguegothic/LeagueGothic%5Bwdth%5D.ttf','ofl/yellowtail/Yellowtail-Regular.ttf','apache/yellowtail/Yellowtail-Regular.ttf','ofl/caveatbrush/CaveatBrush-Regular.ttf','ofl/cabinsketch/CabinSketch-Bold.ttf','ofl/chonburi/Chonburi-Regular.ttf','ofl/specialelite/SpecialElite-Regular.ttf','apache/specialelite/SpecialElite-Regular.ttf','ofl/limelight/Limelight-Regular.ttf','ofl/francoisone/FrancoisOne-Regular.ttf','ofl/alfaslabone/AlfaSlabOne-Regular.ttf','ofl/ultra/Ultra-Regular.ttf','apache/ultra/Ultra-Regular.ttf','ofl/rye/Rye-Regular.ttf','ofl/homenaje/Homenaje-Regular.ttf','ofl/reeniebeanie/ReenieBeanie.ttf','ofl/coveredbyyourgrace/CoveredByYourGrace.ttf','apache/coveredbyyourgrace/CoveredByYourGrace.ttf','ofl/loveyalikeasister/LoveYaLikeASister.ttf','ofl/shadowsintolight/ShadowsIntoLight.ttf','ofl/vt323/VT323-Regular.ttf','ofl/ibmplexmono/IBMPlexMono-Medium.ttf']:
    jobs.append((G+u,'font/'+u.split('/')[-1]))
with TP(8) as p: list(p.map(lambda j:get(*j),jobs))
for z in glob.glob('tex/*.zip'):
    try: zipfile.ZipFile(z).extractall('tex/'+os.path.basename(z)[:-4])
    except Exception as e: print(z,e)
