// midnite.club/login: the PC and Mac apps sign in here (Apple or Google), then
// pick the account up with their waiting code. midnite.club/admin: the owner's
// dashboard: who asked to come in, who's in, Pro, and the source.

const HEAD = `<!doctype html><html lang=en><meta charset=utf-8><meta name=viewport content="width=device-width,initial-scale=1"><meta name=robots content=noindex>
<link rel=icon href=/couch.png>
<style>
:root{color-scheme:dark;--bg:#0b0b0d;--card:#151518;--line:#26262b;--dim:#8d8d93;--ink:#f2f2f2;--ok:#5fd08a;--no:#ff6b6b;--vio:#a78bfa}
*{box-sizing:border-box}body{margin:0;background:var(--bg);color:var(--ink);font:15px/1.45 -apple-system,BlinkMacSystemFont,"Segoe UI",Roboto,sans-serif}
main{max-width:760px;margin:0 auto;padding:40px 20px 80px}
.logo{width:56px;height:56px;border-radius:14px;display:block}
h1{font-size:26px;margin:18px 0 4px}h2{font-size:15px;color:var(--dim);font-weight:600;margin:34px 0 10px;text-transform:uppercase;letter-spacing:.06em}
p{color:var(--dim);margin:0 0 18px}
.btn{display:flex;align-items:center;justify-content:center;width:100%;max-width:320px;height:46px;border-radius:12px;border:1px solid var(--line);background:var(--card);color:var(--ink);font:600 15px inherit;cursor:pointer;margin:10px 0;text-decoration:none}
.btn.white{background:#fff;color:#000;border-color:#fff}
.small{height:34px;width:auto;padding:0 14px;font-size:13px;border-radius:10px;margin:0;display:inline-flex}
.ok{color:var(--ok)}.no{color:var(--no)}
.row{display:flex;align-items:center;gap:12px;padding:12px 14px;background:var(--card);border:1px solid var(--line);border-radius:14px;margin:8px 0}
.row img,.row .pic{width:40px;height:40px;border-radius:50%;flex:none;background:#2a2a30;object-fit:cover}
.who{flex:1;min-width:0}.who b{display:block;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.who span{font-size:12.5px;color:var(--dim)}
.note{font-size:13px;color:var(--ink);opacity:.8;margin-top:2px}
.acts{display:flex;gap:6px;flex-wrap:wrap;justify-content:flex-end}
.pro{color:var(--vio);border-color:#3b2f63}
input{width:100%;height:42px;border-radius:10px;border:1px solid var(--line);background:var(--card);color:var(--ink);padding:0 12px;font:14px inherit}
.empty{color:var(--dim);font-size:14px;padding:6px 2px}
#msg{min-height:22px;color:var(--dim)}
/* Google's button is a frame of its own: on a dark page it gets a white box unless it's told light */
#google{color-scheme:light}
</style>`;

const SIGNIN = `
<div id=signin>
  <button class="btn white" id=apple type=button hidden style="display:none">Continue with Apple</button>
  <div id=google style="margin:10px 0"></div>
</div>
<div id=msg></div>
<script src="https://accounts.google.com/gsi/client" async defer></script>
<script>
const G="%GOOGLE%",A="%APPLE%";
const q=new URLSearchParams(location.search);
const say=t=>document.getElementById("msg").textContent=t;
// (only the ways in that are set up)
if(A){const b=document.getElementById("apple");b.hidden=false;b.style.display=""}
if(!A&&!G)say("Signing in here isn't switched on yet. couch on your iPhone works as always.");
function appleGo(state){
  if(!A){say("Apple sign-in isn't set up yet");return}
  const p=new URLSearchParams({client_id:A,redirect_uri:location.origin+"/login/apple",response_type:"code id_token",scope:"name email",response_mode:"form_post",state});
  location.href="https://appleid.apple.com/auth/authorize?"+p;
}
function googleInit(cb){
  if(!G){return}
  const t=setInterval(()=>{if(!window.google?.accounts?.id)return;clearInterval(t);
    google.accounts.id.initialize({client_id:G,callback:r=>cb({google:r.credential})});
    google.accounts.id.renderButton(document.getElementById("google"),{theme:"filled_black",size:"large",shape:"pill",width:320,text:"continue_with"});
  },100);
}
function hashApple(){
  const h=new URLSearchParams(location.hash.slice(1));
  if(!h.get("apple"))return null;
  history.replaceState(null,"",location.pathname+location.search);
  return {apple:h.get("apple"),name:h.get("name")||undefined};
}
</script>`;

