import * as T from 'https://cdn.jsdelivr.net/npm/three@0.170.0/build/three.module.min.js';
const $=i=>document.getElementById(i),PI=Math.PI,clamp=(v,a,b)=>Math.min(b,Math.max(a,v)),lerp=(a,b,t)=>a+(b-a)*t,ease=t=>t*t*(3-2*t),v3=(x,y,z)=>new T.Vector3(x,y,z);
const touch=matchMedia('(pointer:coarse)').matches;
$('how').textContent=touch?'Left thumb walks, right thumb looks. Tap the words at the bottom to use things.':'WASD to walk, mouse to look, E to use things. Hold shift to hurry.';
// ── load
const man=await(await fetch('room.json')).json();
let got=0;const bar=n=>{got+=n;$('bar').firstElementChild.style.width=Math.min(100,got/man.all*100)+'%'};
async function shapes(){const r=await fetch('shapes.bin');if(!r.ok)throw Error('shapes '+r.status);if(!r.body)return r.arrayBuffer();const rd=r.body.getReader(),out=new Uint8Array(man.size);let n=0;for(;;){const{done,value}=await rd.read();if(done)break;out.set(value,n);n+=value.length;bar(value.length)}return out.buffer}
async function pics(n){const r=await fetch(n+'.json');if(!r.ok)throw Error('pictures '+r.status);const t=await r.text();bar(t.length);return JSON.parse(t).map(p=>{const b=atob(p.src.slice(p.src.indexOf(',')+1)),a=new Uint8Array(b.length);for(let i=0;i<a.length;i++)a[i]=b.charCodeAt(i);return new Blob([a],{type:'image/webp'})})}
let B,PB,LB,ST;try{const[s,a,b,c]=await Promise.all([shapes(),pics('pictures-1'),pics('pictures-2'),pics('stills')]);B=s;ST=await Promise.all(c.map(x=>createImageBitmap(x)));PB=[...a,...b];LB=PB[man.lm]}catch(e){$('go').textContent='COULD NOT LOAD, TRY AGAIN';$('go').disabled=false;$('go').onclick=()=>location.reload();throw e}
$('go').textContent='TURNING THE LIGHTS ON';
const cv=$('c'),R=new T.WebGLRenderer({canvas:cv,antialias:false,powerPreference:'high-performance'});R.toneMapping=T.NoToneMapping;R.outputColorSpace=T.LinearSRGBColorSpace;
const scene=new T.Scene(),cam=new T.PerspectiveCamera(62,1,.04,60);cam.rotation.order='YXZ';scene.add(cam);const AN=Math.min(8,R.capabilities.getMaxAnisotropy());
async function pic(i){const kind=man.tex[i][4];const bm=await createImageBitmap(PB[i],{imageOrientation:'flipY',premultiplyAlpha:'none',colorSpaceConversion:'none'});const t=new T.Texture(bm);t.flipY=false;t.wrapS=t.wrapT=T.RepeatWrapping;t.anisotropy=AN;t.colorSpace=kind==='n'?T.NoColorSpace:T.SRGBColorSpace;t.needsUpdate=true;return t}
const TX=await Promise.all(man.tex.map((_,i)=>pic(i)));
const LM=await(async()=>{const bm=await createImageBitmap(LB,{imageOrientation:'flipY',colorSpaceConversion:'none'});const t=new T.Texture(bm);t.flipY=false;t.colorSpace=T.NoColorSpace;t.generateMipmaps=true;t.minFilter=T.LinearMipmapLinearFilter;t.anisotropy=4;t.needsUpdate=true;return t})();
// ── materials: the light is already worked out (in Blender); here it meets the surface
const U={lm:{value:LM},mir:{value:null},mirOn:{value:0},res:{value:new T.Vector2()},time:{value:0}};const AMB={value:new T.Color(1,1,1)};
const BOX=[[v3(-5.4,0,-12),v3(5.4,3.72,0),v3(0,1.7,-5.6)],[v3(5.4,0,-8.85),v3(20.4,3.05,-5.35),v3(11.5,1.5,-7.1)],null,[v3(5.95,0,-13.05),v3(10.35,2.72,-9.01),v3(7.6,1.4,-11.)]];
const DEEP={tile:[.72,.86,.80],jacquard:[.74,.70,.72],velvet:[.62,.50,.50],rosewood:[.86,.84,.86],enamel:[.8,.8,.8],plaster:[.94,.92,.88],carpet:[.92,.92,.92]};
function mat(e,kind,reg){
 if(DEEP[e.name])e={...e,tint:e.tint.map((v,i)=>v*DEEP[e.name][i])};
 const m=new T.MeshStandardMaterial({color:new T.Color().setRGB(...e.tint),metalness:e.metal,roughness:e.rough,side:e.ds?T.DoubleSide:T.FrontSide});m.name=e.name;
 const model=e.model;if(e.d!=null)m.map=TX[e.d];if(e.n!=null){m.normalMap=TX[e.n];m.normalScale.setScalar(e.nstr)}if(e.r!=null){m.roughnessMap=TX[e.r]}if(e.orm!=null){m.roughnessMap=m.metalnessMap=TX[e.orm]}
 if(e.alpha==='MASK'||e.alpha==='BLEND'){m.alphaTest=.45}
 if(e.emit){m.emissive=new T.Color(1,1,1);if(e.d!=null)m.emissiveMap=TX[e.d];else m.emissive.setRGB(...e.tint);m.emissiveIntensity=e.emit*({street:.9,kiosk:.75,menu:.42,s_screens:.4,s_tix:.4,s_exit:.6,s_1:.5,s_2:.5,s_3:.5,s_4:.5,fire:1.3}[e.name]??.55);m.color.setScalar(e.name==='kiosk'?0:.05)}
 const glass=e.name==='glass',floor=e.name==='checker'||e.name==='blackmarble'&&kind==='flat';if(glass){m.transparent=true;m.depthWrite=false;m.color.setScalar(0);m.roughness=.03;m.blending=T.CustomBlending;m.blendSrc=T.OneFactor;m.blendDst=T.OneMinusSrcAlphaFactor}
 const[b0,b1,bc]=BOX[reg];
 m.onBeforeCompile=s=>{Object.assign(s.uniforms,{uAmb:AMB,uLM:U.lm,uMir:U.mir,uMirOn:U.mirOn,uRes:U.res,uB0:{value:b0},uB1:{value:b1},uBC:{value:bc}});
  const def=`#define K_${kind}\n${floor?'#define MIRROR\n':''}${glass?'#define GLASS\n':''}`;
  s.vertexShader=def+s.vertexShader.replace('#include <common>',`#include <common>
varying vec3 vW;varying vec3 vL;varying vec2 vLm;
#ifdef K_vtx
attribute vec4 lc;
#endif
#ifdef K_flat
attribute vec2 uvl;
#endif`).replace('#include <project_vertex>',`#include <project_vertex>
vec4 wp_=vec4(transformed,1.);
#ifdef USE_INSTANCING
wp_=instanceMatrix*wp_;
#endif
vW=(modelMatrix*wp_).xyz;
#ifdef K_vtx
vL=pow(lc.rgb*lc.a,vec3(2.4))*16.;
#endif
#ifdef K_flat
vLm=uvl;
#endif
#ifdef K_kern
vL=vec3(1.);
#endif`);
  s.fragmentShader=def+s.fragmentShader.replace('#include <common>',`#include <common>
varying vec3 vW;varying vec3 vL;varying vec2 vLm;uniform sampler2D uLM,uMir;uniform vec3 uAmb;uniform float uMirOn;uniform vec2 uRes;uniform vec3 uB0,uB1,uBC;
vec3 boxed(vec3 d){vec3 a=(uB1-vW)/d,b=(uB0-vW)/d;vec3 f=max(a,b);float t=max(.01,min(min(f.x,f.y),f.z));return vW+d*t-uBC;}`)
  .replace('#include <envmap_physical_pars_fragment>',T.ShaderChunk.envmap_physical_pars_fragment.replace('reflectVec = inverseTransformDirection( reflectVec, viewMatrix );','reflectVec = boxed(normalize(inverseTransformDirection( reflectVec, viewMatrix )));'))
  .replace('#include <lights_fragment_end>',`#include <lights_fragment_end>
vec3 L=vL;
#ifdef K_flat
L=pow(texture2D(uLM,vLm).rgb,vec3(2.4))*16.;
#endif
#ifdef K_plain
L=vec3(.35,.26,.18);
#endif
#ifdef K_kern
{vec3 wn=inverseTransformDirection(normal,viewMatrix);L=vec3(1.,.86,.66)*(.34+1.05*pow(clamp(dot(wn,normalize(vec3(.25,.9,.35)))*.5+.5,0.,1.),1.8))*uAmb;}
#endif
float lum=dot(L,vec3(.3,.5,.2));
#ifdef USE_NORMALMAP
{vec3 ld=normalize((viewMatrix*vec4(vec3(clamp(vW.x*.6,-2.,2.),3.3,clamp(vW.z,-9.,-2.)),1.)).xyz+vViewPosition);float a=dot(normal,ld),b=dot(nonPerturbedNormal,ld);L*=clamp((a+.45)/(max(b,0.)+.45),.45,1.5);}
#endif
reflectedLight.indirectDiffuse=material.diffuseColor*L;
#ifndef GLASS
reflectedLight.indirectSpecular*=clamp(.20+lum*1.5,0.,1.2);
#endif
#ifdef MIRROR
if(uMirOn>.5){vec2 q=gl_FragCoord.xy/uRes;q.y=1.-q.y;q+=(normal-nonPerturbedNormal).xy*.06;float nv=saturate(dot(normal,normalize(vViewPosition)));float rg=material.roughness;vec3 r_=vec3(0.);float w_=0.;for(int i=-2;i<=2;i++)for(int j=-2;j<=2;j++){vec2 o=vec2(float(i),float(j))*(.0012+rg*.010);float k=exp(-float(i*i+j*j)*.35);r_+=texture2D(uMir,q+o).rgb*k;w_+=k;}r_/=w_;float fr=.05+.95*pow(1.-nv,5.);reflectedLight.indirectSpecular=r_*fr*(1.-rg*.75)*1.1;}
#endif`)
  .replace('#include <opaque_fragment>',`#include <opaque_fragment>
#ifdef GLASS
gl_FragColor=vec4(reflectedLight.indirectSpecular*1.2,.035);
#endif`).replace('#include <tonemapping_fragment>','').replace('#include <colorspace_fragment>','')};
 m.customProgramCacheKey=()=>kind+(floor?'m':'')+(glass?'g':'');return m}
const M={};const getM=(i,k,r)=>M[i+k+r]??=mat(man.mats[i],k,r);
const at=(o,n,A)=>new A(B,o,n);const groups=[new T.Group(),new T.Group(),new T.Group(),new T.Group()],byName={};
for(const m of man.mesh){const g=new T.BufferGeometry(),e=man.mats[m.m],q=new T.BufferAttribute(at(m.p,m.nv*4,Uint16Array),4,true);
 // positions are packed; the mesh's own scale unpacks them
 g.setAttribute('position',q);g.setAttribute('normal',new T.BufferAttribute(at(m.n,m.nv*4,Int8Array),4,true));g.setAttribute('uv',new T.BufferAttribute(at(m.u,m.nv*2,Float32Array),2));if(m.l!=null)g.setAttribute('uvl',new T.BufferAttribute(at(m.l,m.nv*2,Uint16Array),2,true));if(m.c!=null)g.setAttribute('lc',new T.BufferAttribute(at(m.c,m.nv*4,Uint8Array),4,true));g.setIndex(new T.BufferAttribute(at(m.i,m.ni,m.w?Uint32Array:Uint16Array),1));
 // unpack here: normals would be skewed by an uneven scale
 {const P=new Float32Array(m.nv*3),s=q.array,lo=m.lo,hi=m.hi;for(let i=0;i<m.nv;i++)for(let k=0;k<3;k++)P[i*3+k]=lo[k]+s[i*4+k]/65535*(hi[k]-lo[k]);g.setAttribute('position',new T.BufferAttribute(P,3))}
 g.computeBoundingSphere();const o=new T.Mesh(g,getM(m.m,m.k,m.r));o.name=e.name;if(e.name==='glass')o.renderOrder=5;groups[m.r].add(o);(byName[e.name]??=[]).push(o)}
