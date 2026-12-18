// Capturing keyboard router: actions are callbacks, independent of browser defaults.
// Future Settings UI may bind to getBindings()/setBinding(); no shortcut logic in app.js.
export function normalizeShortcut(e){
 const modifiers=[];if(e.ctrlKey||e.metaKey)modifiers.push('Mod');if(e.shiftKey)modifiers.push('Shift');if(e.altKey)modifiers.push('Alt');
 const key=e.code==='Space'?'Space':e.key.length===1?e.key.toUpperCase():e.key;
 return [...modifiers,key].join('+');
}
export function createShortcutManager(target,actions){
 const bindings=new Map();let enabled=true;
 const isEditing=el=>Boolean(el?.closest?.('input,textarea,select,[contenteditable="true"]'));
 const onKey=e=>{if(!enabled)return;const shortcut=normalizeShortcut(e);const action=bindings.get(shortcut);
  if(shortcut==='Escape'&&actions.escape){e.preventDefault();e.stopImmediatePropagation();actions.escape();return;}
  // Suppress browser Save/Open in editing context; shortcuts are reserved for the editor.
  if(['Mod+S','Mod+O','Mod+P'].includes(shortcut)){e.preventDefault();e.stopImmediatePropagation();actions.reserved?.(shortcut);return;}
  if(!action)return;
  if(isEditing(e.target)&&( !shortcut.startsWith('Mod+')||['Mod+C','Mod+V','Mod+X','Mod+A'].includes(shortcut)))return;
  e.preventDefault();e.stopImmediatePropagation();actions.invoke?.(action,e);
 };
 target.addEventListener('keydown',onKey,true);
 return {register(shortcut,action){if(bindings.has(shortcut))throw Error('SHORTCUT_CONFLICT '+shortcut);bindings.set(shortcut,action)},getBindings(){return Object.fromEntries(bindings)},setBinding(shortcut,action){for(const [k,v] of bindings)if(v===action)bindings.delete(k);if(bindings.has(shortcut))throw Error('SHORTCUT_CONFLICT '+shortcut);bindings.set(shortcut,action)},dispose(){target.removeEventListener('keydown',onKey,true)},setEnabled(value){enabled=Boolean(value)}};
}
