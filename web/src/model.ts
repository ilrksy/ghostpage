import type { components } from './api-schema';

type Schemas = components['schemas'];
export type Block = Schemas['Block'];
export type Theme = Schemas['Theme'];
export type Page = Schemas['Page'];
export type PageStatus = Schemas['PageStatus'];
export type OwnedPage = Schemas['OwnedPage'];
export type Account = Schemas['Account'];

export const blank:Page = {schemaVersion:1,title:'Untitled page',description:'',theme:'midnight',sections:[]};
export const templates: {id:string;label:string;category:string;page:Page}[] = [
  {id:'launch',label:'Product launch',category:'Announcement',page:{
    schemaVersion:1,title:'Something new is coming.',description:'A first look at what we’ve been building.',theme:'midnight',
    sections:[{type:'heading',text:'A short window to see what’s next'},{type:'paragraph',text:'The preview is open for today only. Look around while it’s here.'}]
  }},
  {id:'event',label:'Event invite',category:'Events',page:{
    schemaVersion:1,title:'An evening worth keeping free.',description:'Friday, 7:00 PM · The Studio',theme:'violet',
    sections:[{type:'heading',text:'You’re invited'},{type:'paragraph',text:'Come by for an evening of good company. Save the date and bring a friend.'}]
  }},
  {id:'freelance',label:'Freelance pitch',category:'Portfolio',page:{
    schemaVersion:1,title:'A first look at your new site.',description:'A short-lived share for your review window.',theme:'paper',
    sections:[{type:'heading',text:'The direction'},{type:'paragraph',text:'A focused landing page that gives your offer room to breathe. Let’s discuss what belongs above the fold.'}]
  }},
];

export class ApiError extends Error {
  constructor(public status:number, public code:string, message:string) {super(message);}
}
export async function request<T>(url:string, method='GET', body?:unknown, signal?:AbortSignal):Promise<T> {
  const response = await fetch(url,{
    method, signal, credentials:'same-origin',
    headers:method==='GET' ? undefined : {'Content-Type':'application/json','X-GhostPage':'1'},
    body:body===undefined ? undefined : JSON.stringify(body),
  });
  if (!response.ok) {
    const problem = await response.json().catch(()=>null);
    throw new ApiError(response.status,problem?.code??'request_failed',problem?.message??'The request failed. Try again.');
  }
  if (response.status===204) return undefined as T;
  if (response.headers.get('Content-Type')?.includes('text/html')) return await response.text() as T;
  return await response.json() as T;
}
export const errorText = (error:unknown) => error instanceof Error ? error.message : 'Something went wrong.';
export function dateTime(value:string) {
  return new Intl.DateTimeFormat(undefined,{dateStyle:'medium',timeStyle:'short'}).format(new Date(value));
}
