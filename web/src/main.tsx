import { createRoot } from 'react-dom/client';
import {
  useEffect, useState, type FormEvent, type ReactNode,
} from 'react';
import {
  ArrowDown, ArrowDownRight, ArrowLeft, ArrowRight, ArrowUp, ArrowUpRight, Check,
  Clock3, ExternalLink, FileText, Globe2, LayoutTemplate, Link2, LockKeyhole,
  Monitor, Plus, Search, Shield, Smartphone, Sparkles, X,
} from 'lucide-react';
import { z } from 'zod';
import { ApiError, blank, dateTime, errorText, request, templates, type Account, type Block, type OwnedPage, type Page, type PageStatus, type Theme } from './model';
import './style.css';

const path = window.location.pathname.replace(/\/$/,'') || '/';
const current = new URLSearchParams(location.search);
const pagesPath = '/dashboard';
const editorPath = (id:string) => `${pagesPath}/pages/${id}`;
const move = (url:string) => window.location.assign(url);

function Brand() {
  return <a className="brand" href="/"><img width="32" height="32" src="/ghost.svg" alt=""/><span>GhostPage</span></a>;
}
function Header({account}:{account?:Account|null}) {
  return <header className="topbar"><div className="shell bar">
    <Brand/>
    <nav aria-label="Main navigation" className="topnav"><a href="/#how">How it works</a><a href="/templates">Templates</a></nav>
    <div className="top-actions">{account ? <a className="button secondary small" href={pagesPath}>Dashboard <ArrowUpRight size={15}/></a>
      : <><a className="login-link" href="/login">Log in</a><a className="button secondary small" href="/register">Get started <ArrowUpRight size={15}/></a></>}</div>
  </div></header>;
}
function Footer() {
  return <footer className="footer"><div className="shell footer-inner">
    <Brand/><span>Built by ILRKSY</span><nav aria-label="Footer"><a href="/privacy">Privacy</a><a href="/acceptable-use">Acceptable use</a></nav>
  </div></footer>;
}
function Alert({children}:{children:ReactNode}) { return <p className="alert" role="alert">{children}</p>; }
function Spinner({text='Loading…'}:{text?:string}) {return <div className="notice" role="status">{text}</div>;}
function ButtonLink({children, href, variant='primary'}:{children:ReactNode;href:string;variant?:string}) {
  return <a className={'button '+variant} href={href}>{children}</a>;
}

function Landing({account}:{account:Account|null}) {
  const [ended,setEnded] = useState(false);
  return <>
    <Header account={account}/>
    <main id="main">
      <section className="shell hero">
        <div className="hero-copy">
          <div className="eyebrow"><span className="status-dot"/> Temporary publishing</div>
          <h1>Create.<br/>Share.<br/><em>Disappear.</em></h1>
          <p>Build a beautiful temporary website. Share it with anyone and decide when the link stops working.</p>
          <div className="hero-actions"><ButtonLink href={account?'/dashboard/pages/new':'/register'}>Create a GhostPage <ArrowRight size={19}/></ButtonLink>
            <a className="text-link" href="/templates">Explore templates <ArrowUpRight size={16}/></a></div>
        </div>
        <div className="hero-visual" aria-label="Interactive example of page expiry">
          <div className="orbit orbit-one"/><div className="orbit orbit-two"/><div className="orbit orbit-three"/>
          <div className="browser">
            <div className="browser-bar"><div className="window-dots"><i/><i/><i/></div><span><LockKeyhole size={12}/> /p/studio-preview</span></div>
            <div className={'sample '+(ended?'sample-ended':'')}>
              <div className="sample-orbit"/><div className="sample-orbit second"/>
              <div className="sample-brand"><span className="sample-logo"/> STUDIO SIGNAL</div>
              {ended ? <div className="sample-copy"><span className="sample-tag">410 · LINK EXPIRED</span><h2>This preview has ended.</h2><p>The original page is no longer served.</p></div>
                : <div className="sample-copy"><span className="sample-tag">TIMED PREVIEW · 24H</span><h2>Good things<br/>are coming.</h2><p>A first look at what we’ve been building.</p></div>}
            </div>
          </div>
          <div className="lifecycle"><div><span className={'status-dot '+(ended?'off':'')}/><strong>{ended?'Expired':'Live now'}</strong></div>
            <button className="demo-toggle" onClick={()=>setEnded(!ended)}><Clock3 size={15}/>{ended?'Reset demo':'Simulate expiry'}<ArrowUpRight size={14}/></button>
          </div>
        </div>
      </section>
      <section className="process" id="how"><div className="shell">
        <div className="section-head"><h2>Published in minutes.</h2><a href="/templates" className="text-link">Browse templates <ArrowDownRight size={18}/></a></div>
        <div className="steps">
          <article><LayoutTemplate/><h3>Start with a layout</h3><p>Pick a template, start from scratch, or draft copy with AI when available.</p></article>
          <article><Link2/><h3>Share one link</h3><p>Edit the page on any device and send the published link to your audience.</p></article>
          <article><Clock3/><h3>Set an end time</h3><p>Choose an expiry up to 24 hours away or revoke the link when you’re done.</p></article>
        </div>
      </div></section>
      <section className="shell faq"><h2>Good to know</h2>
        <details><summary>Can someone open my link without an account?</summary><p>Yes. During the publication window, anyone with the link can open the page.</p></details>
        <details><summary>What happens when the page expires?</summary><p>GhostPage stops serving the published page. Copies and screenshots made by visitors remain with them.</p></details>
        <details><summary>Can I make a change after sharing?</summary><p>Yes. Changes stay in your draft until you publish it again. Revoking a page ends access to that link.</p></details>
      </section>
    </main><Footer/>
  </>;
}