export const LOGIN_PAGE = `${HEAD}<title>Sign in to couch</title><main>
<img class=logo src=/couch.png alt="">
<h1 id=t>Sign in to couch</h1>
<p id=s>Use the same Apple or Google account as on your iPhone, so your list, friends and stats come with you.</p>
${SIGNIN}
<script>
const n=(q.get("n")||"").toLowerCase();
// (a link someone else sent you would sign THEIR couch in as you: the code has to match yours)
if(/^[0-9a-f]{32}$/.test(n)){const c=document.createElement("p");c.innerHTML='couch on your computer shows <b style="color:var(--ink);letter-spacing:.12em">'+n.slice(0,4).toUpperCase()+'</b>. If it doesn\\'t, or someone sent you this link, close this page.';document.getElementById("signin").before(c)}
async function done(b){
  say("Signing in…");
  const r=await fetch("/v1/weblogin",{method:"POST",headers:{"content-type":"application/json"},body:JSON.stringify({...b,n:/^[0-9a-f]{32}$/.test(n)?n:undefined})});
  const j=await r.json().catch(()=>({}));
  if(!r.ok){say(j.error||"That didn't work. Try again.");return}
  document.getElementById("signin").remove();
  document.getElementById("t").textContent="You're signed in";
  document.getElementById("s").textContent=n?"Go back to couch, it's picking you up now. You can close this tab.":"You can close this tab.";
  say("");
}
document.getElementById("apple").onclick=()=>appleGo(n);
googleInit(done);
const a=hashApple(); if(a) done(a);
</script></main>`;

