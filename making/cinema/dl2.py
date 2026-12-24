import subprocess,json,os
from concurrent.futures import ThreadPoolExecutor as TP
def J(u): return json.loads(subprocess.run(['curl','-sL','-m','60',u],capture_output=True).stdout)
def get(u,p):
    if os.path.exists(p) and os.path.getsize(p)>0: return
    os.makedirs(os.path.dirname(p),exist_ok=True); subprocess.run(['curl','-sL','-m','200','--retry','3','-o',p,u])
jobs=[]
for n in 'television_02 GothicBed_01 side_table_01 vintage_radio_transceiver painted_wooden_cabinet hanging_picture_frame_03 fancy_picture_frame_01 vintage_grandfather_clock_01 alarm_clock_01 potted_plant_01 ArmChair_01 GothicCommode_01 decorative_book_set_01 modern_coffee_table_01'.split():
    try: f=J(f'https://api.polyhaven.com/files/{n}')['gltf']['1k']['gltf']
    except Exception as e: print('no',n); continue
    jobs.append((f['url'],f'mdl/{n}/{n}.gltf'))
    for p,i in f['include'].items(): jobs.append((i['url'],f'mdl/{n}/{p}'))
for n in 'decrepit_wallpaper herringbone_parquet beige_wall_001 dark_wood ribbed_corduroy wool_boucle floral_jacquard hessian_230 rough_linen'.split():
    try: f=J(f'https://api.polyhaven.com/files/{n}')
    except Exception as e: print(n,e); continue
    for k,o in (('Diffuse','d'),('nor_gl','n'),('Rough','r')):
        if k in f: jobs.append((f[k]['2k']['jpg']['url'],f'tex/{n}_{o}.jpg'))
with TP(8) as p: list(p.map(lambda j:get(*j),jobs))
print(len(jobs))