function Templates({account}:{account:Account|null}) {
  return <><Header account={account}/><main className="shell section-page">
    <div className="eyebrow"><LayoutTemplate size={15}/> Template library</div><h1>Make it yours.</h1>
    <p>Pick a starting point, then edit the copy, layout and theme.</p>
    <TemplateCards/>
    <ButtonLink href="/editor" variant="secondary">Start with a blank page <ArrowRight size={17}/></ButtonLink>
  </main><Footer/></>;
}
function TemplateCards() {
  return <div className="templates">{templates.map(template=><a className="template-card" href={'/editor?template='+template.id} key={template.id}>
    <div className={'template-art '+template.page.theme}><small>{template.category}</small><strong>{template.page.title}</strong></div>
    <span>{template.label}<ArrowUpRight size={17}/></span>
  </a>)}</div>;
}

function Auth({register}:{register:boolean}) {
  const [pending,setPending] = useState(false);
  const [error,setError] = useState('');
  const [email,setEmail] = useState('');
  const [password,setPassword] = useState('');
  async function submit(event:FormEvent) {
    event.preventDefault();
    setError('');
    const validation = z.object({email:z.string().trim().email(),password:z.string().min(register?12:1).max(128)}).safeParse({email,password});
    if (!validation.success) {setError('Enter a valid email and a password of the required length.'); return;}
    setPending(true);
    try {
      await request<Account>(register?'/api/register':'/api/login','POST',validation.data);
      move(current.get('next')==='editor'?'/editor':pagesPath);
    } catch(error) {setError(errorText(error));setPending(false);}
  }
  const next = current.get('next')==='editor'?'?next=editor':'';
  return <><Header/><main className="auth">
    <div className="eyebrow"><LockKeyhole size={15}/> Your workspace</div>
    <h1>{register?'Start publishing.':'Welcome back.'}</h1>
    <p>{register?'Your drafts and links follow you across devices.':'Sign in to open your drafts and manage shared links.'}</p>
    <form className="form" onSubmit={submit}>
      <label>Email<input required type="email" autoComplete="email" value={email} onChange={e=>setEmail(e.target.value)}/></label>
      <label>Password<input type="password" autoComplete={register?'new-password':'current-password'} minLength={register?12:1} maxLength={128} required value={password} onChange={e=>setPassword(e.target.value)}/></label>
      {register&&<small>Use at least 12 characters.</small>}
      {error&&<Alert>{error}</Alert>}
      <button className="button primary" disabled={pending}>{pending?'Please wait…':register?'Create account':'Log in'}<ArrowRight size={17}/></button>
    </form>
    <p>{register?'Already have an account? ':'Need a workspace? '}<a href={(register?'/login':'/register')+next}>{register?'Log in':'Create account'}</a></p>
  </main><Footer/></>;
}

