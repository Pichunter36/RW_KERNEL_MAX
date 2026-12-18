/** Reusable, semantic-free Quiet Industrial controls for floating editors. */
export function rwSegment(label,onClick,active=false){
 const b=document.createElement('button');b.type='button';b.textContent=label;b.className='rw-app-segment'+(active?' active':'');b.setAttribute('aria-pressed',String(active));b.addEventListener('click',onClick);return b;
}
export function appendRWSlider(target,label,value,min,max,step,onInput){
 const row=document.createElement('label');row.className='rw-app-slider';
 const text=document.createElement('span');text.textContent=label;
 const out=document.createElement('output');out.textContent=Number(value).toFixed(2);
 const inp=document.createElement('input');inp.type='range';inp.min=String(min);inp.max=String(max);inp.step=String(step);inp.value=String(value);
 inp.setAttribute('aria-label',label);
 inp.addEventListener('input',()=>{out.textContent=Number(inp.value).toFixed(2);onInput(Number(inp.value));});
 row.append(text,inp,out);target.appendChild(row);return inp;
}