scene.add(...groups);
// popcorn, thousands of corners from five kernels
const KG=man.kern.geo.map(k=>{const g=new T.BufferGeometry();g.setAttribute('position',new T.BufferAttribute(at(k[1],k[0]*3,Float32Array),3));g.setAttribute('normal',new T.BufferAttribute(at(k[2],k[0]*3,Float32Array),3));g.setAttribute('uv',new T.BufferAttribute(new Float32Array(k[0]*2),2));g.setIndex(new T.BufferAttribute(at(k[4],k[3],Uint16Array),1));g.rotateX(-PI/2);return g});
const kernMat=mat({name:'kern',tint:[1,1,1],metal:0,rough:.8,emit:0},'kern',0),dm=new T.Object3D();
const Y2T=new T.Matrix4().set(1,0,0,0,0,0,1,0,0,-1,0,0,0,0,0,1),T2Y=Y2T.clone().invert();
const inst=man.kern.inst,cn=new T.Color();for(let k=0;k<5;k++){const L=inst.filter(i=>i[7]===k),me=new T.InstancedMesh(KG[k],kernMat,L.length);L.forEach((i,j)=>{const m=new T.Matrix4().compose(v3(i[0],i[1],i[2]),new T.Quaternion().setFromEuler(new T.Euler(i[3],i[4],i[5],'ZYX')),v3(i[6],i[6],i[6]));me.setMatrixAt(j,Y2T.clone().multiply(m).multiply(T2Y));const box=i[2]>1.33&&i[0]<-2.3,h=box?clamp((i[2]-1.36)/.24,0,1):clamp((i[2]-1.24)/.06,0,1),b=(box?.34+.72*h:.24+.30*h)*(.85+Math.random()*.3),y=Math.random();me.setColorAt(j,cn.setRGB(.88*b,(y>.35?.72:.62)*b,(y>.35?.42:.22)*b))});groups[0].add(me)}
const pops=new T.InstancedMesh(KG[0],kernMat,14);for(let i=0;i<14;i++)pops.setColorAt(i,cn.setRGB(1.1,.86,.48));pops.frustumCulled=false;groups[0].add(pops);
// ── the ticket machine's screen
await Promise.race([Promise.all(['80px "League Gothic"','40px "Old Standard TT"','700 40px "Old Standard TT"','80px Yellowtail'].map(f=>document.fonts.load(f))),new Promise(r=>setTimeout(r,3500))]).catch(()=>{});
// each film: time, name, picture. In couch the picture is the film's own poster, from the same place the rest of the app gets it
const SHOWS=[['just out',[['7.10','The Odyssey'],['9.40','Spider-Man: Brand New Day'],['12.00','Backrooms']]],['2010s classics',[['6.45','Whiplash'],['9.15','Mad Max: Fury Road'],['11.50','Inception']]],['hidden gems',[['7.30','Coherence'],['9.30','The Fall'],['11.30','Sing Street']]],['xmas nights',[['8.00','Klaus'],['10.15','Home Alone'],['12.20','Die Hard']]]];
const FILMS=SHOWS.flatMap(([,l],r)=>l.map((f,i)=>[...f,r+1,ST[r*3+i]]));
const kc=document.createElement('canvas');kc.width=1350;kc.height=2100;const kg=kc.getContext('2d'),kt=new T.CanvasTexture(kc);kg.scale(1.5,1.5);kt.colorSpace=T.SRGBColorSpace;kt.anisotropy=AN;for(const o of byName.kiosk||[]){o.material.map=o.material.emissiveMap=kt}
let page='list',pickF=null,seats=[],hits=[],down=null,over=null,half=0;const LGF='"League Gothic",Impact,sans-serif',OSF='"Old Standard TT",Georgia,serif',CR='#eedebe',DM='#9b876a',GO='#e2aa54',LN='#3a2820';
const tx=(s,x,y,size,col=CR,f=LGF,al='left',mx)=>{do{kg.font=`${f===OSF?'':''}${size}px ${f}`;size-=2}while(mx&&kg.measureText(s).width>mx);kg.fillStyle=col;kg.textAlign=al;kg.textBaseline='alphabetic';kg.fillText(s,x,y)};
const hit=(x,y,w,h,f)=>hits.push([x,y,w,h,f]);const taken=(r,s)=>((r*17+s*29+(pickF?pickF[0].charCodeAt(0)*7:0))*31%11)<3;
const cover=(im,x,y,w,h)=>{const k=Math.max(w/im.width,h/im.height),a=w/k,b=h/k;kg.drawImage(im,(im.width-a)/2,(im.height-b)/2,a,b,x,y,w,h)};
const lines=(t,size,mx)=>{kg.font=size+'px '+LGF;const o=[];let l='';for(const w of t.split(' ')){const n=l?l+' '+w:w;if(l&&kg.measureText(n).width>mx){o.push(l);l=w}else l=n}o.push(l);return o};
function draw(){hits=[];kg.fillStyle='#120b09';kg.fillRect(0,0,900,1400);
 if(page==='list'){tx('TONIGHT',52,112,104);tx('wed 23 dec',848,108,38,DM,OSF,'right');
  for(let q=0;q<2;q++){const r=half*2+q,y=134+q*580;kg.fillStyle=LN;kg.fillRect(52,y,796,2);tx(SHOWS[r][0].toUpperCase(),52,y+58,58,CR);tx('screen '+(r+1),848,y+54,36,DM,OSF,'right');
   for(let i=0;i<3;i++){const n=r*3+i,f=FILMS[n],x=52+i*272,py=y+78,on=down===n||over===n;cover(f[3],x,py,252,336);if(down===n){kg.fillStyle='#120b0980';kg.fillRect(x,py,252,336)}if(on){kg.strokeStyle=GO;kg.lineWidth=6;kg.strokeRect(x-3,py-3,258,342)}
    tx(f[0],x,py+382,50,GO);lines(f[1].toUpperCase(),44,252).slice(0,2).forEach((l,k)=>tx(l,x,py+426+k*42,44,on?'#fff6e2':CR,LGF,'left',252));
    hit(x-10,py-8,272,486,()=>{down=n;draw();beep(1);setTimeout(()=>{down=over=null;pickF=f;seats=[];page='seats';draw()},150)});hits[hits.length-1].n=n}}
  kg.fillStyle=LN;kg.fillRect(52,1298,796,2);tx(half?'BACK':'MORE FILMS',848,1368,62,over==='more'?'#fff6e2':GO,LGF,'right');tx(half?'screens 3 and 4':'screens 1 and 2',52,1364,36,DM,OSF);hit(430,1290,440,110,()=>{half=1-half;over=null;beep(1);draw()});hits[hits.length-1].n='more'}
 else if(page==='seats'){cover(pickF[3],52,44,156,208);const tl=lines(pickF[1].toUpperCase(),84,600);tl.slice(0,2).forEach((l,k)=>tx(l,236,118+k*78,84,CR,LGF,'left',610));tx(`${pickF[0]}, screen ${pickF[2]}`,236,tl.length>1?246:172,40,GO,OSF);kg.strokeStyle=CR;kg.lineWidth=4;kg.beginPath();kg.moveTo(130,316);kg.quadraticCurveTo(450,282,770,316);kg.stroke();tx('the screen',450,356,32,DM,OSF,'center');
  for(let r=0;r<8;r++){tx('ABCDEFGH'[r],66,446+r*92,40,DM,LGF,'center');for(let s=0;s<12;s++){const x=112+s*58+(s>5?18:0),y=404+r*92,t=taken(r,s),me=seats[0]===r&&seats[1]===s;kg.beginPath();kg.roundRect(x,y,44,52,[12,12,5,5]);if(me){kg.fillStyle=GO;kg.fill();tx(String(s+1),x+22,y+40,38,'#1a0f0b',LGF,'center')}else if(t){kg.fillStyle='#2a1c17';kg.fill()}else{kg.fillStyle='#7c1a1d';kg.fill()}if(!t)hit(x-7,y-20,58,92,()=>{seats=[r,s];beep(2);draw()})}}
  tx(seats.length?`row ${'ABCDEFGH'[seats[0]]}, seat ${seats[1]+1}`:'pick a seat',52,1216,48,seats.length?CR:DM,OSF);kg.fillStyle=LN;kg.fillRect(52,1250,796,2);tx('BACK',52,1338,72,DM);hit(20,1260,260,130,()=>{page='list';beep(1);draw()});if(seats.length){tx('PRINT TICKET',848,1338,72,GO,LGF,'right');hit(440,1260,440,130,print)}}
 else{cover(pickF[3],285,190,330,440);tx(page==='printing'?'PRINTING':'TAKE YOUR TICKET',450,790,130,CR,LGF,'center',780);tx(page==='printing'?'one moment':'it is in the tray below',450,856,44,DM,OSF,'center')}
 kt.needsUpdate=true}
