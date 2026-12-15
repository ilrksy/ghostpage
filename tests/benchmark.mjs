import assert from 'node:assert/strict';
import { performance } from 'node:perf_hooks';
import { randomUUID } from 'node:crypto';

const target = process.env.GHOST_TEST_URL ?? 'http://127.0.0.1:18770';
async function mutate(path,body,session) {
  const response = await fetch(target+path,{method:'POST',headers:{'Content-Type':'application/json','X-GhostPage':'1',...(session?{Cookie:session}:{})},body:JSON.stringify(body)});
  assert(response.ok,await response.clone().text());
  return response;
}
const registration=await mutate('/api/register',{email:'benchmark-'+randomUUID()+'@example.test',password:'Temporary benchmark credentials'});
const session=registration.headers.get('set-cookie').split(';')[0];
const draft=await (await mutate('/api/pages',{schemaVersion:1,title:'Benchmark sample',description:'Temporary.',theme:'midnight',sections:[]},session)).json();
await mutate('/api/pages/'+draft.id+'/publish',{revision:draft.revision,minutes:5},session);
const url=target+'/p/'+draft.slug;
const concurrency=100, requests=1000;
async function smoke() {
  const response=await fetch(url);
  return response.status===200&&(await response.text()).includes('Benchmark sample');
}
for (let i=0;i<2;i++) {
  assert((await Promise.all(Array.from({length:concurrency},smoke))).every(Boolean),'Warm-up requests failed.');
}
let errors=0;
const latencies=[];
const start=performance.now();
await Promise.all(Array.from({length:concurrency},async()=>{
  for(let i=0;i<requests/concurrency;i++){
    const before=performance.now();
    try {
      const response=await fetch(url); const content=await response.text();
      if(response.status!==200||!content.includes('Benchmark sample'))errors++;
    } catch {errors++;}
    latencies.push(performance.now()-before);
  }
}));
const elapsed=performance.now()-start;
latencies.sort((a,b)=>a-b);
const pct=(n)=>Number(latencies[Math.ceil(n*latencies.length)-1].toFixed(2));
console.log(JSON.stringify({requests,concurrency,errors,requestsPerSecond:Math.round(requests*1000/elapsed),p50Ms:pct(.50),p95Ms:pct(.95),p99Ms:pct(.99)}));
assert.equal(errors,0);