function Workspace({account,children}:{account:Account;children:ReactNode}) {
  const [error,setError] = useState('');
  async function signout() {
    try {await request('/api/logout','POST');move('/');} catch(error) {setError(errorText(error));}
  }
  return <><header className="topbar"><div className="shell bar"><Brand/><div className="top-actions"><span className="account">{account.email}</span><button className="button secondary small" onClick={signout}>Log out</button></div></div></header>
    <div className="shell dashboard-grid"><nav className="side-nav" aria-label="Workspace">
      <span>Workspace</span><a href={pagesPath}><FileText size={17}/> My pages</a><a href="/dashboard/pages/new"><Plus size={17}/> New page</a>
      <a href="/templates"><LayoutTemplate size={17}/> Templates</a>
    </nav><main id="main">{error&&<Alert>{error}</Alert>}{children}</main></div></>;
}
const statuses:PageStatus[] = ['draft','live','expired','revoked'];
function Badge({status}:{status:PageStatus}) {return <span className={'badge '+status}><span className="status-dot"/>{status}</span>;}
function Dashboard() {
  const [items,setItems] = useState<OwnedPage[]>([]);
  const [busy,setBusy] = useState(true);
  const [error,setError] = useState('');
  const [query,setQuery] = useState('');
  const [filter,setFilter] = useState<PageStatus|'all'>('all');
  useEffect(()=>{
    const controller=new AbortController();
    request<OwnedPage[]>('/api/pages','GET',undefined,controller.signal).then(setItems).catch(error=>{
      if(!controller.signal.aborted)setError(errorText(error));
    }).finally(()=>{if(!controller.signal.aborted)setBusy(false);});
    return ()=>controller.abort();
  },[]);
  const matched=items.filter(item=>(filter==='all'||item.status===filter)&&item.draft.title.toLowerCase().includes(query.toLowerCase().trim()));
  return <>
    <div className="dash-heading"><div><h1>My pages</h1><p>Free workspace · Up to 3 live pages</p></div><ButtonLink href="/dashboard/pages/new"><Plus size={18}/> New page</ButtonLink></div>
    {error?<Alert>{error}</Alert>:busy?<Spinner/>:<>
      <div className="stats">{(['live','draft','expired'] as const).map(status=><div key={status}><small>{status}</small><strong>{items.filter(item=>item.status===status).length}</strong></div>)}</div>
      <div className="filters"><label><Search size={16}/><input aria-label="Search pages" placeholder="Search pages" value={query} onChange={e=>setQuery(e.target.value)}/></label>
        <select aria-label="Filter by status" value={filter} onChange={e=>setFilter(e.target.value as PageStatus|'all')}><option value="all">All statuses</option>{statuses.map(status=><option key={status}>{status}</option>)}</select></div>
      {matched.length?<ul className="page-list">{matched.map(item=><li key={item.id}><a href={editorPath(item.id)}>
        <span><strong>{item.draft.title}</strong><small>Edited {dateTime(item.updatedAt)}</small></span><Badge status={item.status}/><ArrowUpRight size={17}/>
      </a></li>)}</ul>:<div className="notice"><FileText size={21}/><p>{items.length?'No pages match your filters.':'Your first GhostPage starts with a draft.'}</p>{!items.length&&<ButtonLink href="/editor" variant="secondary">Open the editor <ArrowRight size={17}/></ButtonLink>}</div>}
    </>}
  </>;
}

