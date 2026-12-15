import assert from 'node:assert/strict';

const base=process.env.GHOST_TEST_URL??'http://127.0.0.1:18770';
const endpoint='/api/auth/google';
const requestHeaders={'Content-Type':'application/json','X-GhostPage':'1'};
const redirect=(parameters,cookie)=>fetch(base+endpoint+'/callback?'+new URLSearchParams(parameters),{
  redirect:'manual',
  headers:cookie?{Cookie:cookie}:{},
});
const start=(body,headers=requestHeaders)=>fetch(base+endpoint+'/start',{
  method:'POST',
  headers,
  body:JSON.stringify(body),
});
const config=await (await fetch(base+'/api/config')).json();
assert.equal(config.googleAvailable,true,'Set dummy Google credentials for this local test instance.');

assert.equal((await start({}, {'Content-Type':'application/json'})).status,403);
assert.equal((await start({connect:true})).status,401);
const response=await start({resumeEditor:true});
assert.equal(response.status,200);
const setCookie=response.headers.get('set-cookie');
assert.match(setCookie,/HttpOnly; SameSite=Lax; Max-Age=600/);
const cookie=setCookie.split(';')[0];
const loginUrl=new URL((await response.json()).url);
assert.equal(loginUrl.origin,'https://accounts.google.com');
assert.equal(loginUrl.pathname,'/o/oauth2/v2/auth');
assert.equal(loginUrl.searchParams.get('redirect_uri'),base+endpoint+'/callback');
assert.equal(loginUrl.searchParams.get('response_type'),'code');
assert.equal(loginUrl.searchParams.get('scope'),'openid email');
assert.equal(loginUrl.searchParams.get('code_challenge_method'),'S256');
assert.match(loginUrl.searchParams.get('code_challenge'),/^[A-Za-z0-9_-]{43}$/);
assert.ok(loginUrl.searchParams.get('nonce'));
assert.equal(loginUrl.searchParams.has('client_secret'),false);

const expected={state:loginUrl.searchParams.get('state'),error:'access_denied'};
assert.equal((await redirect(expected)).headers.get('location'),'/login?google=expired');
assert.equal((await redirect({...expected,state:'f'.repeat(64)},cookie)).headers.get('location'),'/login?google=expired');
const cancelled=await redirect(expected,cookie);
assert.equal(cancelled.status,303);
assert.equal(cancelled.headers.get('location'),'/login?google=cancelled&next=editor');
assert.match(cancelled.headers.get('set-cookie'),/Max-Age=0/);
assert.match(cancelled.headers.get('cache-control'),/no-store/);
assert.equal((await redirect(expected,cookie)).headers.get('location'),'/login?google=expired');
console.log('Google OAuth start, browser binding, invalid state, cancellation and replay checks passed.');
