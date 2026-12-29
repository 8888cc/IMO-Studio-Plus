// The editor supplies its signed-in numeric ID. The endpoint never receives a Roblox session.
// It sells one entitlement for that ID. No identity or permission for Roblox uploads is issued.
const price=10000;
const headers={'Cache-Control':'no-store','X-Content-Type-Options':'nosniff'};
const idPattern=/^QRIS[A-Z0-9_-]{1,92}$/i;
const fail=(code=400)=>new Response(null,{status:code,headers});
const run=(env,sql,...args)=>env.DB.prepare(sql).bind(...args);
const note=n=>'imo-rf-'+n;

export function valid(t,n,old){
  return t?.mode==='production' && idPattern.test(t.trx_id)
    && t.note===note(n) && t.requested_amount===price
    && Number.isInteger(t.unique_code) && t.unique_code>=0 && t.unique_code<=999
    && t.amount===price+t.unique_code
    && (!old || (old.trx===t.trx_id && old.amount===t.amount));
}
async function provider(env,path,init={}){
  const r=await fetch(env.CHECKOUT+path,{...init,redirect:'error',signal:AbortSignal.timeout(8000)});
  if(!r.ok)throw Error('Payment service unavailable');
  return r;
}
async function handle(req,env){
  const u=new URL(req.url);
  if(req.method==='GET'&&u.pathname==='/health'){
    await env.DB.prepare('SELECT 1 FROM connections LIMIT 1').first();
    return Response.json({service:'imo-ruforma-link',checkout:!!env.CHECKOUT},{headers});
  }
  if(!env.CHECKOUT)return fail(503);
  if(req.headers.has('Origin'))return fail(403);
  const ip=req.headers.get('CF-Connecting-IP')||'unknown';
  if(!(await env.LIMIT.limit({key:ip})).success)return fail(429);
  if(req.method==='GET' && u.pathname==='/api/qr'){
    const id=u.searchParams.get('id');
    if(!idPattern.test(id) || !await run(env,"SELECT 1 FROM connections WHERE trx=? AND state='pending'",id).first())return fail(404);
    const png=await provider(env,'/'+id+'/qr.png');
    if(!png.headers.get('content-type')?.startsWith('image/png'))return fail(502);
    return new Response(png.body,{headers:{...headers,'Content-Type':'image/png'}});
  }
  const create=u.pathname==='/api/donate';
  if(req.method!=='POST'||(!create&&u.pathname!=='/api/status'))return fail(404);
  if(!req.headers.get('content-type')?.startsWith('application/json') || Number(req.headers.get('content-length')||'999')>256)return fail();
  const data=await req.json().catch(()=>null);
  const account=data?.account;
  if(!Number.isSafeInteger(account)||account<=0||Object.keys(data).length!==1)return fail();
  const digest=await crypto.subtle.digest('SHA-256',new TextEncoder().encode('imo-rf:'+account));
  const key=Array.from(new Uint8Array(digest),n=>n.toString(16).padStart(2,'0')).join('');
  const reply=(status,extra={})=>Response.json({account,price,status,...extra},{headers});
  const now=Math.floor(Date.now()/1000);
  const row=await run(env,'SELECT * FROM connections WHERE account=?',key).first();
  if(row?.state==='paid')return reply('paid');
  if(row?.state==='pending'){
    const pending=()=>reply('pending',{amount:row.amount,trx_id:row.trx});
    if(now-row.touched<3)return pending();
    const t=await (await provider(env,'/'+row.trx)).json();
    if(!valid(t,row.nonce,row))return fail(502);
    if(t.status==='paid'){
      const result=await run(env,"UPDATE connections SET state='paid', touched=? WHERE account=? AND trx=?",now,key,row.trx).run();
      return result.meta.changes===1 ? reply('paid') : fail(409);
    }
    if(['expired','cancelled'].includes(t.status)){
      await run(env,"DELETE FROM connections WHERE account=? AND trx=? AND state='pending'",key,row.trx).run();
      return reply(t.status);
    }
    if(t.status!=='pending')return fail(502);
    await run(env,"UPDATE connections SET touched=? WHERE account=? AND trx=? AND state='pending'",now,key,row.trx).run();
    return pending();
  }
  if(row?.state==='creating' && now-row.touched<30)return fail(409);
  if(!create)return reply('locked');
  if(!(await env.CREATE_LIMIT.limit({key:ip})).success)return fail(429);
  const nonce=crypto.randomUUID().replaceAll('-','').slice(0,24);
  const lock=await run(env,"INSERT INTO connections(account,nonce,state,touched) VALUES(?,?,'creating',?) ON CONFLICT(account) DO UPDATE SET nonce=excluded.nonce,touched=excluded.touched WHERE state='creating' AND touched<=?",key,nonce,now,now-30).run();
  if(!lock.meta.changes)return fail(409);
  const t=await (await provider(env,'',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({amount:price,note:note(nonce)})})).json();
  if(!valid(t,nonce)||t.status!=='pending')return fail(502);
  const saved=await run(env,"UPDATE connections SET state='pending',trx=?,amount=? WHERE account=? AND nonce=? AND state='creating'",t.trx_id,t.amount,key,nonce).run();
  if(saved.meta.changes!==1)return fail(409);
  return reply('pending',{amount:t.amount,trx_id:t.trx_id});
}
export default {async fetch(req,env){try{return await handle(req,env)}catch{return fail(502)}}};