function existingDraft():Page {
  const chosen = templates.find(template=>template.id===current.get('template'));
  if (chosen) return structuredClone(chosen.page);
  try {
    const saved = sessionStorage.getItem('ghostpage-draft');
    if (saved) {
      const draft=JSON.parse(saved);
      if(draft.schemaVersion===1&&typeof draft.title==='string'&&Array.isArray(draft.sections)) return draft;
    }
  } catch { /* The editor works without browser storage. */ }
  return structuredClone(blank);
}
function Preview({page,mobile}:{page:Page;mobile:boolean}) {
  const [result,setResult] = useState<{html:string;error:string}>({html:'',error:''});
  useEffect(()=>{
    const controller=new AbortController();
    const task=setTimeout(()=>{
      request<string>('/api/preview','POST',page,controller.signal)
        .then(html=>setResult({html,error:''}))
        .catch(error=>{if(!controller.signal.aborted)setResult({html:'',error:errorText(error)});});
    },180);
    return ()=>{clearTimeout(task);controller.abort();};
  },[page]);
  return <div className={'preview-frame '+(mobile?'mobile':'')}>{result.html
    ? <iframe title="GhostPage preview" sandbox="" srcDoc={result.html}/>
    : <Spinner text={result.error||'Rendering preview…'}/>}</div>;
}