draw();
// a real paper ticket
const tc=document.createElement('canvas');tc.width=900;tc.height=420;const tg=tc.getContext('2d'),tt=new T.CanvasTexture(tc);tt.colorSpace=T.SRGBColorSpace;tt.anisotropy=AN;
function paper(){const g=tg;g.fillStyle='#d9c594';g.fillRect(0,0,900,420);for(let i=0;i<5200;i++){g.fillStyle=Math.random()>.5?'#c3ad7a30':'#efdfb430';g.fillRect(Math.random()*900,Math.random()*420,1+Math.random()*7,1)}g.strokeStyle='#8a1b1a';g.lineWidth=5;g.strokeRect(22,22,856,376);g.lineWidth=2;g.strokeRect(32,32,836,356);g.setLineDash([9,9]);g.strokeStyle='#5b4630';g.beginPath();g.moveTo(676,0);g.lineTo(676,420);g.stroke();g.setLineDash([]);g.fillStyle='#8a1b1a';g.textAlign='left';g.font='74px Yellowtail';g.fillText('the midnite',56,112);g.fillStyle='#1d1310';let z=112;do{g.font=z+'px '+LGF;z-=3}while(g.measureText(pickF[1].toUpperCase()).width>580);g.fillText(pickF[1].toUpperCase(),58,232);g.font='36px '+OSF;g.fillText(`wed 23 dec, ${pickF[0]}`,58,294);g.fillText('admit one',58,346);g.save();g.translate(778,210);g.rotate(-PI/2);g.textAlign='center';g.font='58px '+LGF;g.fillText(`SCREEN ${pickF[2]}`,0,-18);g.fillStyle='#8a1b1a';g.font='100px '+LGF;g.fillText(`${'ABCDEFGH'[seats[0]]}${seats[1]+1}`,0,74);g.restore();tt.needsUpdate=true}
const hand=(o={})=>{const m=mat({name:'hand',tint:[1,1,1],metal:0,rough:.7,emit:0,ds:true,...o},'kern',0);return m};
const tm=hand();tm.map=tt;const ticket=new T.Mesh(new T.PlaneGeometry(.21,.098,12,1),tm);ticket.visible=false;scene.add(ticket);let tk=null,have=null;
const SLOT=v3(-4.905,.765,-1.62);
function print(){page='printing';draw();paper();whirr();tk={t:0};ticket.visible=true;glide(v3(-4.9+(cam.aspect<1?.85:.62),1.12,-1.62),v3(-4.9,.80,-1.62),1.0,50)}
// ── popcorn you can carry
const buck=new T.Group();{const src=byName.bucket[0].material,bm=hand();bm.map=src.map;const g=new T.LatheGeometry([[.058,0],[.0605,.004],[.0855,.185],[.0885,.19],[.0855,.186],[.060,.008]].map(p=>new T.Vector2(...p)),40);const a=g.attributes.uv;for(let i=0;i<a.count;i++)a.setY(i,clamp(g.attributes.position.getY(i)/.19,0,1));buck.add(new T.Mesh(g,bm));for(let k=0;k<5;k++){const me=new T.InstancedMesh(KG[k],kernMat,34);for(let i=0;i<34;i++){const an=Math.random()*7,r=Math.sqrt(Math.random())*.066;dm.position.set(Math.cos(an)*r,.172+(1-(r/.072)**2)*.050*(.5+Math.random()*.5),Math.sin(an)*r);dm.rotation.set(Math.random()*6,Math.random()*6,0);dm.scale.setScalar(.013+Math.random()*.006);dm.updateMatrix();me.setMatrixAt(i,dm.matrix);const b=.40+Math.random()*.26,y=Math.random()>.35;me.setColorAt(i,cn.setRGB(.88*b,(y?.72:.6)*b,(y?.42:.2)*b))}me.name='k';buck.add(me)}buck.visible=false;cam.add(buck)}
let corn=0,munch=0,reach=null;
// ── reflections
const envs=[];{const popc=[];groups[0].traverse(o=>{if(o.isInstancedMesh)popc.push(o)});popc.forEach(o=>o.visible=false);setTimeout(()=>popc.forEach(o=>o.visible=true));for(let r=0;r<2;r++){for(const g of groups)g.updateMatrixWorld(true);const rt=new T.WebGLCubeRenderTarget(256,{type:T.HalfFloatType}),cc=new T.CubeCamera(.05,40,rt);cc.position.copy(BOX[r][2]);scene.add(cc);for(let k=0;k<2;k++){cc.update(R,scene);const pm=new T.PMREMGenerator(R),e=pm.fromCubemap(rt.texture).texture;envs[r]=e;for(const G_ of r?[groups[1],groups[3]]:[groups[0]])G_.traverse(o=>{if(o.material){o.material.envMap=e;o.material.envMapIntensity=o.material.metalness===1&&!o.material.metalnessMap?2.1:1}});pm.dispose()}scene.remove(cc);rt.dispose()}for(const m of[tm,kernMat])m.envMap=envs[0];buck.traverse(o=>{if(o.material)o.material.envMap=envs[0]})}
const mcam=new T.PerspectiveCamera();let mrt=null;const clip=[new T.Plane(v3(0,1,0),-.006)];
function mirror(){mcam.fov=cam.fov;mcam.aspect=cam.aspect;mcam.near=.04;mcam.far=40;mcam.updateProjectionMatrix();cam.updateMatrixWorld();const S=new T.Matrix4().makeScale(1,-1,1);mcam.matrixAutoUpdate=false;mcam.matrix.copy(S).multiply(cam.matrixWorld).multiply(new T.Matrix4().makeScale(1,-1,1));mcam.matrixWorld.copy(mcam.matrix);mcam.matrixWorldInverse.copy(mcam.matrixWorld).invert();
 // mirrored left to right by the double flip, so the picture lines up with the floor's pixels upside down
 U.mirOn.value=0;R.clippingPlanes=clip;const hid=[...(byName.checker||[]),...(byName.carpet||[]),...(byName.glass||[]),buck,ticket].filter(o=>o.visible);hid.forEach(o=>o.visible=false);R.setRenderTarget(mrt);R.clear();mcam.matrixWorldAutoUpdate=false;R.render(scene,mcam);R.setRenderTarget(null);hid.forEach(o=>o.visible=true);R.clippingPlanes=[];U.mir.value=mrt.texture;U.mirOn.value=1}
// ── the picture: bloom, film, grade
const fs=new T.Mesh(new T.PlaneGeometry(2,2)),fsc=new T.Scene(),foc=new T.OrthographicCamera(-1,1,1,-1,0,1);fs.frustumCulled=false;fsc.add(fs);
const sm=(f,u)=>new T.ShaderMaterial({uniforms:u,vertexShader:'varying vec2 v;void main(){v=uv;gl_Position=vec4(position.xy,0.,1.);}',fragmentShader:'varying vec2 v;'+f,depthTest:false,depthWrite:false});
const dn=sm('uniform sampler2D a;uniform vec2 p;uniform float k;void main(){vec3 c=vec3(0.);c+=texture2D(a,v).rgb*4.;c+=texture2D(a,v+p*vec2(1,1)).rgb+texture2D(a,v+p*vec2(-1,1)).rgb+texture2D(a,v+p*vec2(1,-1)).rgb+texture2D(a,v-p).rgb;c+=(texture2D(a,v+p*vec2(2,0)).rgb+texture2D(a,v-p*vec2(2,0)).rgb+texture2D(a,v+p*vec2(0,2)).rgb+texture2D(a,v-p*vec2(0,2)).rgb)*.5;c/=10.;if(k>.5){c=min(c,vec3(9.));float l=max(c.r,max(c.g,c.b));c*=smoothstep(.75,2.4,l);}gl_FragColor=vec4(c,1.);}',{a:{value:null},p:{value:new T.Vector2()},k:{value:0}});
const upm=sm('uniform sampler2D a,b;uniform vec2 p;uniform float k;void main(){vec3 c=texture2D(a,v).rgb*4.;for(int i=-1;i<=1;i++)for(int j=-1;j<=1;j++){if(i==0&&j==0)continue;c+=texture2D(a,v+p*vec2(float(i),float(j))).rgb*(i==0||j==0?2.:1.);}gl_FragColor=vec4(texture2D(b,v).rgb+c/16.*k,1.);}',{a:{value:null},b:{value:null},p:{value:new T.Vector2()},k:{value:1}});
const fin=sm(`uniform sampler2D a,b;uniform float t,fade,ex;uniform vec2 r;
float h(vec2 p){vec3 q=fract(vec3(p.xyx)*.1031);q+=dot(q,q.yzx+33.33);return fract((q.x+q.y)*q.z);}
vec3 agx(vec3 c){const mat3 i=mat3(.842479062253094,.0423282422610123,.0423756549057051,.0784335999999992,.878468636469772,.0784336,.0792237451477643,.0791661274605434,.879142973793104);const mat3 o=mat3(1.19687900512017,-.0528968517574562,-.0529716355144438,-.0980208811401368,1.15190312990417,-.0980434501171241,-.0990297440797205,-.0989611768448433,1.15107367264116);c=i*c;c=clamp((log2(max(c,1e-10))+12.47393)/16.5,0.,1.);vec3 x2=c*c,x4=x2*x2;c=15.5*x4*x2-40.14*x4*c+31.96*x4-6.868*x2*c+.4298*x2+.1191*c-.00232;float l=dot(c,vec3(.2126,.7152,.0722));c=pow(max(c,0.),vec3(1.20));c=mix(vec3(dot(c,vec3(.2126,.7152,.0722))),c,1.0);c=o*c;return pow(max(c,0.),vec3(2.2));}
void main(){vec2 d=v-.5;vec3 c;float ca=dot(d,d)*.0022;c.r=texture2D(a,v+d*ca).r;c.g=texture2D(a,v).g;c.b=texture2D(a,v-d*ca).b;vec3 g=texture2D(b,v).rgb;float mk=1.-clamp(texture2D(a,v).a,0.,1.);vec3 raw=texture2D(a,v).rgb;c+=g*vec3(.072,.056,.042);c*=vec3(1.36,1.29,1.16)*ex;c*=1.-dot(d,d)*.75;c=agx(c);c=pow(c,vec3(1./2.2));vec2 px=floor(v*r/1.35);float n=h(px+floor(t*24.)*17.31)+h(px*1.31+floor(t*24.)*9.7)-1.;float l=dot(c,vec3(.3,.6,.1));c+=n*.040*(1.-l*.75);c=mix(vec3(.030,.021,.018),vec3(1.),c);if(mk>.003){vec3 f=pow(clamp(raw/2.15*1.02+g*.006,0.,1.),vec3(1./2.2));f+=n*.016*(1.-dot(f,vec3(.33))*.6);c=mix(c,f,mk);}gl_FragColor=vec4(c*fade,1.);}`,{a:{value:null},b:{value:null},t:{value:0},r:{value:new T.Vector2()},fade:{value:1},ex:{value:1}});
let rt,ch=[],up=[],W=1,Hh=1,Q=touch?1:2;const hfl=(w,h,o={})=>new T.WebGLRenderTarget(Math.max(1,w),Math.max(1,h),{type:T.HalfFloatType,depthBuffer:false,...o});
function size(){const w=innerWidth,h=innerHeight,pr=Math.min(devicePixelRatio||1,[1,1.25,1.5][Q],[1500,2000,2800][Q]/w*1);R.setPixelRatio(1);R.setSize(Math.round(w*pr),Math.round(h*pr),false);W=Math.round(w*pr);Hh=Math.round(h*pr);[rt,mrt,...ch,...up].forEach(r=>r?.dispose());rt=hfl(W,Hh,{depthBuffer:true,samples:Q?4:2});mrt=hfl(W>>1,Hh>>1,{depthBuffer:true,samples:Q>1?2:0});ch=[];up=[];for(let i=1;i<=6;i++){ch.push(hfl(W>>i,Hh>>i));if(i<6)up.push(hfl(W>>i,Hh>>i))}U.res.value.set(W,Hh);fin.uniforms.r.value.set(W,Hh);cam.aspect=w/h;setFov(fov)}
let fov=62;const setFov=f=>{fov=f;cam.fov=cam.aspect<1?clamp(f*1.28,30,86):f;cam.updateProjectionMatrix()};
const pass=(m,t)=>{fs.material=m;R.setRenderTarget(t);R.render(fsc,foc)};
function render(){if(Q&&!inRoom)mirror();else{U.mirOn.value=0}R.setRenderTarget(rt);R.render(scene,cam);dn.uniforms.k.value=1;let s=rt;ch.forEach((c,i)=>{dn.uniforms.a.value=s.texture;dn.uniforms.p.value.set(1/s.width,1/s.height);pass(dn,c);dn.uniforms.k.value=0;s=c});let b=ch[5];for(let i=4;i>=0;i--){upm.uniforms.a.value=b.texture;upm.uniforms.b.value=ch[i].texture;upm.uniforms.p.value.set(1/b.width,1/b.height);upm.uniforms.k.value=.95;pass(upm,up[i]);b=up[i]}fin.uniforms.a.value=rt.texture;fin.uniforms.b.value=b.texture;pass(fin,null)}
// ── sound
let AC,out,wet,nz,on=true;function audio(){if(AC)return;try{AC=new(window.AudioContext||webkitAudioContext)();out=AC.createGain();out.gain.value=.8;out.connect(AC.destination);const n=AC.sampleRate;nz=AC.createBuffer(1,n*2,n);const d=nz.getChannelData(0);for(let i=0;i<d.length;i++)d[i]=Math.random()*2-1;const ir=AC.createBuffer(2,n*.9,n);for(let c=0;c<2;c++){const x=ir.getChannelData(c);let l=0;for(let i=0;i<x.length;i++){l+=((Math.random()*2-1)-l)*.32;x[i]=l*Math.pow(1-i/x.length,3.4)}}wet=AC.createConvolver();wet.buffer=ir;const wg=AC.createGain();wg.gain.value=.9;wet.connect(wg).connect(out);
 // the room itself: a low hum, and a film through two walls
 const h=AC.createBufferSource();h.buffer=nz;h.loop=true;const f=AC.createBiquadFilter();f.type='lowpass';f.frequency.value=190;const g=AC.createGain();g.gain.value=.05;h.connect(f).connect(g).connect(out);h.start();rum=AC.createGain();rum.gain.value=0;const r=AC.createBufferSource();r.buffer=nz;r.loop=true;r.playbackRate.value=.31;const lf=AC.createBiquadFilter();lf.type='lowpass';lf.frequency.value=85;lf.Q.value=2;r.connect(lf).connect(rum).connect(out);r.start()}catch{}}
