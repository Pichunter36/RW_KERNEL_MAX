/** PFC-2C: user-facing HDR ROI capture policy for Pilot-managed Wry DXR. */
export function pfc2cPointFromViewport(pointer,rect){
 const x=Number(pointer.clientX),y=Number(pointer.clientY);
 if(!Number.isFinite(x)||!Number.isFinite(y)||!(rect.width>0)||!(rect.height>0) ||
     x<rect.left||x>rect.right||y<rect.top||y>rect.bottom)throw Error('RW_PFC2C_VIEWPORT_POINT_INVALID');
 return {u:Math.max(0,Math.min(1,(x-rect.left)/rect.width)),
         v:Math.max(0,Math.min(1,(y-rect.top)/rect.height))};
}
export function pfc2cReportHealth(report){
 if(report?.status!=='FENCED_CAPTURE'||!Array.isArray(report.channels))return 'CAPTURE_INVALID';
 const physical=report.channels.find(c=>c.name==='physical_hdr');
 const diffuse=report.channels.find(c=>c.name==='diffuse_factor');
 const specular=report.channels.find(c=>c.name==='specular_factor');
 const meanSpec=report.channels.find(c=>c.name==='mean_specular');
 if(!physical||!diffuse||!specular||!meanSpec)return 'CHANNELS_MISSING';
 const unlit=[diffuse,specular,meanSpec].every(c=>Number(c.max)===0);
 if(unlit)return 'ROI_BACKGROUND_ONLY';
 if(report.channels.some(c=>Number(c.nonfinite)>0))return 'NONFINITE_PRESENT';
 return 'ROI_VALID';
}
export function pfc2cKeyChannels(report){
 const names=['physical_hdr','current_specular','mean_specular','hit_t_mm','relax_specular'];
 return names.map(n=>report?.channels?.find(c=>c.name===n)).filter(Boolean);
}