function Editor({account,initial}:{account:Account|null;initial?:OwnedPage}) {
  const [saved,setSaved] = useState(initial);
  const [page,setPage] = useState<Page>(()=>initial?.draft??existingDraft());
  const [baseline,setBaseline] = useState(()=>JSON.stringify(initial?.draft??existingDraft()));
  const [status,setStatus] = useState('');
  const [error,setError] = useState('');
  const [conflict,setConflict] = useState(false);
  const [busy,setBusy] = useState(false);
  const [mobile,setMobile] = useState(false);
  const [duration,setDuration] = useState(60);
  const [confirm,setConfirm] = useState(false);
  const [ai,setAi] = useState(false);
  const [showAi,setShowAi] = useState(false);
  const [prompt,setPrompt] = useState('');
  const dirty=JSON.stringify(page)!==baseline;
  const locked=saved?.status==='revoked';
  const link=saved?.status==='live'?new URL('/p/'+saved.slug,location.origin).href:'';
  useEffect(()=>{
    if(!account)return;
    request<{aiAvailable:boolean}>('/api/config').then(result=>setAi(result.aiAvailable)).catch(()=>{});
  },[account]);
  useEffect(()=>{
    if(!saved) {
      try {sessionStorage.setItem('ghostpage-draft',JSON.stringify(page));} catch { /* Optional local draft recovery. */ }
    }
  },[page,saved]);
  useEffect(()=>{
    if (!saved||!dirty||locked)return;
    const warn=(event:BeforeUnloadEvent)=>{event.preventDefault();event.returnValue='';};
    addEventListener('beforeunload',warn);
    return ()=>removeEventListener('beforeunload',warn);
  },[dirty,saved,locked]);
  function updateSection(index:number,update:Block) {
    setPage(previous=>({...previous,sections:previous.sections.map((item,i)=>i===index?update:item)}));
  }
  function reorder(index:number,offset:number) {
    const sections=[...page.sections];
    const moved=sections.splice(index,1)[0];
    sections.splice(index+offset,0,moved);
    setPage({...page,sections});
  }
  function addBlock(type:Block['type']) {
    const block:Block=type==='button'?{type,label:'Learn more',url:'https://example.com'}:{type,text:type==='heading'?'Section heading':'Write your text here.'};
    setPage({...page,sections:[...page.sections,block]});
  }
  function apply(item:OwnedPage,message:string) {
    setPage(item.draft);setSaved(item);setBaseline(JSON.stringify(item.draft));setStatus(message);setConflict(false);
  }
  async function operation(run:()=>Promise<void>) {
    setError('');setStatus('');setBusy(true);
    try {await run();} catch(error) {
      setError(errorText(error));
      if(error instanceof ApiError&&error.code==='stale_draft')setConflict(true);
    } finally {setBusy(false);}
  }
  async function saveDraft() {
    const updated=saved? await request<OwnedPage>('/api/pages/'+saved.id,'PATCH',{revision:saved.revision,draft:page})
      : await request<OwnedPage>('/api/pages','POST',page);
    apply(updated,'Draft saved.');
    if(!saved) {
      sessionStorage.removeItem('ghostpage-draft');
      history.replaceState(null,'',editorPath(updated.id));
    }
    return updated;
  }
  const save = () => operation(async()=>{await saveDraft();});
  const publish = () => operation(async()=>{
    const draft=(!saved||dirty)?await saveDraft():saved;
    const result=await request<OwnedPage>('/api/pages/'+draft.id+'/publish','POST',{revision:draft.revision,minutes:duration});
    apply(result,'Your page is live.');
  });
  const revoke = () => operation(async()=>{
    const result=await request<OwnedPage>('/api/pages/'+saved?.id+'/revoke','POST');
    setConfirm(false);apply(result,'Link revoked.');
  });
  const copy = () => operation(async()=>{await navigator.clipboard.writeText(link);setStatus('Link copied.');});
  const generate = () => operation(async()=>{
    const generated=await request<Page>('/api/ai/generate','POST',{prompt});
    setPage(generated);setShowAi(false);setStatus('AI draft ready for review.');
  });
  return <div className="editor">
    <div className="dash-heading editor-heading"><div><a className="text-link back" href={account?pagesPath:'/templates'}><ArrowLeft size={16}/>{account?'My pages':'Templates'}</a>
      <h1>{saved?'Edit page':'Create a page'}</h1></div>
      {saved&&<Badge status={saved.status}/>}</div>
    {error&&<Alert>{error} {conflict&&<button className="link-button" onClick={()=>operation(async()=>{
      const item=await request<OwnedPage>('/api/pages/'+saved?.id);apply(item,'Loaded the saved draft.');
    })}>Reload saved draft</button>}</Alert>}
    {status&&<p className="success" role="status"><Check size={16}/>{status}</p>}
    <div className="editor-grid">
      <fieldset className="panel fieldset" disabled={busy||locked}>
        <legend>Page content</legend>
        <label>Title<input maxLength={100} value={page.title} onChange={e=>setPage({...page,title:e.target.value})}/></label>
        <label>Description<textarea maxLength={240} rows={3} value={page.description} onChange={e=>setPage({...page,description:e.target.value})}/></label>
        <label>Theme<select value={page.theme} onChange={e=>setPage({...page,theme:e.target.value as Theme})}>
          <option value="midnight">Midnight</option><option value="paper">Paper</option><option value="violet">Violet</option>
        </select></label>
        {page.sections.map((block,index)=><div className="block-editor" key={index}>
          <div className="block-label"><strong>{block.type} {index+1}</strong><div className="inline-actions">
            <button className="icon" aria-label={'Move block '+(index+1)+' up'} disabled={index===0} onClick={()=>reorder(index,-1)}><ArrowUp size={15}/></button>
            <button className="icon" aria-label={'Move block '+(index+1)+' down'} disabled={index===page.sections.length-1} onClick={()=>reorder(index,1)}><ArrowDown size={15}/></button>
            <button className="icon" aria-label={'Remove block '+(index+1)} onClick={()=>setPage({...page,sections:page.sections.filter((_,i)=>i!==index)})}><X size={15}/></button>
          </div></div>
          {block.type==='button'?<>
            <label>Button label<input maxLength={64} value={block.label} onChange={e=>updateSection(index,{...block,label:e.target.value})}/></label>
            <label>HTTPS URL<input type="url" maxLength={512} value={block.url} onChange={e=>updateSection(index,{...block,url:e.target.value})}/></label>
          </>:<label>{block.type==='heading'?'Heading text':'Paragraph text'}<textarea rows={block.type==='heading'?2:4} maxLength={block.type==='heading'?160:1600} value={block.text} onChange={e=>updateSection(index,{...block,text:e.target.value})}/></label>}
        </div>)}
        <div className="inline-actions wrap">
          <button className="button secondary small" disabled={page.sections.length>=24} onClick={()=>addBlock('heading')}><Plus size={14}/> Heading</button>
          <button className="button secondary small" disabled={page.sections.length>=24} onClick={()=>addBlock('paragraph')}><Plus size={14}/> Paragraph</button>
          <button className="button secondary small" disabled={page.sections.length>=24} onClick={()=>addBlock('button')}><Plus size={14}/> Button</button>
        </div>
        {ai&&<button className="button secondary small" onClick={()=>setShowAi(!showAi)}><Sparkles size={16}/> {showAi?'Close AI draft':'Draft with AI'}</button>}
        {showAi&&<div className="form"><label>Describe your page<textarea rows={4} maxLength={1200} value={prompt} onChange={e=>setPrompt(e.target.value)}/></label><small>Generating replaces the current editor content. Review and save your draft when ready.</small>
          <button className="button secondary small" disabled={!prompt.trim()} onClick={generate}>Generate draft <Sparkles size={15}/></button></div>}
      </fieldset>
      <div className="editor-right">
        <div className="panel editor-preview"><div className="preview-bar"><strong>Preview</strong><div className="inline-actions">
          <button className="icon" aria-label="Desktop preview" aria-pressed={!mobile} onClick={()=>setMobile(false)}><Monitor size={17}/></button>
          <button className="icon" aria-label="Mobile preview" aria-pressed={mobile} onClick={()=>setMobile(true)}><Smartphone size={17}/></button>
        </div></div><Preview page={page} mobile={mobile}/></div>
        <div className="panel publishing">
          <h2>Publishing</h2>
          {account ? <>
            {link&&<div className="published"><p>Expires {dateTime(saved!.expiresAt!)}</p>
              <a className="public-url" href={link} target="_blank" rel="noreferrer">{link}<ExternalLink size={15}/></a>
              <button className="button secondary small" disabled={busy} onClick={copy}><Link2 size={15}/> Copy link</button></div>}
            {!locked&&<fieldset disabled={busy}>
              <label>Expires after<select value={duration} onChange={e=>setDuration(Number(e.target.value))}>
                <option value={5}>5 minutes</option><option value={60}>1 hour</option><option value={360}>6 hours</option><option value={1440}>24 hours</option>
              </select></label>
              <div className="inline-actions wrap"><button className="button secondary" onClick={save}>Save draft</button>
                <button className="button primary" onClick={publish}><Globe2 size={17}/>{link?'Republish':'Publish page'}</button></div>
            </fieldset>}
            {saved&&saved.status!=='draft'&&!locked&&(confirm
              ? <div className="confirm"><p>Revoke this link permanently?</p><div className="inline-actions wrap"><button className="button danger small" disabled={busy} onClick={revoke}>Revoke now</button>
                <button className="button secondary small" disabled={busy} onClick={()=>setConfirm(false)}>Cancel</button></div></div>
              : <button className="link-button danger-link" disabled={busy} onClick={()=>setConfirm(true)}>Revoke link</button>)}
            {locked&&<p>This page’s link has been permanently revoked.</p>}
          </>:<><p>Create an account to save this draft across devices and publish it.</p><ButtonLink href="/register?next=editor">Create an account <ArrowRight size={17}/></ButtonLink><a className="text-link" href="/login?next=editor">Log in</a></>}
        </div>
      </div>
    </div>
  </div>;
}