let rum;const nzz=(type,f,q,v,d,when=0,w=.35,pan=0)=>{if(!AC||!on)return;const t=AC.currentTime+when,s=AC.createBufferSource(),b=AC.createBiquadFilter(),g=AC.createGain(),p=AC.createStereoPanner();s.buffer=nz;b.type=type;b.frequency.value=f;b.Q.value=q;g.gain.setValueAtTime(.0001,t);g.gain.linearRampToValueAtTime(v,t+.004);g.gain.exponentialRampToValueAtTime(.0001,t+d);p.pan.value=clamp(pan,-1,1);s.connect(b).connect(g).connect(p);p.connect(out);const wg=AC.createGain();wg.gain.value=w;p.connect(wg).connect(wet);s.start(t,Math.random()*1.5,d+.05)};
const ton=(f,v,d,when=0,ty='sine',f2)=>{if(!AC||!on)return;const t=AC.currentTime+when,o=AC.createOscillator(),g=AC.createGain();o.type=ty;o.frequency.setValueAtTime(f,t);if(f2)o.frequency.exponentialRampToValueAtTime(f2,t+d);g.gain.setValueAtTime(v,t);g.gain.exponentialRampToValueAtTime(.0001,t+d);o.connect(g);g.connect(out);g.connect(wet);o.start(t);o.stop(t+d)};
const beep=k=>ton(k===2?1480:1240,.035,.07,0,'triangle');function whirr(){for(let i=0;i<30;i++)nzz('bandpass',i%2?2100:2700,5,.05,.03,.25+i*.042,.2,-.1);ton(120,.03,1.4,.2,'sawtooth',132);nzz('highpass',3000,.7,.16,.06,1.62,.3)}
let left=1;function step(){left*=-1;const hard=!inRoom&&pos.z<-8.35||!inRoom&&(pos.z>-1.25&&Math.abs(pos.x)<2.6);if(hard){nzz('bandpass',1900+Math.random()*500,1.6,.13,.028,0,.9,left*.15);nzz('lowpass',240,1,.30,.07,.004,.6,left*.15);ton(170,.05,.05,.002)}else{nzz('lowpass',330+Math.random()*90,.8,.24,.11,0,.18,left*.12);nzz('bandpass',2600,.6,.012,.09,.01,.1,left*.12)}}
// ── you
const pos=v3(0,1.63,-1.0),vel=v3();let yaw=0,pitch=0,ty=0,tp=0,mode='cover',tw=null,cur=null,label='',bob=0,sd=0,fade=0,fadeT=1;
const WALLS=[[-5.7,-5.18,-12,0],[5.18,5.7,-6.12,0],[5.18,5.7,-12,-8.08],[-5.4,5.4,-12.3,-11.2],[-3.62,3.62,-12,-9.5],[-5.4,5.4,-.12,.4],[5.4,11.7,-6.12,-5.8],[5.4,11.7,-8.4,-8.08],[11.45,11.9,-8.2,-6],[-5.4,-4.88,-2.0,-.38],[4.42,5.4,-3.7,-1.4],[3.3,5.4,-5.55,-3.9],[4.6,5.4,-1.05,-.2],[-5.4,-4.9,-10.0,-9.5]].map(([a,b,c,d])=>[a,b,c,d]);
const blocked=(x,z)=>inRoom?rblock(x,z):WALLS.some(w=>x>w[0]-.2&&x<w[1]+.2&&z>w[2]-.2&&z<w[3]+.2);
const say=(s,ms=3600)=>{const e=$('say');e.textContent=s;e.style.opacity=1;clearTimeout(say.t);say.t=setTimeout(()=>e.style.opacity=0,ms)};
const lookAt=(a,b)=>[Math.atan2(-(b.x-a.x),-(b.z-a.z)),Math.atan2(b.y-a.y,Math.hypot(b.x-a.x,b.z-a.z))];
function glide(to,at_,d,f,done){let[y,p]=lookAt(to,at_);while(y-yaw>PI)y-=2*PI;while(y-yaw<-PI)y+=2*PI;tw={a:pos.clone(),b:to,y0:yaw,y1:y,p0:pitch,p1:p,f0:fov,f1:f,t:0,d,done}}
const near=(x,z,r,min=.5)=>{const dx=x-pos.x,dz=z-pos.z,l=Math.hypot(dx,dz);return l<r&&(-Math.sin(yaw)*dx-Math.cos(yaw)*dz)/(l||1)>min};
function useKiosk(){document.exitPointerLock?.();mode='kiosk';if(page==='take')page='list';draw();const h=Math.tan(27*PI/180),a=cam.aspect<1?Math.tan(clamp(54*1.28,30,86)*PI/360)*cam.aspect:99;glide(v3(-4.9+Math.max(.43/h,.30/a),1.36,-1.62),v3(-4.9,1.335,-1.62),.95,54)}
function away(){mode='move';glide(v3(-3.75,1.63,-1.9),v3(-1,1.5,-4.6),.8,62,()=>mode='walk')}
const DO=()=>{if(tw)return null;if(mode==='seat')return idle>3.2&&show.st!=='over'?null:['get up',stand];if(inRoom){if(mode!=='walk')return null;const m=mySeat(),y=-pos.z;if(m&&Math.abs(y-(m.y-.35))<1.05&&(Math.abs(pos.x)<1.3||Math.abs(pos.x)>4.5||Math.abs(pos.x-m.x)<1))return[`sit in ${m.name}`,sit];for(const x of[-3.35,3.35])if(near(x,-15.2,1.5,.6))return['back to the lobby',leaveRoom];return null}if(mode==='kiosk')return page==='take'?['take your ticket',()=>{have={film:pickF,seat:seats};ticket.userData.grab=0;tk={grab:0,from:ticket.position.clone()};nzz('highpass',2600,.6,.12,.12);away();say(`screen ${pickF[2]}, row ${'ABCDEFGH'[seats[0]]}, seat ${seats[1]+1}`,4600)}]:page==='printing'?null:['step away',away];
 if(mode!=='walk')return null;if(near(-5,-1.62,1.75))return[have?'get another ticket':'use the ticket machine',useKiosk];
 if(near(-2.1,-9.9,1.55,.6))return corn?['put the popcorn back',()=>{corn=0;buck.visible=false}]:['take a popcorn',()=>{corn=9;buck.visible=true;reach=0;nzz('bandpass',1400,.8,.1,.16);say(touch?'tap the bucket to eat':'F to eat it',3200)}];
 for(const[x,z,n]of[[7.15,-8.15,1],[9.85,-8.15,2],[9.85,-6.05,3],[7.15,-6.05,4]])if(near(x,z,1.15,.72))return['screen '+n,()=>{if(have?.film[2]===n)return enter();nzz('lowpass',140,1,.5,.16);nzz('bandpass',700,2,.1,.05,.03);say(have?`your ticket says screen ${have.film[2]}`:'you need a ticket',4200)}];return null};
