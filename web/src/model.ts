import type { components } from './api-schema';

type Schemas = components['schemas'];
export type Block = Schemas['Block'];
export type Theme = Schemas['Theme'];
export type Page = Schemas['Page'];
export type PageStatus = Schemas['PageStatus'];
export type OwnedPage = Schemas['OwnedPage'];
export type Account = Schemas['Account'];
export type Config = Schemas['Config'];

export const blank:Page = {schemaVersion:1,title:'Untitled page',description:'',theme:'paper',sections:[]};
export const templates: {id:string;label:string;page:Page}[] = [
  {id:'launch',label:'Product launch',page:{
    schemaVersion:1,title:'Field Notes is out',description:'A small planning notebook, available to preview today.',theme:'paper',
    sections:[{type:'heading',text:'Inside the notebook'},{type:'paragraph',text:'Weekly spreads, numbered pages and room for project notes.'}]
  }},
  {id:'event',label:'Event invite',page:{
    schemaVersion:1,title:'Studio open day',description:'Saturday, 2–5 pm · 18 Market Street',theme:'violet',
    sections:[{type:'heading',text:'What to expect'},{type:'paragraph',text:'Drop in for a tour and meet the people who work here.'}]
  }},
  {id:'freelance',label:'Client preview',page:{
    schemaVersion:1,title:'Homepage review',description:'Draft for feedback before Thursday.',theme:'paper',
    sections:[{type:'heading',text:'What to review'},{type:'paragraph',text:'Check the opening message, pricing and the contact button. Send comments before the review closes.'}]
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
