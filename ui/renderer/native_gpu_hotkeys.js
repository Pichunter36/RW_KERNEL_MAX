/** Physical-key native GPU shortcuts, independent of RU/EN layouts. */
const MODE_BY_CODE=Object.freeze({
 Digit1:'solid',Digit2:'solid-feature',Digit3:'solid-wire',Digit4:'wire',
 Digit5:'hidden-line',Digit6:'x-ray',Digit7:'ghost',Digit8:'clay',Digit9:'beauty',Digit0:'beauty-progressive',
 Numpad1:'solid',Numpad2:'solid-feature',Numpad3:'solid-wire',Numpad4:'wire',
 Numpad5:'hidden-line',Numpad6:'x-ray',Numpad7:'ghost',Numpad8:'clay',Numpad9:'beauty',Numpad0:'beauty-progressive',
});
const MODE_BY_KEY=Object.freeze({'1':'solid','2':'solid-feature','3':'solid-wire',
 '4':'wire','5':'hidden-line','6':'x-ray',
 '7':'ghost','8':'clay','9':'beauty','0':'beauty-progressive'});
export function nativeGpuShortcut(event){
 if(event?.ctrlKey||event?.altKey||event?.metaKey)return null;
 // code is the physical scan position; key reflects input language.
 if(typeof event?.code==='string'&&event.code&&event.code!=='Unidentified'){
  if(event.code==='KeyG')return {type:'grid'};
  return MODE_BY_CODE[event.code]?{type:'mode',value:MODE_BY_CODE[event.code]}:null;
 }
 if(typeof event?.key!=='string')return null;
 if(event.key.toLowerCase()==='g')return {type:'grid'};
 return MODE_BY_KEY[event.key]?{type:'mode',value:MODE_BY_KEY[event.key]}:null;
}