function eat(){if(corn<=0||munch>0)return;corn--;munch=1;[0,.12,.25,.37].forEach(t=>nzz('bandpass',1700+Math.random()*1500,1.1,.17,.06,t+.16,.12));if(!corn)setTimeout(()=>{buck.visible=false;say('all gone',1800)},900)}
// ═════════ screen one
const RU={uH:{value:1},uB:{value:1},uD:{value:1},uS0:{value:new T.Color(0,0,0)},uS1:{value:new T.Color(0,0,0)},uS2:{value:new T.Color(0,0,0)},l0:{value:null},l1:{value:null},l2:{value:null},probe:{value:null},open:{value:0},t:U.time,film:{value:null},low:{value:null},beam:{value:0}};
const ADD={blending:T.CustomBlending,blendEquation:T.AddEquation,blendSrc:T.OneFactor,blendDst:T.OneFactor,blendSrcAlpha:T.ZeroFactor,blendDstAlpha:T.OneFactor};
let RM=null,room=null,inRoom=false,FILM=null,show={st:'idle',t:0,seat:null},loading=null;
const DEC='pow(x,vec3(2.4))*16.';
function rmat(e,kind){
 const deep={velvet:[.72,1.0,.72],seatvelvet:[1.25,1.35,1.1],rosewood:[.74,.92,.96],carpet2:[.9,.9,.9],cloth3:[.86,.66,.72]}[e.name]||[1,1,1];
 const m=new T.MeshStandardMaterial({color:new T.Color().setRGB(...e.tint.map((v,i)=>v*deep[i])),metalness:e.metal,roughness:e.rough,side:e.ds||kind==='curtain'||e.name==='shell'?T.DoubleSide:T.FrontSide});m.name=e.name;
 if(e.d!=null)m.map=RM.tx[e.d];if(e.n!=null){m.normalMap=RM.tx[e.n];m.normalScale.setScalar(e.nstr)}if(e.r!=null)m.roughnessMap=RM.tx[e.r];
 if(e.emit||e.name==='shell'){m.emissive=new T.Color(1,1,1);if(e.name==='shell')m.emissive.setRGB(1,.66,.36);else if(e.d!=null)m.emissiveMap=RM.tx[e.d];else m.emissive.setRGB(...e.tint);m.color.multiplyScalar(e.name==='shell'?1:.05)}
 m.onBeforeCompile=s=>{Object.assign(s.uniforms,RU,{uB0:{value:v3(-3.62,0,-10.9)},uB1:{value:v3(5.02,4.5,-.5)},uBC:{value:v3(0,2.3,-5.6)}});const def=`#define K_${kind}\n`;
  s.vertexShader=def+s.vertexShader.replace('#include <common>',`#include <common>
varying vec3 vW,vH,vS;varying vec2 vBD,vLm,vC;uniform float open,t;uniform sampler2D probe;
#ifdef K_vtx
attribute vec4 lc,ls,lb;
#endif
#ifdef K_flat
attribute vec2 uvl;
#endif
#ifdef K_seat
attribute float iid;attribute vec4 ao;
vec4 pf(int k,int r){return texelFetch(probe,ivec2(k*3+r,int(iid+.5)),0);}
vec4 cube(vec3 n,int r){vec3 q=n*n;return q.x*pf(n.x>0.?0:1,r)+q.y*pf(n.y>0.?4:5,r)+q.z*pf(n.z>0.?3:2,r);}
#endif
#ifdef K_curtain
attribute vec3 cu;
float fold(float u,out float d){float p=6.28318*(u*16.+.14*sin(u*15.+.7)),dp=6.28318*(16.+2.1*cos(u*15.+.7));d=.072*cos(p)*dp+.032*cos(2.*p+1.1)*dp+.108*cos(u*9.);return .072*sin(p)+.016*sin(2.*p+1.1)+.012*sin(u*9.);}
#endif`)
  .replace('#include <beginnormal_vertex>',`#include <beginnormal_vertex>
#ifdef K_curtain
float dd,o_=smoothstep(0.,1.,clamp(open*1.12-cu.y*.12,0.,1.)),kk=mix(1.,.155,o_),am=(1.+.18*cu.y)*(1.+o_*.55),ff=fold(cu.x,dd)*am+.02*sin(t*.5+cu.x*7.)*cu.y*(1.-open)+o_*.10*sin(33.*cu.x+.6);dd=dd*am+o_*3.3*cos(33.*cu.x+.6);
vec2 tg=vec2(-cu.z*3.60*kk,dd),nn=normalize(vec2(-tg.y,tg.x));if(nn.y<0.)nn=-nn;objectNormal=vec3(nn.x,0.,-nn.y);
#endif`)
  .replace('#include <begin_vertex>',`#include <begin_vertex>
#ifdef K_curtain
transformed=vec3(cu.z*(3.42-3.60*cu.x*kk),mix(3.59,.315,cu.y),-(.84+ff));vC=vec2(mix(ff/am/.09,sin(33.*cu.x+.6),o_*.8),cu.y);
#endif`)
  .replace('#include <project_vertex>',`#include <project_vertex>
vec4 wp_=vec4(transformed,1.);
#ifdef USE_INSTANCING
wp_=instanceMatrix*wp_;
#endif
vW=(modelMatrix*wp_).xyz;vH=vec3(0.);vS=vec3(0.);vBD=vec2(0.);
#ifdef K_vtx
vH=pow(lc.rgb*lc.a,vec3(2.4))*16.;vS=pow(ls.rgb*ls.a,vec3(2.4))*16.;vBD=pow(lb.rg,vec2(2.4))*16.;
#endif
#ifdef K_flat
vLm=uvl;
#endif
#ifdef K_seat
vec3 wn_=normalize(mat3(instanceMatrix)*objectNormal);float a_=ao.x*ao.x*.75+ao.x*.25;vH=cube(wn_,0).rgb*a_;vS=cube(wn_,1).rgb*a_;vBD=cube(wn_,2).rg*a_;
#endif`);
  s.fragmentShader=def+s.fragmentShader.replace('#include <common>',`#include <common>
varying vec3 vW,vH,vS;varying vec2 vBD,vLm,vC;uniform float uH,uB,uD;uniform vec3 uS0,uS1,uS2,uB0,uB1,uBC;uniform sampler2D l0,l1,l2;
vec3 boxed(vec3 d){vec3 a=(uB1-vW)/d,b=(uB0-vW)/d;vec3 f=max(a,b);float t=max(.01,min(min(f.x,f.y),f.z));return vW+d*t-uBC;}`)
  .replace('#include <envmap_physical_pars_fragment>',T.ShaderChunk.envmap_physical_pars_fragment.replace('reflectVec = inverseTransformDirection( reflectVec, viewMatrix );','reflectVec = boxed(normalize(inverseTransformDirection( reflectVec, viewMatrix )));'))
  .replace('#include <color_fragment>',`#include <color_fragment>
#ifdef K_curtain
if(vC.y>.968)diffuseColor.rgb=vec3(.60,.34,.09)*(.75+.25*sin(vW.x*420.));
#endif`)
  .replace('#include <lights_fragment_end>',`#include <lights_fragment_end>
vec3 H_=vH,S_=vS;vec2 BD_=vBD;
#ifdef K_flat
H_=pow(texture2D(l0,vLm).rgb,vec3(2.4))*16.;S_=pow(texture2D(l2,vLm).rgb,vec3(2.4))*16.;BD_=pow(texture2D(l1,vLm).rg,vec2(2.4))*16.;
#endif
#ifdef K_plain
H_=vec3(.3,.22,.15);S_=vec3(.03);BD_=vec2(.05);
#endif
#ifdef K_curtain
{vec3 wn=inverseTransformDirection(normal,viewMatrix);float oc=.30+.70*smoothstep(-1.,.9,vC.x),h=vW.y-.32;H_=vec3(1.,.62,.34)*.13*oc*(.55+.45*-wn.z)*(.8+.05*h);BD_.x=oc*(.95*exp(-h*2.1)+.17*exp(-h*.45))*(.62+.38*abs(wn.x));BD_.y=.01;S_=vec3(.030)*oc*(.5+.5*abs(wn.x));}
#endif

#ifdef K_seat
H_*=1.45;
#endif
vec3 L=(H_*1.35+vec3(.030,.020,.012))*uH+vec3(1.18,.78,.46)*BD_.x*uB+vec3(1.1,.80,.56)*BD_.y*uD+S_.r*uS0+S_.g*uS1+S_.b*uS2;
float lum=dot(L,vec3(.3,.5,.2));
#ifdef USE_NORMALMAP
{vec3 lp=mix(vec3(0.,2.9,-.4),vec3(clamp(vW.x,-2.6,3.6),3.2,vW.z),step(.25,uH));vec3 ld=normalize((viewMatrix*vec4(lp,1.)).xyz+vViewPosition);float a=dot(normal,ld),b=dot(nonPerturbedNormal,ld);L*=clamp((a+.5)/(max(b,0.)+.5),.5,1.45);}
#endif
reflectedLight.indirectDiffuse=material.diffuseColor*L;{vec3 sp=reflectedLight.indirectSpecular;float q=mix(.75,.30,uH);sp=mix(sp,material.specularColor*dot(sp,vec3(.55))*1.5*L/max(lum,1e-4),q);reflectedLight.indirectSpecular=sp*clamp(lum*1.7,0.,1.2);}`)
  .replace('#include <tonemapping_fragment>','').replace('#include <colorspace_fragment>','')};
 m.customProgramCacheKey=()=>'room'+kind;return m}
