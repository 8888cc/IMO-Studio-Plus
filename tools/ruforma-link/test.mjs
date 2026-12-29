import {DatabaseSync} from "node:sqlite";
import assert from "node:assert/strict";
import payment from "./worker.mjs";
import fs from "node:fs";
const db=new DatabaseSync(':memory:');
db.exec(fs.readFileSync(new URL('./schema.sql',import.meta.url),'utf8'));
const rate={limit:()=>({success:true})};
const env={DB:{prepare:q=>({bind:(...a)=>({first:()=>db.prepare(q).get(...a),run:()=>({meta:db.prepare(q).run(...a)})}),first:()=>db.prepare(q).get()})},CHECKOUT:'https://mock.invalid',LIMIT:rate,CREATE_LIMIT:rate};
let t,created=0;
globalThis.fetch=async (url,opts)=>{
 if(opts.method==='POST'){
    const data=JSON.parse(opts.body); assert.equal(data.amount,10000);
    t={trx_id:'QRIS-'+(++created),note:data.note,unique_code:145,amount:10145,requested_amount:10000,status:'pending',mode:'production',cancel_token:'private'};
 }
 return Response.json(t);
};
const api=(action,account=123,extra={})=>{const body=JSON.stringify({account,...extra});return payment.fetch(new Request('https://unit.test/api/'+action,{method:'POST',body,headers:{'Content-Type':'application/json','Content-Length':String(body.length)}}),env)};
const status=async(uid)=>(await (await api('status',uid)).json()).status;
assert.equal(await status(),'locked');assert.equal(created,0);
assert.equal((await api('donate',123,{amount:1})).status,400);
assert.equal((await api('status',123,{username:'imnotnathan99'})).status,400);
const order=await (await api('donate')).json();
assert.equal(order.amount,10145);assert.equal(order.cancel_token,undefined);
await api('donate');assert.equal(created,1);
db.exec("UPDATE connections SET touched=0");
t.status='paid';
for(const change of [{note:'donation'},{mode:'sandbox'},{requested_amount:1},{trx_id:'QRIS-other'},{amount:10245},{unique_code:245}]){
 const saved=t;t={...t,...change};assert.equal((await api('status')).status,502);t=saved;
}
assert.equal(await status(),'paid');assert.equal(await status(9),'locked');
assert.equal((await (await api('donate')).json()).status,'paid');assert.equal(created,1);
await api('donate',9);
db.exec("UPDATE connections SET touched=0");
t.status='expired';assert.equal(await status(9),'expired');assert.equal(await status(9),'locked');
assert.equal(await status(),'paid');
console.log("Verified amount, sandbox rejection, account separation, replay, expiration and restore.");

