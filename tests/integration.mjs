import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { randomUUID } from 'node:crypto';

const base = process.env.GHOST_TEST_URL ?? 'http://127.0.0.1:18770';
const password = 'Integration test only, #123';
const domain = 'example.test';
const login = (email) => ({email,password});
const page = (title) => ({schemaVersion:1,title,description:'Integration test',theme:'violet',sections:[{type:'paragraph',text:'Checked by the Rust renderer.'}]});
const moderator = process.env.GHOST_MODERATOR_TOKEN;
const database = process.env.GHOST_TEST_DB_CONTAINER;
const remoteDb = process.env.GHOST_TEST_PG_URL;
assert(moderator, 'Set GHOST_MODERATOR_TOKEN to the token configured for this test server.');
assert(database || remoteDb, 'Use a disposable test database. Set GHOST_TEST_DB_CONTAINER or GHOST_TEST_PG_URL.');
const extra = {'Content-Type':'application/json','X-GhostPage':'1'};
async function send(route, {method='GET',token,body,status=200,headers={}}={}) {
  const response=await fetch(base+route,{method,headers:{...extra,...(token?{Cookie:token}:{}),...headers},body:body===undefined?undefined:JSON.stringify(body)});
  assert.equal(response.status,status,`${method} ${route}: ${response.status===status?'':await response.text()}`);
  return response;
}
async function creds(route, email, status) {
  const response=await send(route,{method:'POST',body:login(email),status});
  assert.match(response.headers.get('set-cookie'),/HttpOnly; SameSite=Lax/);
  return response.headers.get('set-cookie').split(';')[0];
}
function forceExpiry(id) {
  assert.match(id,/^[0-9a-f-]{36}$/i);
  const query=`UPDATE pages SET expires_at=clock_timestamp() WHERE id='${id}'`;
  if(database) execFileSync('docker',['exec',database,'psql','-v','ON_ERROR_STOP=1','-U','ghostpage','-d','ghostpage','-c',query]);
  else execFileSync('psql',[remoteDb,'-v','ON_ERROR_STOP=1','-c',query]);
}
async function publicPage(slug, status) {
  const response=await send('/p/'+slug,{status});
  assert.match(response.headers.get('cache-control'),/no-store/);
  assert.match(response.headers.get('x-robots-tag'),/noindex/);
  assert.match(response.headers.get('content-security-policy'),/default-src 'none'/);
  return await response.text();
}

await send('/healthz'); await send('/readyz'); await send('/templates');
await send('/api/pages',{status:401});
const suffix=randomUUID();
const ownerEmail='owner-'+suffix+'@'+domain;
await send('/api/register',{method:'POST',body:login(ownerEmail),headers:{Origin:'https://example.test'},status:403});
const first=await creds('/api/register',ownerEmail,201);
const other=await creds('/api/register','guest-'+suffix+'@'+domain,201);
const secondDevice=await creds('/api/login',ownerEmail,200);
const original=await (await send('/api/pages',{method:'POST',token:first,body:page('Original snapshot'),status:201})).json();
assert.equal((await (await send('/api/pages/'+original.id,{token:secondDevice})).json()).draft.title,'Original snapshot');
assert.deepEqual(await (await send('/api/pages',{token:other})).json(),[]);
await send('/api/pages/'+original.id,{token:other,status:404});
await send('/api/pages/'+original.id+'/publish',{method:'POST',token:other,body:{revision:1,minutes:5},status:404});
await publicPage(original.slug,404);
await send('/api/preview',{method:'POST',body:{...page('Preview'),sections:[{type:'button',label:'Unsafe',url:'javascript:alert(1)'}]},status:400});
const preview=await (await send('/api/preview',{method:'POST',body:page('<b>Example preview</b>')})).text();
assert.match(preview,/&lt;b&gt;Example preview&lt;\/b&gt;/);
const live=await (await send('/api/pages/'+original.id+'/publish',{method:'POST',token:first,body:{revision:1,minutes:5}})).json();
assert.equal(live.status,'live');
assert.match(await publicPage(original.slug,200),/Original snapshot/);
const head=await send('/p/'+original.slug,{method:'HEAD'});
assert.equal(await head.text(),'');
assert.match(head.headers.get('cache-control'),/no-store/);
assert.doesNotMatch(await (await send('/sitemap.xml')).text(),new RegExp(original.slug));
const concurrent=await Promise.all([first,secondDevice].map((token)=>fetch(base+'/api/pages/'+original.id,{method:'PATCH',headers:{...extra,Cookie:token},body:JSON.stringify({revision:live.revision,draft:page('Private edited draft')})})));
assert.deepEqual(concurrent.map(r=>r.status).sort(),[200,409]);
await Promise.all(concurrent.map(r=>r.text()));
assert.doesNotMatch(await publicPage(original.slug,200),/Private edited draft/);
forceExpiry(original.id);
assert.doesNotMatch(await publicPage(original.slug,410),/Original snapshot|Private edited draft/);
assert.equal((await (await send('/api/pages/'+original.id,{token:first})).json()).status,'expired');
const latest=await (await send('/api/pages/'+original.id,{token:first})).json();
await send('/api/pages/'+original.id+'/publish',{method:'POST',token:first,body:{revision:latest.revision,minutes:1441},status:400});
await send('/api/pages/'+original.id+'/publish',{method:'POST',token:first,body:{revision:latest.revision,minutes:60}});
assert.match(await publicPage(original.slug,200),/Private edited draft/);
await send('/api/pages/'+original.id+'/revoke',{method:'POST',token:first});
await send('/api/pages/'+original.id+'/revoke',{method:'POST',token:first});
assert.doesNotMatch(await publicPage(original.slug,410),/Original snapshot|Private edited draft/);
await send('/api/abuse/report',{method:'POST',body:{slug:original.slug,category:'other',detail:'Moderation integration check.'},status:204});
await send('/api/admin/reports',{token:first,status:401});
const headers={Authorization:'Bearer '+moderator};
const reports=await (await send('/api/admin/reports',{headers})).json();
const report=reports.find(item=>item.slug===original.slug);
assert(report);
await send('/api/admin/reports/'+report.id,{method:'POST',headers,body:{action:'revoke'},status:204});
await send('/api/admin/reports/'+report.id,{method:'POST',headers,body:{action:'revoke'},status:404});
const batch=await Promise.all(Array.from({length:4},(_,index)=>send('/api/pages',{method:'POST',token:first,body:page('Quota '+index),status:201}).then(response=>response.json())));
const quota=await Promise.all(batch.map(draft=>fetch(base+'/api/pages/'+draft.id+'/publish',{method:'POST',headers:{...extra,Cookie:first},body:JSON.stringify({revision:1,minutes:60})})));
assert.deepEqual(quota.map(r=>r.status).sort(),[200,200,200,429]);
await Promise.all(quota.map(r=>r.text()));
assert.deepEqual(await(await send('/api/config')).json(),{aiAvailable:false,googleAvailable:process.env.GHOST_TEST_GOOGLE==='1'});
await send('/api/ai/generate',{method:'POST',token:first,body:{prompt:'A product launch page'},status:503});
await send('/api/logout',{method:'POST',token:secondDevice,status:204});
await send('/api/me',{token:secondDevice,status:401});
await send('/api/me',{token:first});
console.log('Passed PostgreSQL integration: sessions, workspace isolation, CSRF, validation, immutable content, concurrent revision and quota, expiration, revocation, reports, moderation, headers and AI availability.');