export const ADMIN_PAGE = `${HEAD}<title>couch · dashboard</title><main>
<img class=logo src=/couch.png alt="">
<h1>Dashboard</h1>
<p id=sub>Only you can see this. Sign in with your account.</p>
${SIGNIN}
<div id=dash hidden>
  <h2>Waiting</h2><div id=wait></div>
  <h2>Has access</h2><div id=inn></div>
  <h2>Said no / taken away</h2><div id=out></div>
  <h2>Source</h2>
  <p id=srcState></p>
  <input id=src type=password placeholder="Paste the source link (https://…/manifest.json)" autocomplete=off>
  <button class="btn small" id=srcSave type=button style="margin-top:8px">Save source</button>
  <p style="margin-top:14px;font-size:13px">Everyone you let in gets it through couch with their own key. Taking someone's access away cuts their key off. The link itself is never shown to anyone.</p>
  <button class="btn small" id=out2 type=button style="margin-top:30px">Sign out</button>
</div>
<script>
let session=null,acct=localStorage.getItem("couch.admin")||"";
// (opened from the app: your account comes along in the part of the address that never leaves this browser)
{const h=new URLSearchParams(location.hash.slice(1));const a=h.get("account");if(a&&/^[0-9a-f]{64}$/.test(a)){acct=a;localStorage.setItem("couch.admin",a);history.replaceState(null,"",location.pathname)}}
async function auth(){
  if(!acct)return false;
  const r=await fetch("/v1/auth",{method:"POST",headers:{"content-type":"application/json"},body:JSON.stringify({account:acct})});
  const j=await r.json().catch(()=>({}));
  if(!r.ok){localStorage.removeItem("couch.admin");acct="";return false}
  if(!j.owner){say("This account isn't the owner's.");localStorage.removeItem("couch.admin");acct="";return false}
  session=j.session;return true;
}
const api=async(p,b)=>{
  const r=await fetch(p,{method:b?"POST":"GET",headers:{authorization:"Bearer "+session,"content-type":"application/json"},body:b?JSON.stringify(b):undefined});
  const j=await r.json().catch(()=>({}));if(!r.ok)throw new Error(j.error||"failed");return j;
};
const esc=s=>String(s??"").replace(/[&<>"']/g,c=>({"&":"&amp;","<":"&lt;",">":"&gt;",'"':"&quot;","'":"&#39;"}[c]));
const ago=t=>{if(!t)return"";const m=Math.round((Date.now()-t)/60000);return m<1?"just now":m<60?m+" min ago":m<1440?Math.round(m/60)+" h ago":Math.round(m/1440)+" d ago"};
const via=v=>({apple:"Apple",google:"Google",discord:"Discord (old app)",before:"from before"}[v]||"");
function row(p){
  const pic=p.avatar?'<img src="'+esc(p.avatar)+'" alt="">':'<div class=pic></div>';
  let acts="";
  if(p.status==="pending")acts='<button class="btn small ok" data-a=ok>Let in</button><button class="btn small" data-a=pro>Let in + Pro</button><button class="btn small no" data-a=denied>No</button>';
  else if(p.status==="ok")acts='<button class="btn small pro" data-a=togglepro>'+(p.pro?"✦ Pro on":"Pro off")+'</button><button class="btn small no" data-a=revoked>Take away</button>';
  else acts='<button class="btn small ok" data-a=ok>Let in</button>';
  const meta=[via(p.via),p.status==="pending"?"asked "+ago(p.asked):p.seen?"seen "+ago(p.seen):""].filter(Boolean).join(" · ");
  return '<div class=row data-id="'+esc(p.id)+'" data-pro="'+(p.pro?1:0)+'">'+pic+'<div class=who><b>'+esc(p.name||"someone")+'</b><span>'+esc(meta)+'</span>'+(p.note?'<div class=note>“'+esc(p.note)+'”</div>':'')+'</div><div class=acts>'+acts+'</div></div>';
}
async function load(){
  const j=await api("/v1/admin/people");
  const by=s=>j.people.filter(p=>s.includes(p.status));
  const put=(id,l)=>document.getElementById(id).innerHTML=l.length?l.map(row).join(""):'<div class=empty>Nobody</div>';
  put("wait",by(["pending"]));put("inn",by(["ok"]));put("out",by(["denied","revoked"]));
  document.getElementById("srcState").innerHTML=j.source?'<span class=ok>✓ Set.</span> Paste a new one to change it.':'<span class=no>Not set yet.</span> People you let in won\\'t get a source until you add one.';
}
document.addEventListener("click",async e=>{
  const b=e.target.closest("[data-a]");if(!b)return;
  const r=b.closest(".row"),id=r.dataset.id,a=b.dataset.a;
  if(a==="revoked"&&!confirm("Take access away? Their source stops working right away."))return;
  const body=a==="pro"?{id,status:"ok",pro:true}:a==="togglepro"?{id,pro:r.dataset.pro!=="1"}:{id,status:a};
  b.disabled=true;try{await api("/v1/admin/decide",body);await load()}catch(x){say(x.message);b.disabled=false}
});
document.getElementById("srcSave").onclick=async()=>{
  const v=document.getElementById("src").value.trim();if(!v)return;
  try{await api("/v1/admin/source",{link:v});document.getElementById("src").value="";say("Source saved.");await load()}catch(x){say(x.message)}
};
document.getElementById("out2").onclick=()=>{localStorage.removeItem("couch.admin");location.reload()};
async function start(){
  if(!(await auth()))return;
  document.getElementById("signin").hidden=true;document.getElementById("sub").textContent="Who asked to come in, who's in, and the source.";
  document.getElementById("dash").hidden=false;say("");await load();
  setInterval(async()=>{await auth();await load().catch(()=>{})},90000);
}
async function signedIn(b){
  say("Signing in…");
  const r=await fetch("/v1/weblogin",{method:"POST",headers:{"content-type":"application/json"},body:JSON.stringify(b)});
  const j=await r.json().catch(()=>({}));
  if(!r.ok||!j.account){say(j.error||"That didn't work.");return}
  acct=j.account;localStorage.setItem("couch.admin",acct);start();
}
document.getElementById("apple").onclick=()=>appleGo("admin");
googleInit(signedIn);
const a=hashApple(); if(a) signedIn(a); else start();
</script></main>`;
