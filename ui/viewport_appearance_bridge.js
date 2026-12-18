/** The only Stage A presentation boundary combining lighting and materials.
 * No knowledge of editors, windows, persistence, or RW_KERNEL authoring data.
 */
export function createViewportAppearanceBridge(viewport,lightingStore,materialStore){
 if(typeof viewport?.setPreviewAppearance!=='function')throw Error('VIEWPORT_APPEARANCE_TARGET_REQUIRED');
 return {sync(){viewport.setPreviewAppearance({
  lighting:lightingStore.getLighting(),
  assignments:materialStore.getAssignments(),
  materials:new Map(materialStore.list().map(m=>[m.id,m])),
 });}};
}
