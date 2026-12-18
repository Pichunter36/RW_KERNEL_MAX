// Generic engine log viewer. No renderer mode changes, SDK logic or file access.
export const LOG_FILTERS=Object.freeze(['ALL','FRAME','ERRORS']);
export function filterRuntimeLines(snapshot,filter='ALL'){
 const rows=Array.isArray(snapshot?.lines)?snapshot.lines.filter(v=>typeof v==='string'):[];
 if(filter==='FRAME')return rows.filter(line=>/\bframe=\d+\b/.test(line));
 if(filter==='ERRORS')return rows.filter(line=>/\[(ERROR|WARN|WARNING)\]/.test(line));
 return rows;
}
export function runtimeLogReport(snapshot,build){
 if(!snapshot||!Array.isArray(snapshot.lines)||snapshot.error)return '';
 return `RW_KERNEL_GPU · Runtime Diagnostics\nBuild: ${build}\nProcess: ${snapshot.processId}\nWindow: ${snapshot.truncated?'bounded / truncated':'available tail'}\n\n${filterRuntimeLines(snapshot).join('\n')}\n`;
}