async function loadRoom(){
 const J=async f=>{const r=await fetch(f);if(!r.ok)throw Error(f+' '+r.status);return r};
 const[mj,bin,pj,fv]=await Promise.all([J('screen.json').then(r=>r.json()),J('shapes-room.bin').then(r=>r.arrayBuffer()),J('pictures-room.json').then(r=>r.json()),J('film.mp4').then(r=>r.blob())]);
 const np=await Promise.all(pj.map(async p=>{const b=atob(p.src.slice(p.src.indexOf(',')+1)),a=new Uint8Array(b.length);for(let i=0;i<a.length;i++)a[i]=b.charCodeAt(i);const bm=await createImageBitmap(new Blob([a],{type:'image/webp'}),{imageOrientation:'flipY',premultiplyAlpha:'none',colorSpaceConversion:'none'});const t=new T.Texture(bm);t.flipY=false;t.wrapS=t.wrapT=T.RepeatWrapping;t.anisotropy=AN;t.colorSpace=p.kind==='n'?T.NoColorSpace:T.SRGBColorSpace;t.needsUpdate=true;return t}));
 RM=mj;RM.tx=[...TX,...np];const n=np.length;RU.l0.value=np[n-3];RU.l1.value=np[n-2];RU.l2.value=np[n-1];
 const g=new T.Group(),arr=(o,k,A)=>new A(bin,o,k),mats={},gm=(i,k)=>mats[i+k]??=rmat(RM.mats[i],k),I=RM.info;
 const geom=m=>{const q=new T.BufferGeometry(),s=arr(m.p,m.nv*4,Uint16Array),P=new Float32Array(m.nv*3);for(let i=0;i<m.nv;i++)for(let k=0;k<3;k++)P[i*3+k]=m.lo[k]+s[i*4+k]/65535*(m.hi[k]-m.lo[k]);q.setAttribute('position',new T.BufferAttribute(P,3));q.setAttribute('normal',new T.BufferAttribute(arr(m.n,m.nv*4,Int8Array),4,true));q.setAttribute('uv',new T.BufferAttribute(arr(m.u,m.nv*2,Float32Array),2));if(m.l!=null)q.setAttribute('uvl',new T.BufferAttribute(arr(m.l,m.nv*2,Uint16Array),2,true));for(const[k,a]of[['c','lc'],['s','ls'],['b','lb'],['a','ao']])if(m[k]!=null)q.setAttribute(a,new T.BufferAttribute(arr(m[k],m.nv*4,Uint8Array),4,true));q.setIndex(new T.BufferAttribute(arr(m.i,m.ni,m.w?Uint32Array:Uint16Array),1));q.computeBoundingSphere();return q};
 // the film and what it does to the room
 // two reels on one projector: the ads, then the film
 const reel=f=>{const v=document.createElement('video');v.src=URL.createObjectURL(f);v.playsInline=true;v.preload='auto';v.setAttribute('playsinline','');const vt=new T.VideoTexture(v);vt.colorSpace=T.NoColorSpace;vt.minFilter=T.LinearFilter;vt.generateMipmaps=false;return{v,vt}};const main=reel(fv),v=main.v,vt=main.vt;RU.film.value=vt;
 const lc=document.createElement('canvas');lc.width=24;lc.height=10;const lt=new T.CanvasTexture(lc);lt.colorSpace=T.NoColorSpace;RU.low.value=lt;const ac=document.createElement('canvas');ac.width=3;ac.height=1;FILM={v,vt,lc:lc.getContext('2d'),lt,ac:ac.getContext('2d',{willReadFrequently:true}),on:0,c:[v3(0,0,0),v3(0,0,0),v3(0,0,0)],film:main,pre:null,pre2:null,use(k){const q=FILM[k];FILM.v=q.v;FILM.vt=q.vt;RU.film.value=q.vt;FILM.cur=k}};
 J('ads.mp4').then(r=>r.blob()).then(f=>{FILM.pre=reel(f);if(AC)filmSound()}).catch(()=>FILM.noads=1).then(()=>J('ads2.mp4')).then(r=>r.blob()).then(f=>{FILM.pre2=reel(f);if(AC)filmSound()}).catch(()=>{});
 const sm_=new T.ShaderMaterial({uniforms:{...RU,on:{value:0}},vertexShader:'varying vec2 v;void main(){v=uv;gl_Position=projectionMatrix*modelViewMatrix*vec4(position,1.);}',fragmentShader:`varying vec2 v;uniform sampler2D film;uniform float on,uH,uB;void main(){vec3 c=pow(texture2D(film,v*vec2(.996,.988)+vec2(.002,.008)).rgb,vec3(2.2));vec2 d=v-.5;gl_FragColor=vec4(c*on*2.15*(1.-dot(d,d)*.35)+vec3(.9,.72,.5)*(.10*uH+.02*uB)*(1.-.88*on)+on*vec3(.0035,.0036,.004),1.-on);}`,side:T.DoubleSide,blending:T.NoBlending});
 room={g,mats,sm:sm_,em:[]};
 for(const m of RM.mesh){const e=RM.mats[m.m];const o=new T.Mesh(geom(m),e.name==='screen'?sm_:gm(m.m,m.k));o.name=e.name;g.add(o)}
 // ninety-six seats
 const pr=new Float32Array(18*RM.probe.H.length*4);for(let s=0;s<RM.probe.H.length;s++)for(let f=0;f<6;f++){const o=(s*18+f*3)*4;pr.set([...RM.probe.H[s][f],1,...RM.probe.S[s][f],1,RM.probe.B[s][f],RM.probe.D[s][f],0,1],o)}
 const pt=new T.DataTexture(pr,18,RM.probe.H.length,T.RGBAFormat,T.FloatType);pt.needsUpdate=true;RU.probe.value=pt;
 const spot=I.spots,inst=(L,ids,pos)=>L.map(m=>{const q=geom(m);q.setAttribute('iid',new T.InstancedBufferAttribute(new Float32Array(ids),1));const o=new T.InstancedMesh(q,gm(m.m,'seat'),ids.length);pos.forEach((M,i)=>o.setMatrixAt(i,M));o.frustumCulled=false;g.add(o);return o});
 const at_=s=>new T.Matrix4().makeTranslation(s[0],s[2],-s[1]),ids=spot.map((_,i)=>i);inst(RM.seat.SBACK,ids,spot.map(at_));room.pan=inst(RM.seat.SPAN,ids,spot.map(s=>at_(s)));const pv=[I.piv[0],I.piv[2],-I.piv[1]];
 room.fold=(i,k)=>{const M=at_(spot[i]).multiply(new T.Matrix4().makeTranslation(...pv)).multiply(new T.Matrix4().makeRotationX(I.up*k)).multiply(new T.Matrix4().makeTranslation(-pv[0],-pv[1],-pv[2]));room.pan.forEach(o=>{o.setMatrixAt(i,M);o.instanceMatrix.needsUpdate=true})};ids.forEach(i=>room.fold(i,1));
 inst(RM.seat.SSIDE,I.sides.map(s=>s[3]*5+s[5]),I.sides.map(at_));
 // the curtain
 {const e=RM.mats.find(m=>m.name==='velvet'),cm=rmat(e,'curtain');for(const s of[-1,1]){const n=touch?560:900,m=18,q=new T.BufferGeometry(),C=new Float32Array((n+1)*(m+1)*3),uv=new Float32Array((n+1)*(m+1)*2),ix=[];let k=0;for(let j=0;j<=m;j++)for(let i=0;i<=n;i++,k++){C.set([i/n,j/m,s],k*3);uv.set([i/n*5.32*1.8/.8,-j/m*4.7/.8],k*2);if(i<n&&j<m)ix.push(k,k+n+1,k+n+2,k,k+n+2,k+1)}q.setAttribute('position',new T.BufferAttribute(new Float32Array(C.length),3));q.setAttribute('normal',new T.BufferAttribute(new Float32Array(C.length).fill(1),3));q.setAttribute('cu',new T.BufferAttribute(C,3));q.setAttribute('uv',new T.BufferAttribute(uv,2));q.setIndex(ix);const o=new T.Mesh(q,cm);o.frustumCulled=false;g.add(o)}room.cm=cm}
 // light from the booth, carrying the picture's colours, and the dust in it
 {const[bx,by,bz]=I.booth,[sw,sh,sz,sy]=I.screen,a=[bx,bz,-(by-.1)],P=[],UV=[],tri=(p,q)=>{P.push(...a,...p[0],...q[0]);UV.push(p[1],p[2],0,p[1],p[2],1,q[1],q[2],1)},pt_=(u,w)=>[[sw/2-u*sw,sz+w*sh,-(sy+.05)],u,w];for(let i=0;i<=16;i++)for(let j=0;j<4;j++)tri(pt_(i/16,j/4),pt_(i/16,(j+1)/4));for(let j=0;j<=8;j++)for(let i=0;i<6;i++)tri(pt_(i/6,j/8),pt_((i+1)/6,j/8));const q=new T.BufferGeometry();q.setAttribute('position',new T.Float32BufferAttribute(P,3));q.setAttribute('q',new T.Float32BufferAttribute(UV,3));
 const bm=new T.ShaderMaterial({uniforms:RU,transparent:true,depthWrite:false,...ADD,side:T.DoubleSide,vertexShader:'attribute vec3 q;varying vec3 vq,w;void main(){vq=q;w=position;gl_Position=projectionMatrix*modelViewMatrix*vec4(position,1.);}',fragmentShader:`varying vec3 vq,w;uniform sampler2D low;uniform float beam,t;float h(vec3 p){p=fract(p*.1031);p+=dot(p,p.zyx+31.32);return fract((p.x+p.y)*p.z);}float n(vec3 p){vec3 i=floor(p),f=fract(p);f=f*f*(3.-2.*f);return mix(mix(mix(h(i),h(i+vec3(1,0,0)),f.x),mix(h(i+vec3(0,1,0)),h(i+vec3(1,1,0)),f.x),f.y),mix(mix(h(i+vec3(0,0,1)),h(i+vec3(1,0,1)),f.x),mix(h(i+vec3(0,1,1)),h(i+vec3(1,1,1)),f.x),f.y),f.z);}void main(){float z=vq.z;vec2 uv=z>.001?vq.xy:vq.xy;vec3 c=pow(texture2D(low,uv).rgb,vec3(2.2));float s=n(w*1.3+vec3(t*.05,t*.03,t*.11))*.65+n(w*4.+vec3(0.,t*.09,0.))*.35;float f=smoothstep(.97,.45,z)*(1./(z*z*9.+.10));vec2 ed=smoothstep(vec2(0.),vec2(.16),uv)*smoothstep(vec2(1.),vec2(.84),uv);gl_FragColor=vec4(c*f*(.35+s)*.0085*beam*(.12+.88*ed.x*ed.y),1.);}`});const o=new T.Mesh(q,bm);o.frustumCulled=false;o.renderOrder=6;g.add(o);
 const N=touch?260:520,dp=new Float32Array(N*4);for(let i=0;i<N;i++){const z=.05+.75*Math.random();dp.set([Math.random(),Math.random(),z,Math.random()],i*4)}const dq=new T.BufferGeometry();dq.setAttribute('position',new T.BufferAttribute(new Float32Array(N*3),3));dq.setAttribute('d',new T.BufferAttribute(dp,4));const dm_=new T.ShaderMaterial({uniforms:RU,transparent:true,depthWrite:false,...ADD,vertexShader:`attribute vec4 d;uniform float t;uniform sampler2D low;varying vec3 c;void main(){vec2 u=fract(d.xy+vec2(sin(t*.05+d.w*40.)*.04,t*.004*(d.w-.3)));vec3 a=vec3(${a.map(v=>v.toFixed(3)).join(',')}),b=vec3(${(sw/2).toFixed(3)}-u.x*${sw.toFixed(3)},${sz.toFixed(3)}+u.y*${sh.toFixed(3)},-.4);vec4 p=modelViewMatrix*vec4(mix(a,b,d.z),1.);c=pow(texture2D(low,u).rgb,vec3(2.2))*(.3+.7*d.w)/(d.z*2.+.3);gl_Position=projectionMatrix*p;gl_PointSize=clamp(9./-p.z,1.,3.5);}`,fragmentShader:'varying vec3 c;uniform float beam;void main(){vec2 q=gl_PointCoord-.5;gl_FragColor=vec4(c*beam*.55*smoothstep(.5,.1,length(q)),1.);}'});const dd=new T.Points(dq,dm_);dd.frustumCulled=false;dd.renderOrder=7;g.add(dd)}
 // a lamp that points out your row
 {const c=document.createElement('canvas');c.width=c.height=64;const x=c.getContext('2d'),r=x.createRadialGradient(32,32,0,32,32,32);r.addColorStop(0,'rgba(255,190,110,.55)');r.addColorStop(.07,'rgba(255,170,85,.16)');r.addColorStop(.22,'rgba(255,160,75,.045)');r.addColorStop(.55,'rgba(255,150,65,.010)');r.addColorStop(1,'rgba(255,150,65,0)');x.fillStyle=r;x.fillRect(0,0,64,64);room.glow=new T.Sprite(new T.SpriteMaterial({map:new T.CanvasTexture(c),blending:T.AdditiveBlending,depthWrite:false,transparent:true}));room.glow.scale.setScalar(.8);g.add(room.glow)}
 for(const m of Object.values(mats))if(m.emissive&&m.emissiveIntensity&&(m.emissive.r||m.emissiveMap))room.em.push(m);
 g.visible=false;scene.add(g);emissives();
 // what shiny things in here reflect
 const rt=new T.WebGLCubeRenderTarget(256,{type:T.HalfFloatType}),cc=new T.CubeCamera(.05,40,rt);cc.position.set(0,2.3,-5.6);scene.add(cc);const vis=groups.map(q=>q.visible);groups.forEach(q=>q.visible=false);g.visible=true;const bk=buck.visible,tv=ticket.visible;buck.visible=ticket.visible=false;U.mirOn.value=0;for(let k=0;k<2;k++){cc.update(R,scene);const pm=new T.PMREMGenerator(R);room.env=pm.fromCubemap(rt.texture).texture;pm.dispose();for(const m of[...Object.values(mats),room.cm]){m.envMap=room.env;m.envMapIntensity=m.metalness===1?2:1}}g.visible=inRoom;groups.forEach((q,i)=>q.visible=vis[i]);buck.visible=bk;ticket.visible=tv;scene.remove(cc);rt.dispose()}
function emissives(){const h=RU.uH.value,b=RU.uB.value;for(const m of room.em){const n=m.name;m.emissiveIntensity=n==='bulb'?14*h:n==='cove2'?22*h:n==='shade'?2.3*h:n==='dome'?3.*h:n==='footbulb'?1.6*b:n==='shell'?.85*h:n==='star'?2.3-.7*h:n==='stepglow'?.75:n==='s_exit'?.8:n.startsWith('row')?1.1:0}}
// ── moving about in here. Same rake as the model
const flo=z=>{const y=-z,I=RM.info,a=I.row0-.35;return y<a?0:I.rise*Math.min(I.rows,Math.floor((y-a)/I.pitch)+1)};
const rblock=(x,z)=>{const y=-z,I=RM.info;if(Math.abs(x)>5.82||y>14.95||y<2.95+.0*x)return true;const r=Math.floor((y-(I.row0-.35))/I.pitch);if(r>=0&&r<I.rows&&Math.abs(x)>I.ax-.12&&Math.abs(x)<I.ax+4.08){const s=I.row0+r*I.pitch+.16;return y>s-.30&&y<s+.36}return false};
const mySeat=()=>{if(!have)return null;const[r,s]=have.seat,i=r*5+4-s,p=RM.info.spots[i];return{i,r,x:p[0],y:p[1],z:p[2],name:'ABCDEFGH'[r]+(s+1)}};
const dip=async f=>{fadeT=0;await new Promise(r=>setTimeout(r,900));await f();await new Promise(r=>setTimeout(r,120));fadeT=1};
async function enter(){if(mode!=='walk')return;mode='move';nzz('lowpass',140,1,.5,.16);nzz('bandpass',620,2,.12,.3,.05,.6);const a=Math.sin(yaw),c=Math.cos(yaw);glide(v3(pos.x-a*.35,1.63,pos.z-c*.35),v3(pos.x-a*4,1.6,pos.z-c*4),.9,62);await dip(async()=>{if(!room){say('one moment, they are opening up',60000);try{await(loading??=loadRoom())}catch(e){loading=null;say('the room did not load. try the door again');mode='walk';return}say('',1)}
  inRoom=true;groups.forEach(g=>g.visible=false);room.g.visible=true;resetShow();tw=null;pos.set(3.35,flo(-14.4)+1.63,-14.45);yaw=ty=PI-.12;pitch=tp=-.02;vel.set(0,0,0);setFov(62);mode='walk';const s=mySeat();say(`row ${s.name[0]}, seat ${s.name.slice(1)}. walk down to the lamp`,5200)})}
