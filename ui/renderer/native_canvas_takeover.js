/** Clear retained legacy WebGL pixels before RW08 hands the same viewport to
 * the Wry DirectComposition presentation layer. Input ownership stays in MAX.
 * This is a one-time clear, NOT a 3D draw or an alternate rendering pipeline.
 */
export function clearLegacyCanvasForNative(gl){
 if(!gl)throw Error('RW08_I5_WEBGL_CLEAR_CONTEXT_MISSING');
 gl.bindFramebuffer(gl.FRAMEBUFFER,null);
 gl.disable(gl.SCISSOR_TEST);
 gl.colorMask(true,true,true,true);
 gl.depthMask(true);
 gl.clearColor(0,0,0,0);
 gl.clear(gl.COLOR_BUFFER_BIT|gl.DEPTH_BUFFER_BIT);
 gl.flush();
}
