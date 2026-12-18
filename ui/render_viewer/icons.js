/** Render Viewer-owned outline SVG registry (no global toolbar dependencies). */
const PATHS=Object.freeze({
  'rv-screen':'<rect x="2" y="4" width="20" height="16"/><path d="M7 20v2m10-2v2M4 8h16"/>',
  'rv-capture':'<rect x="3" y="7" width="18" height="14"/><path d="M7 7 9 4h6l2 3"/><circle cx="12" cy="14" r="3.4"/>',
  'rv-hdr-full':'<path d="M3 3h18v18H3Z M3 9h18 M9 3v18"/><path d="m12 15 2-3 2 3 2-3"/>',
  'rv-hdr-beauty':'<path d="M3 3h18v18H3Z"/><path d="m6 16 4-5 3 3 5-6"/><path d="m17 3 1 3 3 1-3 1-1 3-1-3-3-1 3-1Z"/>',
  'rv-hdr':'<path d="M4 4h16v16H4Z"/><path d="M8 13h8M12 9v8"/><path d="M2 8V2h6m8 0h6v6M2 16v6h6m8 0h6v-6"/>',
  'rv-scope':'<path d="M3 4v16h18"/><path d="M5 15l3-6 3 5 4-8 5 7"/>',
  'rv-copy':'<rect x="8" y="8" width="12" height="12"/><path d="M5 16H3V3h13v2"/>',
  'rv-save':'<path d="M4 3h13l4 4v14H4Z"/><path d="M7 3v7h10V3M8 21v-8h9v8"/>',
  'rv-import':'<path d="M3 5h18v14H3Z"/><path d="M7 14l3-3 3 3 3-5 3 5M12 3v9m-3-3 3 3 3-3"/>',
  'rv-wipe':'<rect x="3" y="4" width="18" height="16"/><path d="M12 4v16M9 10l3 3 3-3"/>',
  'rv-blink':'<path d="M2 12s4-6 10-6 10 6 10 6-4 6-10 6S2 12 2 12Z"/><circle cx="12" cy="12" r="3"/><path d="M12 2v2m0 16v2"/>',
  'rv-overlay':'<rect x="3" y="3" width="13" height="13"/><rect x="8" y="8" width="13" height="13"/>',
  'rv-diff':'<rect x="3" y="4" width="18" height="16"/><path d="m6 14 4-4 3 4 5-5"/>',
  'rv-fit':'<path d="M9 3H3v6m12-6h6v6M3 15v6h6m12-6v6h-6"/>',
  'rv-one':'<rect x="3" y="3" width="18" height="18"/><path d="M12 8v8m-2-6 2-2"/>',
  'rv-inspector':'<circle cx="12" cy="12" r="9"/><path d="M12 11v6m0-10v1"/>',
  'rv-history':'<path d="M3 5v5h5M4 10a8 8 0 1 1 0 5"/><path d="M12 7v5l4 3"/>',
  'rv-menu':'<circle cx="5" cy="12" r="1.2"/><circle cx="12" cy="12" r="1.2"/><circle cx="19" cy="12" r="1.2"/>',
 'view-split':'<rect x="2" y="4" width="20" height="16"/><path d="M12 4v16"/>',
 'rv-viewer':'<rect x="3" y="4" width="18" height="16"/><path d="m5 16 5-5 3 2 3-4 3 4"/><path d="M15 2h7v7"/>',
});
export function viewerIcon(id){
 const path=PATHS[id];
 if(!path)throw Error('VIEWER_UNKNOWN_ICON:'+id);
 return `<svg aria-hidden="true" xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.45" stroke-linecap="round" stroke-linejoin="round">${path}</svg>`;
}