async function leaveRoom(){mode='move';nzz('bandpass',620,2,.12,.3,.05,.6);await dip(()=>{resetShow();FILM.v.pause();inRoom=false;room.g.visible=false;groups.forEach(g=>g.visible=true);const n=have?have.film[2]:1,[x,z]=[[7.15,-8.15],[9.85,-8.15],[9.85,-6.05],[7.15,-6.05]][n-1],f=z<-7?1:-1;pos.set(x,1.63,z+f*.6);yaw=ty=f>0?PI:0;pitch=tp=0;setFov(62);mode='walk'})}
function resetShow(){show={st:'idle',t:0,seat:null};RU.uH.value=RU.uB.value=1;RU.open.value=0;FILM.on=0;for(const q of[FILM.pre,FILM.pre2,FILM.film])if(q){q.v.pause();try{q.v.currentTime=0}catch{}}FILM.use('film');RU.beam.value=0;for(let i=0;i<RM.probe.H.length;i++)room.fold(i,1)}
const filmFov=()=>{const s=mySeat(),d=s.y-.32,a=cam.aspect,h=2*Math.atan(8.7/2/(a<1?.97:a>2?.60:.72)/d),v=2*Math.atan(Math.tan(h/2)/a)*180/PI;return clamp(a<1?v/1.28:v,24,72)};
function sit(){if(show.st==='over')resetShow();const s=mySeat(),lane=-(s.y-.52),fl=s.z;mode='move';document.exitPointerLock?.();filmSound();if(show.st==='idle')for(const q of[FILM.pre,FILM.pre2,FILM.film]){if(!q)continue;const v=q.v,p=v.play();p?.then?.(()=>{if(!FILM.on||FILM.v!==v){v.pause();v.currentTime=0}}).catch(()=>{})}
 const go=()=>{glide(v3(s.x,fl+1.55,lane),v3(s.x,fl+1.5,lane+4),.75,60,()=>{show.seat=s.i;show.f=1;nzz('lowpass',220,1,.35,.12,.18,.3);nzz('bandpass',900,3,.05,.05,.2,.3);glide(v3(s.x,fl+1.17,-(s.y+.03)),v3(0,2.78,-.3),1.15,56,()=>{mode='seat';ty=yaw;tp=pitch;if(show.st==='idle')show={...show,st:'house',t:0}})})};
 const d=Math.hypot(pos.x-s.x,pos.z-lane);if(d<.5)return go();const mid=v3(Math.sign(s.x)*Math.max(.5,Math.min(Math.abs(pos.x),Math.abs(pos.x)>4.6?5:.5)),fl+1.63,lane);const w=()=>{steps(d*.8);glide(v3(s.x,fl+1.6,lane),v3(s.x+Math.sign(s.x-pos.x||1)*3,fl+1.5,lane),clamp(Math.abs(pos.x-s.x)*.55,.4,2.6),60,go)};Math.hypot(pos.x-mid.x,pos.z-mid.z)>.3?glide(mid,v3(s.x,fl+1.5,lane),.6,60,w):w()}
const steps=d=>{const n=Math.floor(d/.6);for(let i=0;i<n;i++)setTimeout(step,i*330)};
function stand(){const s=mySeat();mode='move';glide(v3(s.x,s.z+1.62,-(s.y-.50)),v3(s.x*.5,2.6,0),.8,62,()=>{show.f=0;nzz('lowpass',300,1,.3,.09,0,.3);mode='walk'})}
function filmSound(){if(!AC)return;try{if(!FILM.gain){const g=FILM.gain=AC.createGain(),w=AC.createGain(),sh=FILM.shelf=AC.createBiquadFilter();sh.type='lowshelf';sh.frequency.value=110;sh.gain.value=4;w.gain.value=.22;sh.connect(g).connect(out);g.connect(w).connect(wet)}for(const q of[FILM.pre,FILM.pre2,FILM.film])if(q&&!q.src){q.src=AC.createMediaElementSource(q.v);q.src.connect(FILM.shelf)}}catch{}}
function motor(d){for(let i=0;i<d*9;i++)nzz('bandpass',240+30*Math.sin(i),3,.05,.16,i/9,.5);for(let i=0;i<7;i++)nzz('bandpass',1500+Math.random()*900,9,.012,.12,Math.random()*d,.6)}
let roomT=0,exp=1;
function roomTick(dt,t){const I=RM.info,s=show;s.t+=dt;const to=(u,v,k)=>u.value+=(v-u.value)*(1-Math.exp(-dt*k));
 // sit down: the lights think about it, go, and the curtain opens on the film
 if(s.st==='house'){to(RU.uH,s.t>1.4?(s.t>4.6?0:.38):1,s.t>4.6?.62:.9);if(s.t>8.2&&(FILM.pre||FILM.noads||s.t>25)){s.st='curtain';s.t=0;motor(6)}}
 else if(s.st==='curtain'){to(RU.uH,.05,.9);to(RU.uB,0,s.t>1.2?.55:0);RU.open.value=clamp(s.t/6.2,0,1);if(s.t>3.4&&!FILM.on){FILM.use(FILM.pre?'pre':'film');if(FILM.pre)say('a few words first. you can skip them in the top corner',4600);FILM.on=1;FILM.v.currentTime=0;FILM.v.play().catch(()=>{});ton(58,.05,.5,0,'sawtooth',72)}if(s.t>6.2){s.st=FILM.cur==='pre'?'pre':'film';s.t=0}}
 // the ads run with the lights nearly down; then a breath of dark, and the film
 else if(s.st==='pre'){to(RU.uH,.05,.8);to(RU.uB,0,.8);const v=FILM.v,over=v.ended||v.duration&&v.currentTime>v.duration-.08;if(over&&!s.skip&&FILM.cur==='pre'&&FILM.pre2){v.pause();FILM.use('pre2');const q=FILM.v;q.currentTime=0;say('flashing lights in this next one',3600);q.play().catch(()=>{if(show.st==='pre'&&FILM.v===q)show.skip=1})}else if(s.skip||over){s.skip=0;s.st='gap';s.t=0;FILM.on=0}}
 else if(s.st==='gap'){to(RU.uH,0,2);if(FILM.cur!=='film'&&s.t>.5){FILM.v.pause();FILM.use('film')}if(s.t>1.5){FILM.v.currentTime=0;FILM.v.play().catch(()=>{});FILM.on=1;s.st='film';s.t=0}}
 else if(s.st==='film'){to(RU.uH,0,1);to(RU.uB,0,.8);if(FILM.v.ended||FILM.v.duration&&FILM.v.currentTime>FILM.v.duration-.15){s.st='end';s.t=0;FILM.on=0;motor(6)}}
 else if(s.st==='end'){to(RU.uH,.85,.35);to(RU.uB,1,.4);RU.open.value=1-clamp((s.t-.6)/6,0,1);if(s.t>1.5&&!s.said){s.said=1;say('that is as far as this preview goes. you were watching Sintel, by the Blender Foundation',7500)}if(s.t>8){s.st='over'}}
 if(s.seat!=null){s.k=lerp(s.k??1,s.f?0:1,1-Math.exp(-dt*(s.f?6:9)));room.fold(s.seat,s.k)}
 if(FILM.on&&t-roomT>.04){roomT=t;const v=FILM.v;if(v.readyState>=2){FILM.ac.drawImage(v,0,0,3,1);const d=FILM.ac.getImageData(0,0,3,1).data;for(let i=0;i<3;i++)FILM.c[i].set(...[0,1,2].map(k=>Math.pow(d[i*4+k]/255,2.2)));FILM.lc.drawImage(v,0,0,24,10);FILM.lt.needsUpdate=true}}
 const G_=FILM.on?7.6:0,k=1-Math.exp(-dt*11);[RU.uS0,RU.uS1,RU.uS2].forEach((u,i)=>{u.value.r+=(FILM.c[i].x*G_-u.value.r)*k;u.value.g+=(FILM.c[i].y*G_-u.value.g)*k;u.value.b+=(FILM.c[i].z*G_-u.value.b)*k});
 room.sm.uniforms.on.value=lerp(room.sm.uniforms.on.value,FILM.on,1-Math.exp(-dt*5));RU.beam.value=lerp(RU.beam.value,FILM.on,1-Math.exp(-dt*3));emissives();exp=lerp(exp,RU.uH.value<.2?1.22:1,1-Math.exp(-dt*.5));
 const m=mySeat();room.glow.visible=mode==='walk'&&!!m&&!FILM.on;if(m){const sx=Math.sign(m.x);room.glow.position.set(sx*(I.ax-.13),m.z+.46,-(m.y-.02));room.glow.material.opacity=.50+.35*Math.sin(t*3.2)}
 if(mode==='seat'&&!tw&&(s.st==='curtain'||s.st==='pre'||s.st==='gap'||s.st==='film'))setFov(lerp(fov,filmFov(),1-Math.exp(-dt*.42)));
 const L=RU.uH.value,a=RU.uS0.value,b=RU.uS1.value,c=RU.uS2.value;AMB.value.setRGB(.55*L+.05*(a.r+b.r+c.r)+.02,.55*L+.05*(a.g+b.g+c.g)+.018,.55*L+.05*(a.b+b.b+c.b)+.016)}

