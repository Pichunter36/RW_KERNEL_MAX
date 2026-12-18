/** II4-VS2: a discreet viewport instrument for visual/lighting settings.
 * This is a semantically accessible button without button chrome. It never
 * owns camera input, modes, renderer state or document data.
 */
export function mountVisualSettingsShortcut(viewport,{onToggle}={}){
 if(!viewport||typeof onToggle!=='function')throw Error('RW_VS2_VISUAL_SHORTCUT_INVALID');
 const trigger=document.createElement('button');
 trigger.type='button';trigger.className='rw-visual-settings-trigger';
 trigger.dataset.visualSettings='';
 trigger.title='Render Settings · hover for view modes';
 trigger.setAttribute('aria-label','Open Viewport / Render Settings; hover for view modes');
 trigger.setAttribute('aria-controls','rw-visual-settings-window');
 trigger.setAttribute('aria-expanded','false'); // Mode-chooser popup; Render Settings state uses aria-pressed.
 trigger.innerHTML='<svg viewBox="0 0 24 24" aria-hidden="true" focusable="false" fill="none" stroke="currentColor" stroke-width="1.45" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3.4"/><path d="M12 2.5v2.4M12 19.1v2.4M2.5 12h2.4M19.1 12h2.4M5.28 5.28l1.7 1.7M17.02 17.02l1.7 1.7M18.72 5.28l-1.7 1.7M6.98 17.02l-1.7 1.7"/></svg>';
 const stop=e=>e.stopPropagation();
 trigger.addEventListener('pointerdown',stop);
 trigger.addEventListener('pointerup',stop);
 trigger.addEventListener('click',e=>{e.preventDefault();e.stopPropagation();onToggle();});
 trigger.addEventListener('wheel',stop,{passive:true});
 viewport.appendChild(trigger);
 return Object.freeze({element:trigger,setExpanded(open){
  trigger.setAttribute('aria-pressed',String(Boolean(open)));
  trigger.classList.toggle('is-open',Boolean(open));
 },dispose(){trigger.remove();}});
}
