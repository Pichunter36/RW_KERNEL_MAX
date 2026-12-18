import {PRIMITIVE_PREVIEW_TYPES} from './primitive_registry.generated.js';
// S3.2: provider management presentation. No provider-specific dependencies.
// Only data-driven descriptors are rendered. Native commands own the registry state.
const NS='http://www.w3.org/2000/svg';
export function activeTypes(catalog){return (catalog?.types||[]).filter(t=>t.available!==false);}
export function providerCounts(catalog){return {enabled:(catalog?.providers||[]).filter(p=>p.enabled).length,total:(catalog?.providers||[]).length};}
export function providerDiagnostics(catalog){
 const host=document.createElement('section');host.className='rw-provider-list';
 const heading=document.createElement('h3');heading.textContent='PROVIDERS / CAPABILITIES';host.appendChild(heading);
 for(const item of catalog?.providers||[]){
  const row=document.createElement('div');row.className='rw-provider-row';
  const label=document.createElement('div');label.className='rw-provider-name';
  const name=document.createElement('strong');name.textContent=item.label;
  const detail=document.createElement('small');detail.textContent=`${item.providerId} · ${item.typeCount} types · ${item.version}`;
  label.append(name,detail);
  const button=document.createElement('button');button.type='button';button.className='rw-provider-toggle';
  button.dataset.providerToggle=item.providerId;button.dataset.enabled=String(!item.enabled);
  button.setAttribute('aria-pressed',String(item.enabled));button.title=item.enabled?'Disable provider':'Enable provider';
  const svg=document.createElementNS(NS,'svg');svg.setAttribute('viewBox','0 0 24 24');svg.setAttribute('aria-hidden','true');
  const path=document.createElementNS(NS,'path');path.setAttribute('d',item.enabled?'M6 12l4 4 8-8':'M6 6l12 12M18 6 6 18');
  svg.appendChild(path);button.appendChild(svg);
  row.append(label,button);host.appendChild(row);
 }
 return host;
}
export const PREVIEW_REGISTRY={revision:1,providers:[
 {providerId:'rw.provider.primitives',label:'Primitive Geometry',version:'0.5.0',enabled:true,typeCount:PRIMITIVE_PREVIEW_TYPES.length},
 {providerId:'rw.provider.scene',label:'Scene Structure',version:'0.3.1',enabled:true,typeCount:1},
 {providerId:'rw.provider.profiles',label:'Profiles & Revolve',version:'0.3.4',enabled:true,typeCount:1},
]};