const keys={};addEventListener('keydown',e=>{const k=e.key.toLowerCase();if(mode==='cover'){return}keys[k]=1;if(k==='e'&&!e.repeat)cur?.[1]();if(k==='f'&&!e.repeat)eat();if(k==='escape'&&mode==='kiosk'&&page!=='printing')away();if(/^arrow| /.test(k))e.preventDefault()});addEventListener('keyup',e=>keys[e.key.toLowerCase()]=0);addEventListener('blur',()=>{for(const k in keys)keys[k]=0});
let lock=false;document.addEventListener('pointerlockchange',()=>lock=document.pointerLockElement===cv);let idle=0;for(const n of['pointermove','pointerdown','keydown'])addEventListener(n,()=>idle=0,true);const turn=(x,y)=>{if(mode!=='walk'&&mode!=='seat'||tw)return;ty-=x;tp=clamp(tp-y,-1.3,1.3)};document.addEventListener('mousemove',e=>{if(lock)turn(clamp(e.movementX,-160,160)*.0019,clamp(e.movementY,-160,160)*.0019)});
const PT=new Map();let jx=0,jy=0,jid=null;const ray=new T.Raycaster();
function kpick(e){ray.setFromCamera(new T.Vector2(e.clientX/innerWidth*2-1,1-e.clientY/innerHeight*2),cam);const h=ray.intersectObjects(byName.kiosk||[])[0];if(!h||h.point.z>-1.2)return null;const x=h.uv.x*900,y=(1-h.uv.y)*1400;return hits.findLast(b=>x>=b[0]&&x<=b[0]+b[2]&&y>=b[1]&&y<=b[1]+b[3])}
cv.addEventListener('pointerdown',e=>{cv.focus({preventScroll:true});try{cv.setPointerCapture(e.pointerId)}catch{}const p={x:e.clientX,y:e.clientY,sx:e.clientX,sy:e.clientY,t:performance.now()};PT.set(e.pointerId,p);if(e.pointerType==='touch'&&mode==='walk'&&jid===null&&e.clientX<innerWidth*.42&&e.clientY>innerHeight*.45){jid=e.pointerId;p.j=1}});
cv.addEventListener('pointermove',e=>{const p=PT.get(e.pointerId);if(mode==='kiosk'){const h=kpick(e),n=h?.n??null;cv.style.cursor=h?'pointer':'default';if(e.pointerType==='mouse'&&page==='list'&&n!==over&&down===null){over=n;draw()}}else cv.style.cursor='';if(!p)return;if(p.j){jx=clamp((e.clientX-p.sx)/46,-1,1);jy=clamp((e.clientY-p.sy)/46,-1,1);$('joy').firstElementChild.style.transform=`translate(${jx*30}px,${jy*30}px)`}else if(!lock)turn(-(e.clientX-p.x)*.0046,-(e.clientY-p.y)*.0042);p.x=e.clientX;p.y=e.clientY});
const up_=e=>{const p=PT.get(e.pointerId);PT.delete(e.pointerId);if(!p)return;if(p.j){jid=null;jx=jy=0;$('joy').firstElementChild.style.transform=''}if(e.type==='pointerup'&&Math.hypot(e.clientX-p.sx,e.clientY-p.sy)<10&&performance.now()-p.t<500){if(mode==='kiosk'&&!tw){kpick(e)?.[4]()}else if(mode==='walk'||mode==='seat'){if(e.pointerType==='mouse'&&!lock&&mode==='walk')try{cv.requestPointerLock()?.catch?.(()=>{})}catch{}else if(corn&&e.clientX>innerWidth*.5&&e.clientY>innerHeight*.55)eat()}}};cv.addEventListener('pointerup',up_);cv.addEventListener('pointercancel',up_);
$('skip').onclick=()=>{show.skip=1;cv.focus({preventScroll:true})};$('hint').onclick=()=>{cur?.[1]();cv.focus({preventScroll:true})};$('snd').onclick=()=>{on=!on;if(out)out.gain.value=on?.8:0;$('snd').textContent=on?'sound on':'sound off'};const ql=()=>$('qual').textContent='quality: '+['low','medium','high'][Q];$('qual').onclick=()=>{Q=(Q+2)%3;ql();size()};ql();
function walk(dt){let f=(keys.w||keys.arrowup?1:0)-(keys.s||keys.arrowdown?1:0)-jy,s=(keys.d||keys.arrowright?1:0)-(keys.a||keys.arrowleft?1:0)+jx;const l=Math.hypot(f,s);if(l>1){f/=l;s/=l}const sp=keys.shift?3.7:2.05,a=Math.sin(yaw),c=Math.cos(yaw),k=1-Math.exp(-dt*(l>.05?7:10));vel.x=lerp(vel.x,(-a*f+c*s)*sp,k);vel.z=lerp(vel.z,(-c*f-a*s)*sp,k);const n=Math.ceil(Math.max(1,vel.length()*dt/.1));for(let i=0;i<n;i++){const dx=vel.x*dt/n,dz=vel.z*dt/n;blocked(pos.x+dx,pos.z)?vel.x*=.4:pos.x+=dx;blocked(pos.x,pos.z+dz)?vel.z*=.4:pos.z+=dz}
 if(inRoom){const g=flo(pos.z)+1.63;pos.y=lerp(pos.y,g,1-Math.exp(-dt*9))}const v=Math.hypot(vel.x,vel.z);sd+=v*dt;if(sd>(keys.shift?.92:.74)){sd=0;step()}bob+=v*dt*PI/.74;return v}
let popT=0,vis=0;
function tick(dt,t){U.time.value=t;let v=0;{const h=!(inRoom&&show.st==='pre');if($('skip').hidden!==h)$('skip').hidden=h}
 if(tw){tw.t+=dt/tw.d;const k=ease(Math.min(1,tw.t));pos.lerpVectors(tw.a,tw.b,k);yaw=ty=lerp(tw.y0,tw.y1,k);pitch=tp=lerp(tw.p0,tw.p1,k);setFov(lerp(tw.f0,tw.f1,k));if(tw.t>=1){const d=tw.done;tw=null;vel.set(0,0,0);d?.()}}
 else if(mode==='walk'){const k=1-Math.exp(-dt*26);yaw+=(ty-yaw)*k;pitch+=(tp-pitch)*k;v=walk(dt)}
 else if(mode==='seat'){const k=1-Math.exp(-dt*14);yaw+=(ty-yaw)*k;pitch+=(tp-pitch)*k}
 else if(mode==='cover'){const a=t*.05;pos.set(-.9+Math.sin(a)*.7,1.6,-1.9-Math.cos(a)*.35);[yaw,pitch]=lookAt(pos,v3(.35+Math.sin(a*.8)*.5,1.66,-9));}
 vis=lerp(vis,Math.min(1,v/2),1-Math.exp(-dt*7));cam.position.set(pos.x+Math.cos(yaw)*Math.sin(bob)*.012*vis,pos.y-Math.abs(Math.sin(bob))*.024*vis+Math.sin(t*1.1)*.0022,pos.z-Math.sin(yaw)*Math.sin(bob)*.012*vis);cam.rotation.set(pitch,yaw,Math.sin(bob)*.0026*vis);cam.updateMatrixWorld();
 // popcorn jumping under the lamp
 for(let i=0;i<14;i++){const p=(t*(.8+i%3*.13)+i*.41)%1.9,a=i*2.39,h=p<.55?.36*4*(p/.55)*(1-p/.55):-1;dm.position.set(-2.72+Math.cos(a)*.20*(.3+p),1.62+h*(.6+i%4*.13),-10.11+Math.sin(a)*.13*(.3+p));dm.rotation.set(p*9+i,p*7,0);dm.scale.setScalar(h>=0?.0145:0);dm.updateMatrix();pops.setMatrixAt(i,dm.matrix)}pops.instanceMatrix.needsUpdate=true;
 idle+=dt;if(inRoom)roomTick(dt,t);else AMB.value.setRGB(1,1,1);if(AC&&!inRoom&&t>popT){popT=t+.03+Math.random()**2*.42;const dx=-2.72-pos.x,dz=-10.1-pos.z,d=Math.hypot(dx,dz);const pan=(Math.cos(yaw)*dx-Math.sin(yaw)*dz)/(d+.6);nzz('bandpass',850+Math.random()*1900,2.6,.20/(1+d*d*.10),.022,0,.7,pan*.8)}
 if(rum)rum.gain.value=lerp(rum.gain.value,inRoom?(FILM.on?0:.08):on&&pos.x>5?.55:pos.x>2?.14:.05,.03);
 // the ticket: out of the slot, into your hand
 if(tk){if(tk.grab===undefined){tk.t+=dt/1.7;const k=Math.min(1,tk.t);ticket.rotation.set(0,PI/2,0);ticket.position.set(SLOT.x+.006+k*.012,SLOT.y-.046-Math.floor(k*24)/24*.085+.05,SLOT.z);if(k>=1&&page==='printing'){page='take';draw()}}else{tk.grab=Math.min(1,tk.grab+dt*1.1);const k=ease(tk.grab),e=v3(-Math.min(.17,Math.max(0,Math.tan(cam.fov*PI/360)*.40*cam.aspect-.095)),-.135,-.40).applyMatrix4(cam.matrixWorld);ticket.position.lerpVectors(tk.from,e,k);ticket.quaternion.slerp(cam.quaternion.clone().multiply(new T.Quaternion().setFromEuler(new T.Euler(-.42,.28,.10))),.12+k*.88);if(k>=1&&t>(tk.hold??=t+4.2)){tk.off=(tk.off||0)+dt*1.4;ticket.position.addScaledVector(v3(0,-1,0).applyQuaternion(cam.quaternion),ease(Math.min(1,tk.off))*.3);if(tk.off>=1){ticket.visible=false;tk=null}}}}
 if(buck.visible){reach=Math.min(1,(reach??1)+dt*1.8);munch=Math.max(0,munch-dt*1.5);const hw=Math.tan(cam.fov*PI/360)*.52*cam.aspect,m=Math.sin(Math.min(1,munch)*PI);buck.position.set(Math.min(.25,hw*.62)-m*.06,(mode==='seat'?-.46*Math.tan(cam.fov*PI/360)/.6-.06+m*.10:-.30)-(1-ease(reach))*.3+m*.07+Math.sin(bob)*.005*vis,-.52+m*.05);buck.rotation.set(.16+m*.12,-1.95,.05);const g=corn/9;buck.children.forEach(o=>{if(o.name==='k'){o.position.y=-(1-g)*.075;const s=.72+.28*g;o.scale.set(s,1,s)}})}
 cur=DO();const l=cur?cur[0]:'';if(l!==label){label=l;const h=$('hint');h.hidden=!l;h.textContent='';if(l){if(!touch){const b=document.createElement('b');b.textContent='E';h.append(b)}h.append(l)}}$('dot').hidden=mode!=='walk';$('hint').classList.toggle('low',mode==='kiosk'&&page!=='take');$('joy').hidden=!touch||mode!=='walk';fin.uniforms.t.value=t%60;fin.uniforms.ex.value=inRoom?exp:1;$('set').style.opacity=mode==='seat'&&idle>3?0:1;cv.classList.toggle('still',mode==='seat'&&idle>3);fin.uniforms.fade.value=fade=lerp(fade,fadeT,1-Math.exp(-dt*2.2))}
size();addEventListener('resize',size);
let last=0,slow=0,nf=0;function loop(n){requestAnimationFrame(loop);const dt=Math.min(.05,(n-last)/1000||0),raw=n-last;last=n;tick(dt,n/1000);render();
 // step the quality down by itself if this machine can't keep up
 if(mode==='walk'&&document.visibilityState==='visible'){nf++;if(raw>30)slow++;if(nf>150){if(slow>95&&Q>0){Q--;ql();size()}nf=slow=0}}}
$('bar').hidden=true;$('go').disabled=false;$('go').textContent='WALK IN';
$('go').onclick=()=>{setTimeout(()=>loading??=loadRoom().catch(e=>{loading=null;console.error(e)}),2500);audio();AC?.resume?.();$('cover').classList.add('out');setTimeout(()=>$('cover').hidden=true,1100);$('set').hidden=false;mode='move';glide(v3(-.25,1.63,-1.5),v3(.1,1.6,-9),1.5,62,()=>mode='walk');cv.focus({preventScroll:true})};
window.mid={q:n=>{Q=n;ql();size()},room:()=>loading??=loadRoom(),go:()=>{inRoom=true;groups.forEach(g=>g.visible=false);room.g.visible=true},RU,show:()=>show,film:()=>FILM,give:(f,a)=>{pickF=FILMS[f];have={film:pickF,seat:a};paper()},sit,enter,setShow:(st,t,h,b,o)=>{show.st=st;show.t=t;RU.uH.value=h;RU.uB.value=b;RU.open.value=o},at:(x,z,y,p=0,m='walk')=>{tw=null;mode=m;pos.set(x,1.63,z);yaw=ty=y;pitch=tp=p;setFov(62)},tick,render,st:()=>({mode,page,label,pos:pos.toArray().map(v=>+v.toFixed(2)),have:have&&have.film[1],corn,Q}),info:()=>R.info.render,cam,fade:()=>{fade=1},R};
requestAnimationFrame(loop);
