const colors=['#7ddaff','#ffabdb','#fd9560','#59e7ec','#c2aaff','#ff60eb','#d8e0ef','#ff6848','#68eca8','#e0fb68'];
const names=['Зима','Сакура','Осень','Океан','Космос','Киберпанк','Минимализм','Огонь','Природа','RGB'];
function clean(v){
 const out={widgets:{},widget_positions:{}};
 if(!v||!Number.isInteger(v.theme)||v.theme<0||v.theme>9)throw Error();
 for(const [k,min,max] of [['theme',0,9],['wall_scene',0,9],['icon_theme',0,9],['fx_speed',25,250],['fx_density',10,500],['fx_wind',-180,180],['fx_fps',10,60],['parallax',0,10],['smoothing',0,97],['wall_filter',0,6],['widget_scale',60,180],['widget_style',0,3],['widget_alpha',0,255],['glow',0,100],['island_time',1,10]])if(Number.isInteger(v[k])&&v[k]>=min&&v[k]<=max)out[k]=v[k];
 for(const k of 'pointer_motion animate_bar animate_desktop widget_left clock_seconds mono island island_music island_power island_volume island_right'.split(' '))if(typeof v[k]==='boolean')out[k]=v[k];
 if(typeof v.pointer_id==='string'&&/^spectrum-[0-9]$/.test(v.pointer_id))out.pointer_id=v.pointer_id;
 for(const k of ['clock','calendar','weather','note','player','stats']){
 out.widgets[k]=v.widgets?.[k]===true;
 const pair=v.widget_positions?.[k];if(Array.isArray(pair)&&pair.length===2&&pair.every(n=>Number.isFinite(n)&&n>=0&&n<=1))out.widget_positions[k]=pair;
 }
 out.effects=[...new Set((v.effects||[]).filter(s=>typeof s==='string'&&/^(theme-[0-9]|snow|fox|tree|snowman|icicles|garland|perimeter|cursor_trail|fireworks|stars|lanterns|rain|countdown|taskbar|taskbar_garland)$/.test(s)))];
 out.live_wall=true;out.slideshow=false;return out
}
const reply=(body,status=200,extra={})=>Response.json(body,{status,headers:{'cache-control':'no-store','X-Content-Type-Options':'nosniff',...extra}});
const fail=(error,status=400)=>reply({error},status);
const esc=s=>s.replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;').replaceAll('"','&quot;');
function badge(i){return '<span style="display:inline-block;width:28px;height:28px;vertical-align:middle;border-radius:50%;background:radial-gradient(circle at 65% 30%,white 11%,transparent 12%),linear-gradient(140deg,'+colors[i]+' 55%,#202841 56%);border:2px solid #293350"></span> '}
function page(items,mode,offset,more,profile){
return new Response(`<!doctype html><html lang="ru"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Спектр · Мастерская</title>
<style>*{box-sizing:border-box}body{margin:0;background:#0c0f19;color:#f4f6ff;font:17px/1.5 system-ui}main{max-width:1120px;padding:4vw;margin:auto}header{font-weight:750;display:flex;align-items:center;gap:14px}i{display:inline-block;width:38px;height:38px;border-radius:12px;background:linear-gradient(130deg,#6ffddb,#788cff,#fd65c0)}h1{font-size:clamp(36px,6vw,78px);line-height:1.04;letter-spacing:-.05em;margin:60px 0 16px}p{color:#b6bfd5;max-width:640px}section{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,276px),1fr));gap:18px;margin:40px 0}article{padding:18px;background:#191e31;border-radius:22px;overflow-wrap:anywhere}b{display:block;color:var(--ink);font-size:15px}h2{font-size:22px;margin:14px 0 0}a{display:inline-block;border-radius:10px;padding:10px 18px;font-weight:650;color:#101524;background:var(--ink);text-decoration:none}figure{height:110px;border-radius:12px;margin:0 0 16px;background:radial-gradient(ellipse at 70% 150%,transparent 42%,var(--ink) 43%,transparent 55%),radial-gradient(ellipse at 15% 130%,var(--ink),transparent 65%),#0f1022}</style>
<main><header><i></i> СПЕКТР</header><h1>Мастерская тем</h1><p>Скачай тему и открой её в «Спектре» через «Онлайн-мастерская». Там же можно поделиться своим оформлением.</p>
<nav style="--ink:#87e9df"><a href="/">Новые</a> <a href="/?mode=top">Популярные</a></nav><p>Лайки и избранное доступны в приложении «Спектр».</p>
 ${profile?'<h2>'+badge(profile.avatar)+esc(profile.nick)+' · #'+profile.pid.slice(0,8)+'</h2><p>Тем: '+profile.total+' · Подписчиков: '+profile.followers+' · Лайков: '+profile.likes+' · Скачиваний: '+profile.downloads+'</p>':''}<section>${items.map((row,i)=>{const n=row.look.wall_scene??row.look.theme;return `<article style="--ink:${colors[n]}"><figure></figure><b>${mode==='top'?'№'+(offset+i+1)+' · ':''}${names[n]} · ♥ ${row.likes}</b><h2>${esc(row.title)}</h2><p><a href="/?profile=${row.pid}">${badge(row.avatar)}${esc(row.author)}</a></p><p>Скачиваний · ${row.downloads} &nbsp; Комментариев · ${row.comments}</p><a href="/api/theme/${row.id}">Скачать .spectrum</a></article>`}).join('')||'<article><h2>Пока нет публикаций</h2><p>Открой «Спектр» и опубликуй первую тему.</p></article>'}</section><nav style="--ink:#87e9df">${offset?'<a href="/?mode='+mode+'&profile='+(profile?.pid||'')+'&offset='+(offset-24)+'">Назад</a>':''} ${more?'<a href="/?mode='+mode+'&profile='+(profile?.pid||'')+'&offset='+(offset+24)+'">Далее</a>':''}</nav></main></html>`,{headers:{'content-type':'text/html;charset=utf-8','Content-Security-Policy':"default-src 'none'; style-src 'unsafe-inline'; frame-ancestors 'none'"}})
}
export default {async fetch(req,{DB}){
const u=new URL(req.url),p=u.pathname;
if(p==='/health')return reply({spectrum:1});
const token=req.headers.get('x-spectrum-key')||'';
const owner=/^[a-f0-9]{64}$/.test(token)?Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256',new TextEncoder().encode(token))),b=>b.toString(16).padStart(2,'0')).join(''):'';
if(req.method==='GET'&&(p==='/'||p==='/api/themes')){
 const offset=Math.min(100000,Math.max(0,parseInt(u.searchParams.get('offset'))||0));
 const mode=['top','favorites'].includes(u.searchParams.get('mode'))?u.searchParams.get('mode'):'new';
 const pid=u.searchParams.get('profile')||'';
 const profile=pid?await DB.prepare(`SELECT pid,nick,avatar,pr.device=? AS own,(SELECT count(*) FROM follows WHERE author=pr.pid) AS followers,EXISTS(SELECT 1 FROM follows WHERE author=pr.pid AND subscriber=?) AS following,device='builtin' AS official,count(t.id) AS total,coalesce(sum(downloads),0) AS downloads,(SELECT count(*) FROM reactions r JOIN themes x ON x.id=r.theme WHERE x.owner=pr.device AND r.kind='like') AS likes FROM profiles pr LEFT JOIN themes t ON t.owner=pr.device WHERE pid=? GROUP BY pid`).bind(owner,owner,pid).first():null;
 if(pid&&!profile)return fail('Автор не найден',404);
 const {results}=await DB.prepare(`SELECT t.id,title,pr.nick AS author,pr.pid,pr.avatar,downloads,created,look,owner=? AS mine,
 (SELECT count(*) FROM comments WHERE theme=t.id) AS comments,
 (SELECT count(*) FROM reactions WHERE theme=t.id AND kind='like') AS likes,
 EXISTS(SELECT 1 FROM reactions WHERE theme=t.id AND device=? AND kind='like') AS liked,
 EXISTS(SELECT 1 FROM reactions WHERE theme=t.id AND device=? AND kind='favorite') AS favorite
 FROM themes t JOIN profiles pr ON pr.device=t.owner WHERE (?='' OR pr.pid=?) ${mode==='favorites'?'AND favorite=1':''}
 ORDER BY ${mode==='top'?'likes DESC,':''}created DESC,id DESC LIMIT 25 OFFSET ?`).bind(owner,owner,owner,pid,pid,offset).all();
 const items=results.slice(0,24).map(v=>({...v,look:JSON.parse(v.look)}));
 const me=owner?await DB.prepare('SELECT nick FROM profiles WHERE device=?').bind(owner).first():null;
 return p==='/'?page(items,mode,offset,results.length>24,profile):reply({items,profile,me:me?.nick||"",more:results.length>24});
}
const id=p.match(/^\/api\/theme\/([a-f0-9-]{36})$/)?.[1];
if(req.method==='GET'&&id){
 const row=await DB.prepare('UPDATE themes SET downloads=downloads+1 WHERE id=? RETURNING look').bind(id).first();
 return row?reply({spectrum:1,look:JSON.parse(row.look)},200,{'Content-Disposition':'attachment; filename="'+id+'.spectrum"'}):fail('Не найдено',404);
}
if(!owner)return fail('Нужен ключ устройства',403);
if(p==='/api/avatar'&&req.method==='POST'){
 if(!req.headers.get('content-length')||+req.headers.get('content-length')>1024)return fail('Проверь данные');
 const data=await req.json().catch(()=>null);
 if(!Number.isInteger(data?.avatar)||data.avatar<0||data.avatar>9||typeof data.nick!=='string'||!/^[\p{L}\p{M}\p{N} _.,!()#+-]{1,48}$/u.test(data.nick.trim()))return fail('Укажи псевдоним до 48 знаков');
 await DB.prepare('INSERT INTO profiles(device,nick,avatar) VALUES(?,?,?) ON CONFLICT(device) DO UPDATE SET avatar=excluded.avatar').bind(owner,data.nick.trim(),data.avatar).run();
 return reply({updated:true});
}
const follow=p.match(/^\/api\/follow\/([a-f0-9]{32})$/);
if(follow&&['PUT','DELETE'].includes(req.method)){
 const author=follow[1];
 if(req.method==='PUT'){
 if(!await DB.prepare('SELECT pid FROM profiles WHERE pid=? AND device<>?').bind(author,owner).first())return fail('Выбери другого автора');
 await DB.prepare('INSERT OR IGNORE INTO follows VALUES(?,?,?)').bind(owner,author,Date.now()).run()
 }else await DB.prepare('DELETE FROM follows WHERE subscriber=? AND author=?').bind(owner,author).run();
 return reply({updated:true})
}
if(p==='/api/seen'&&req.method==='POST'){
 const stamp=Number(u.searchParams.get('stamp'));
 if(!Number.isSafeInteger(stamp)||stamp<1||stamp>Date.now()+5000)return fail('Обнови уведомления');
 await DB.prepare('INSERT INTO receipts VALUES(?,?) ON CONFLICT(subscriber) DO UPDATE SET seen=max(seen,excluded.seen)').bind(owner,stamp).run();
 return reply({updated:true})
}
if(p==='/api/feed'&&req.method==='GET'){
 const now=Date.now();
 const me=await DB.prepare('SELECT nick,pid,avatar FROM profiles WHERE device=?').bind(owner).first();
 const seen=(await DB.prepare('SELECT seen FROM receipts WHERE subscriber=?').bind(owner).first())?.seen||0;
 const authors=(await DB.prepare('SELECT pid,nick,avatar FROM profiles JOIN follows ON pid=author WHERE subscriber=? ORDER BY since DESC LIMIT 200').bind(owner).all()).results;
 const events=(await DB.prepare(`SELECT t.id,t.title,t.created AS stamp,pr.nick,pr.avatar,pr.pid,'theme' AS kind FROM follows f JOIN profiles pr ON pr.pid=f.author JOIN themes t ON t.owner=pr.device WHERE f.subscriber=? AND t.created>=f.since
 UNION ALL SELECT t.id,t.title,c.stamp,pr.nick,pr.avatar,pr.pid,'comment' FROM comments c JOIN themes t ON t.id=c.theme JOIN profiles pr ON pr.device=c.device WHERE t.owner=? AND c.device<>?
 ORDER BY stamp DESC LIMIT 50`).bind(owner,owner,owner).all()).results;
 return reply({events,authors,me,seen,now})
}
const route=p.match(/^\/api\/theme\/([a-f0-9-]{36})\/(comments|download)$/);
if(route){
 const [,theme,action]=route;
 if(action==='download'&&req.method==='POST'){
 const r=await DB.prepare('UPDATE themes SET downloads=downloads+1 WHERE id=?').bind(theme).run();
 return r.meta.changes?reply({updated:true,counted:true}):fail('Тема удалена',404)
 }
 const t=await DB.prepare('SELECT title,owner FROM themes WHERE id=?').bind(theme).first();
 if(!t)return fail('Тема удалена',404);
 if(action==='comments'&&req.method==='GET'){
 const offset=Math.max(0,parseInt(u.searchParams.get('offset'))||0);
 const {results}=await DB.prepare('SELECT id,nick,pid,avatar,body,stamp,c.device=? AS mine,c.device=? AS creator FROM comments c JOIN profiles pr ON pr.device=c.device WHERE theme=? ORDER BY stamp DESC,id DESC LIMIT 21 OFFSET ?').bind(owner,t.owner,theme,offset).all();
 const me=await DB.prepare('SELECT nick FROM profiles WHERE device=?').bind(owner).first();
 return reply({thread:results.slice(0,20),more:results.length>20,title:t.title,me:me?.nick||''})
 }
 if(action==='comments'&&req.method==='POST'){
 if(!req.headers.get('content-length')||+req.headers.get('content-length')>4096)return fail('Слишком длинный комментарий');
 const data=await req.json().catch(()=>null);
 const body=typeof data?.text==='string'?data.text.trim():'',nick=typeof data?.nick==='string'?data.nick.trim():'';
 if(!/^[\p{L}\p{M}\p{N} _.,!()#+-]{1,48}$/u.test(nick)||!body||body.length>400||/[\p{Cc}\p{Cf}]/u.test(body))return fail('Проверь псевдоним и текст до 400 символов');
 await DB.prepare('INSERT OR IGNORE INTO profiles(device,nick) VALUES(?,?)').bind(owner,nick).run();
 const now=Date.now();
 const r=await DB.prepare('INSERT INTO comments SELECT ?,?,?,?,? WHERE (SELECT count(*) FROM comments WHERE device=? AND stamp>?)<10 AND NOT EXISTS(SELECT 1 FROM comments WHERE device=? AND theme=? AND body=? AND stamp>?)').bind(crypto.randomUUID(),theme,owner,body,now,owner,now-60000,owner,theme,body,now-60000).run();
 return r.meta.changes?reply({updated:true,posted:true}):fail('Повтор или слишком много сообщений. Подожди минуту.',429)
 }
}
const cid=p.match(/^\/api\/comments\/([a-f0-9-]{36})$/)?.[1];
if(cid&&req.method==='DELETE'){
 const r=await DB.prepare('DELETE FROM comments WHERE id=? AND device=?').bind(cid,owner).run();
 return r.meta.changes?reply({updated:true}):fail('Удалять можно только свои сообщения',403)
}
const reaction=p.match(/^\/api\/theme\/([a-f0-9-]{36})\/(like|favorite)$/);
if(reaction&&['PUT','DELETE'].includes(req.method)){
 const [,theme,kind]=reaction;
 if(req.method==='PUT'){
 const r=await DB.prepare('INSERT INTO reactions(theme,device,kind) SELECT id,?,? FROM themes WHERE id=? ON CONFLICT DO NOTHING').bind(owner,kind,theme).run();
 if(!r.meta.changes&&!await DB.prepare('SELECT id FROM themes WHERE id=?').bind(theme).first())return fail('Тема удалена',404);
 }else await DB.prepare('DELETE FROM reactions WHERE theme=? AND device=? AND kind=?').bind(theme,owner,kind).run();
 return reply({updated:true});
}
if(id&&req.method==='DELETE'){
 const r=await DB.prepare('DELETE FROM themes WHERE id=? AND owner=?').bind(id,owner).run();
 return r.meta.changes?reply({deleted:true}):fail('Нет прав на удаление',403)
}
if(p!=='/api/themes'||req.method!=='POST')return fail('Не найдено',404);
if(!req.headers.get('content-type')?.includes('application/json')||!req.headers.get('content-length')||+req.headers.get('content-length')>12000)return fail('Проверь размер темы',413);
let title,author,look;
try{
 const body=await req.json();
 title=body.title.trim();author=body.author.trim();
 for(const s of [title,author])if(!/^[\p{L}\p{M}\p{N} _.,!()#+-]{1,48}$/u.test(s))throw Error();
 look=JSON.stringify(clean(body.look));
}catch{return fail('Проверь тему, название и псевдоним. До 48 знаков без ссылок.')}
const uid=crypto.randomUUID(),now=Date.now();
const result=await DB.prepare('INSERT INTO themes(id,title,author,owner,look,created) SELECT ?,?,?,?,?,? WHERE (SELECT COUNT(*) FROM themes WHERE owner=? AND created>?)<10 AND NOT EXISTS (SELECT 1 FROM themes WHERE owner=? AND look=?)').bind(uid,title,author,owner,look,now,owner,now-3600000,owner,look).run();
return result.meta.changes?reply({published:uid},201):fail('Такой набор уже опубликован или достигнут лимит 10 тем в час',409);
}};