function LoadEditor({account,id}:{account:Account;id:string}) {
  const [result,setResult]=useState<OwnedPage>();
  const [error,setError]=useState('');
  useEffect(()=>{
    const controller=new AbortController();
    request<OwnedPage>('/api/pages/'+encodeURIComponent(id),'GET',undefined,controller.signal).then(setResult).catch(error=>{
      if(!controller.signal.aborted)setError(errorText(error));
    });
    return ()=>controller.abort();
  },[id]);
  if(error)return <Alert>{error}</Alert>;
  return result?<Editor account={account} initial={result}/>:<Spinner/>;
}
function Report({slug}:{slug:string}) {
  const [category,setCategory]=useState('phishing');
  const [detail,setDetail]=useState('');
  const [pending,setPending]=useState(false);
  const [sent,setSent]=useState(false);
  const [error,setError]=useState('');
  async function submit(event:FormEvent){
    event.preventDefault();setError('');setPending(true);
    try {await request('/api/abuse/report','POST',{slug,category,detail});setSent(true);}
    catch(error){setError(errorText(error));}finally{setPending(false);}
  }
  return <><Header/><main className="auth"><div className="eyebrow"><Shield size={15}/> Trust and safety</div><h1>Report this page.</h1>
    {sent?<p className="success" role="status"><Check size={16}/> Report submitted for review.</p>:<form className="form" onSubmit={submit}>
      <label>Reason<select value={category} onChange={e=>setCategory(e.target.value)}><option value="phishing">Phishing or impersonation</option><option value="harassment">Harassment</option><option value="other">Other</option></select></label>
      <label>What happened?<textarea rows={5} required maxLength={800} value={detail} onChange={e=>setDetail(e.target.value)}/></label>
      {error&&<Alert>{error}</Alert>}<button disabled={pending} className="button primary">{pending?'Sending…':'Submit report'}<ArrowRight size={17}/></button>
    </form>}
  </main><Footer/></>;
}
function Policy({privacy}:{privacy:boolean}){
  return <><Header/><main className="shell section-page legal"><h1>{privacy?'Privacy':'Acceptable use'}</h1>
    {privacy?<><p>GhostPage stores your email, a password hash, your drafts, published versions and session records. People with your live link can read the published page until it expires or is revoked.</p>
      <p>If you explicitly use AI generation, your prompt is sent to the configured AI provider. Keep passwords and sensitive personal data out of your prompt and published page.</p>
      <p>Copies made outside GhostPage may survive expiry. Abuse reports are stored for review.</p></>
      :<><p>Use GhostPage for lawful publishing. Phishing, impersonation, malware, credential collection, harassment and deceptive content are prohibited.</p>
      <p>Visitors can use the report link at the bottom of a published page. GhostPage can revoke links that violate these rules.</p></>}
  </main><Footer/></>;
}
function App(){
  const [account,setAccount] = useState<Account|null>(null);
  const [loading,setLoading] = useState(true);
  const [error,setError] = useState('');
  useEffect(()=>{
    const controller=new AbortController();
    request<Account>('/api/me','GET',undefined,controller.signal).then(setAccount).catch(error=>{
      if(!controller.signal.aborted&&!(error instanceof ApiError&&error.status===401))setError(errorText(error));
    }).finally(()=>{if(!controller.signal.aborted)setLoading(false);});
    return ()=>controller.abort();
  },[]);
  useEffect(()=>{
    const titles:Record<string,string>={'/templates':'Templates','/privacy':'Privacy','/acceptable-use':'Acceptable use','/login':'Log in','/register':'Create account'};
    if(titles[path]){
      document.title=titles[path]+' · GhostPage';
      document.querySelector<HTMLLinkElement>('link[rel=canonical]')?.setAttribute('href','https://ghost.ilrksy.com'+path);
    }
  },[]);
  if(path==='/')return <Landing account={account}/>;
  if(path==='/templates')return <Templates account={account}/>;
  if(path==='/login'||path==='/register')return <Auth register={path==='/register'}/>;
  if(path==='/privacy'||path==='/acceptable-use')return <Policy privacy={path==='/privacy'}/>;
  if(path.startsWith('/report/'))return <Report slug={path.slice(8)}/>;
  if(path==='/editor'||path.startsWith('/dashboard')){
    if(loading)return <><Header/><main className="shell section-page"><Spinner/></main></>;
    if(error)return <><Header/><main className="shell section-page"><Alert>{error}</Alert></main></>;
    if(path==='/editor')return account?<Workspace account={account}><Editor account={account}/></Workspace>
      :<><Header/><main className="shell public-editor"><Editor account={null}/></main><Footer/></>;
    if(!account)return <Auth register={false}/>;
    if(path==='/dashboard/pages/new')return <Workspace account={account}><Editor account={account}/></Workspace>;
    if(path.startsWith('/dashboard/pages/'))return <Workspace account={account}><LoadEditor account={account} id={path.slice(17)}/></Workspace>;
    return <Workspace account={account}><Dashboard/></Workspace>;
  }
  return <><Header account={account}/><main className="shell section-page"><h1>Page not found.</h1><ButtonLink href="/">Go home <ArrowRight size={17}/></ButtonLink></main><Footer/></>;
}
createRoot(document.getElementById('root')!).render(<App/>);
