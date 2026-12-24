// the same views out of the approved web version
const{chromium}=require('/home/claude/.npm-global/lib/node_modules/playwright'),fs=require('fs'),http=require('http');const P='/home/claude/cine2/pub/';
(async()=>{const srv=http.createServer((q,r)=>{const n=q.url.split('?')[0],f=P+(n==='/'?'index.html':n.slice(1));if(!fs.existsSync(f)){r.writeHead(404);return r.end()}r.writeHead(200,{'content-type':{html:'text/html',json:'application/json',mp4:'video/mp4'}[f.split('.').pop()]||'application/octet-stream'});fs.createReadStream(f).pipe(r)}).listen(8125);
const b=await chromium.launch({executablePath:'/usr/bin/google-chrome',args:['--use-angle=swiftshader','--enable-unsafe-swiftshader','--ignore-gpu-blocklist']});const p=await(await b.newContext({viewport:{width:1280,height:720}})).newPage();p.on('pageerror',e=>console.log('PAGEERR',e.message));
await p.route('**/three.module.min.js',r=>r.fulfill({contentType:'text/javascript',headers:{'access-control-allow-origin':'*'},body:fs.readFileSync('/home/claude/cinema/node_modules/three/build/three.module.min.js')}));
await p.addInitScript(()=>{window.requestAnimationFrame=()=>0});
await p.goto('http://localhost:8125/');await p.waitForFunction(()=>window.mid,null,{timeout:200000,polling:500});await p.evaluate(()=>{for(const i of['cover','set','hint','dot'])document.getElementById(i).style.display='none';mid.fade();mid.q(2)});
let room=0;for(const v of JSON.parse(process.argv[2])){const[n,r,x,y,z,yaw,pitch,fov]=v;if(r&&!room){await p.evaluate(async()=>{await mid.room();mid.give(0,[4,6]);mid.go()});room=1}
await p.evaluate(([x,y,z,yaw,pitch,fov])=>{mid.cam.fov=fov;mid.cam.updateProjectionMatrix();mid.cam.position.set(x,y,z);mid.cam.rotation.set(pitch,yaw,0);mid.cam.updateMatrixWorld();mid.render();mid.render()},[x,y,z,yaw,pitch,fov]);await p.screenshot({path:`shots/r_${n}.png`})}
await b.close();srv.close()})();
