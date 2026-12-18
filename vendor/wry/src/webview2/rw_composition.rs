// RW_KERNEL_MAX / RC18 P3: Wry-owned WebView2 visual hosting + scoped input/access.
// This module is compiled INSIDE the patched Wry Windows backend; it does not
// create an editor window, a DocumentState or an alternative IPC bridge.
// Lifetime and COM apartment: owned by InnerWebView on the STA/UI thread.
// Not yet production-accepted; the Wry input subclass and Tauri runtime
// routing are subsequent integration work.
use std::sync::mpsc;
use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
#[path = "rw_composition_input.rs"]
mod input;
use input::WryCompositionInput;

thread_local! {
    // Registered at controller creation and removed on InnerWebView drop.
    // COM references are never transported across threads or processes.
    static VISUALS: RefCell<HashMap<usize, WryGpuVisualPair>> =
        RefCell::new(HashMap::new());
}

// Both native visuals belong to ONE Wry CompositionController/target. Their
// contents remain separate DXGI swapchains; only z-order commits are atomic.
struct WryGpuVisualPair {
    // The unscaled physical-pixel anchor owns placement in HWND coordinates.
    // The child owns only the DXR swapchain and its output-to-viewport scale.
    // Keeping these transforms on different nodes makes placement invariant
    // under adaptive output resolution (including 4K and non-integer DPR).
    anchors:[IDCompositionVisual;2],
    visuals:[IDCompositionVisual;2],
    scales:[IDCompositionScaleTransform;2],
    root:IDCompositionVisual,
    device:IDCompositionDevice,
    physical_left:f32,physical_top:f32,
    // Log only changed per-slot transforms: diagnosing actual parent-HWND
    // origin versus DOM viewport without flooding the GPU frame log.
    last_logged_layout:[Option<(u32,u32,u32,u32,i32,i32)>;2],
}

/// Runtime proof of the effective backdrop AFTER Wry init_webview. An
/// options3 alpha-zero request is insufficient if init_webview overrides it.
/// This must be called on the creator STA, never from JS or GPU worker.
pub(crate) fn has_transparent_webview_backdrop(
    controller: &ICoreWebView2Controller,
) -> bool {
    let Ok(v2) = controller.cast::<ICoreWebView2Controller2>() else { return false; };
    let mut color = COREWEBVIEW2_COLOR { R: 0, G: 0, B: 0, A: 255 };
    unsafe { v2.DefaultBackgroundColor(&mut color).is_ok() && color.A == 0 }
}

fn controller_key(controller: &ICoreWebView2Controller) -> usize {
    controller.as_raw() as usize
}

/// Call only on the creator STA and only while the matching WebView exists.
/// The caller MUST NOT retain `visual_value` outside the visitor. This is an
/// unsafe native presentation hook, not a JS/IPC interface.
pub(crate) unsafe fn visit_gpu_visual<R>(
    controller: &ICoreWebView2Controller,
    visitor: impl FnOnce(*mut c_void) -> R,
) -> Option<R> {
    unsafe { visit_gpu_visual_slot(controller,0,visitor) }
}

/// Slot 0 and slot 1 are the same Wry-owned DComp tree. Slot 1 stages the
/// next scene BEHIND the currently published visual until native Present OK.
pub(crate) unsafe fn visit_gpu_visual_slot<R>(
    controller: &ICoreWebView2Controller,slot:u32,
    visitor: impl FnOnce(*mut c_void) -> R,
)->Option<R>{
    if slot>1{return None;}
    VISUALS.with(|visuals|{
        let borrow=visuals.borrow();
        borrow.get(&controller_key(controller)).map(|pair|
            visitor(pair.visuals[slot as usize].as_raw()))
    })
}

/// Layout is in physical viewport pixels. Both slots must have identical
/// offsets and the same scale; only the native output extent differs.
pub(crate) fn position_gpu_visual_for_controller(
    controller: &ICoreWebView2Controller, left: f32, top: f32,
) -> bool {
    if !left.is_finite() || !top.is_finite() || left.abs()>16384.0 || top.abs()>16384.0 {
        return false;
    }
    // Legacy position+scale pair is preserved for the source API, but the
    // physical offset is now applied to an UNSCALED parent anchor, not the
    // scaled content visual. This removes order-dependent offset/scale math.
    VISUALS.with(|visuals| {
        let mut borrow=visuals.borrow_mut();
        borrow.get_mut(&controller_key(controller)).is_some_and(|pair|{
            pair.physical_left=left;pair.physical_top=top;true
        })
    })
}

pub(crate) fn scale_gpu_visual_for_controller(
    controller:&ICoreWebView2Controller,scale_x:f32,scale_y:f32,
)->bool{
    if !scale_x.is_finite()||!scale_y.is_finite()||
       !(0.25..=8.0).contains(&scale_x)||!(0.25..=8.0).contains(&scale_y){return false;}
    VISUALS.with(|visuals|{
        let borrow=visuals.borrow();
        borrow.get(&controller_key(controller)).is_some_and(|pair|unsafe{
            pair.anchors.iter().all(|a|
                a.SetOffsetX2(pair.physical_left).is_ok()&&
                a.SetOffsetY2(pair.physical_top).is_ok())&&
            pair.scales.iter().all(|s|
                s.SetScaleX2(scale_x).is_ok()&&s.SetScaleY2(scale_y).is_ok())&&
            pair.device.Commit().is_ok()
        })
    })
}

/// P19: atomic per-slot viewport layout. A hidden geometry stage can have a
/// different render-target size from the currently visible swapchain. Never
/// apply a new scene's scale to BOTH slots: doing so distorts the published
/// frame until stage activation, and can persist during quality-tier changes.
/// The caller supplies physical coordinates from the same WebGL viewport.
pub(crate) fn layout_gpu_visual_slot_for_controller(
    controller:&ICoreWebView2Controller,slot:u32,
    left:f32,top:f32,scale_x:f32,scale_y:f32,
)->bool{
    if slot>1||!left.is_finite()||!top.is_finite()||
       left.abs()>16384.0||top.abs()>16384.0||
       !scale_x.is_finite()||!scale_y.is_finite()||
       !(0.25..=8.0).contains(&scale_x)||!(0.25..=8.0).contains(&scale_y){return false;}
    VISUALS.with(|visuals|{
        let mut borrow=visuals.borrow_mut();
        borrow.get_mut(&controller_key(controller)).is_some_and(|pair|unsafe{
            let anchor=&pair.anchors[slot as usize];
            let s=&pair.scales[slot as usize];
            // WebView DOM boundingClientRect() is relative to the WebView
            // viewport. The DComp root is attached to the PARENT HWND.
            // ICoreWebView2Controller::Bounds is measured in that HWND's
            // physical coordinates, so add it before the DComp transform.
            // This matters when WebView2 is not located at HWND client (0,0).
            let mut web_bounds=RECT::default();
            if controller.Bounds(&mut web_bounds).is_err(){return false;}
            let physical_left=left+web_bounds.left as f32;
            let physical_top=top+web_bounds.top as f32;
            if !physical_left.is_finite()||!physical_top.is_finite(){return false;}
            // CRITICAL P20.2: this transform is a TWO-LEVEL DComp tree.
            // root -> unscaled anchor(left,top) -> scaled GPU content.
            // An anchor offset is never multiplied (or divided) by the
            // child's scale. The same physical origin is obtained at every
            // render resolution and on both active/staging slots.
            let committed=anchor.SetOffsetX2(physical_left).is_ok()&&
                anchor.SetOffsetY2(physical_top).is_ok()&&
                s.SetScaleX2(scale_x).is_ok()&&
                s.SetScaleY2(scale_y).is_ok()&&
                pair.device.Commit().is_ok();
            if committed {
                let fingerprint=(left.to_bits(),top.to_bits(),scale_x.to_bits(),
                    scale_y.to_bits(),web_bounds.left,web_bounds.top);
                if pair.last_logged_layout[slot as usize]!=Some(fingerprint){
                    eprintln!("[RC18] WRY_GPU_VISUAL_PHYSICAL_LAYOUT; slot={}; webviewBounds={},{}; domPhysical={:.1},{:.1}; composedOrigin={:.1},{:.1}; scale={:.5},{:.5}; hierarchy=unscaled-anchor+scaled-content",
                        slot,web_bounds.left,web_bounds.top,left,top,physical_left,physical_top,scale_x,scale_y);
                    eprintln!("[RC18] WRY_GPU_ANCHOR_LAYOUT_OK; slot={}; anchor={:.1},{:.1}; scale={:.5},{:.5}; physicalOffsetInvariant=1",
                        slot,physical_left,physical_top,scale_x,scale_y);
                    pair.last_logged_layout[slot as usize]=Some(fingerprint);
                }
            }
            committed
        })
    })
}

/// Commit changes the z-order of the new GPU visual ONCE, after successful
/// first Present. Old native pixels stay published until this single commit.
pub(crate) fn activate_gpu_visual_for_controller(
    controller:&ICoreWebView2Controller,slot:u32,
)->bool{
    if slot>1{return false;}
    VISUALS.with(|visuals|{
        let borrow=visuals.borrow();
        borrow.get(&controller_key(controller)).is_some_and(|pair|unsafe{
            // Z-order swaps the full anchored subtree, not the scaled
            // content child. The published slot's transform is untouched.
            let next=&pair.anchors[slot as usize];
            let old=&pair.anchors[1-slot as usize];
            pair.root.RemoveVisual(next).is_ok()&&
            pair.root.AddVisual(next,true,old).is_ok()&&
            pair.device.Commit().is_ok()
        })
    })
}

/// Commit the Wry-owned DComp device AFTER the DXR v4 presenter sets content.
/// No additional IDCompositionTarget may be created by the renderer.
pub(crate) fn commit_for_controller(controller: &ICoreWebView2Controller) -> bool {
    VISUALS.with(|visuals| {
        let borrow = visuals.borrow();
        borrow.get(&controller_key(controller))
            .is_some_and(|pair| unsafe {pair.device.Commit().is_ok()})
    })
}

use webview2_com::{
    Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_COLOR, ICoreWebView2CompositionController,
        ICoreWebView2Controller, ICoreWebView2Controller2, ICoreWebView2ControllerOptions3,
        ICoreWebView2Environment,
        ICoreWebView2Environment10,
    },
    CreateCoreWebView2CompositionControllerCompletedHandler,
};
use windows::{
    core::{HSTRING, Interface},
    Win32::{
        Foundation::{HWND, RECT, E_POINTER, E_UNEXPECTED},
        Graphics::{
            DirectComposition::{
                DCompositionCreateDevice, IDCompositionDevice,
                IDCompositionTarget, IDCompositionVisual,IDCompositionScaleTransform,IDCompositionTransform,
            },
            Dxgi::IDXGIDevice,
        },
    },
};

/// One and only one DComp target for this particular Wry container HWND.
/// Fields deliberately own real COM references; no raw pointer is sent to JS.
/// The `gpu_visual` stays empty until RW_KERNEL_GPU attaches its DXR swapchain.
#[allow(dead_code)]
pub(super) struct WryCompositionOwner {
    pub(super) composition: ICoreWebView2CompositionController,
    pub(super) device: IDCompositionDevice,
    pub(super) target: IDCompositionTarget,
    pub(super) root_visual: IDCompositionVisual,
    pub(super) gpu_anchor: IDCompositionVisual,
    pub(super) gpu_staging_anchor: IDCompositionVisual,
    pub(super) gpu_visual: IDCompositionVisual,
    pub(super) gpu_staging_visual: IDCompositionVisual,
    pub(super) web_visual: IDCompositionVisual,
    input: WryCompositionInput,
    controller_key: usize,
}

impl Drop for WryCompositionOwner {
    fn drop(&mut self) {
        // Must run on the same STA that created the CompositionController.
        // Ignore COM teardown errors; Windows may already be destroying HWND.
        // Remove input subclass and scoped GPU-visual registration first.
        self.input.detach();
        VISUALS.with(|v| { v.borrow_mut().remove(&self.controller_key); });
        unsafe {
            let _ = self.composition.SetRootVisualTarget(None::<&windows::core::IUnknown>);
            let _ = self.target.SetRoot(None::<&IDCompositionVisual>);
            let _ = self.device.Commit();
        }
    }
}

/// Returns the SAME base controller type used by Wry::init_webview and its
/// existing IPC/protocol/navigation/initialization code, plus the DComp owner.
/// Fail closed if profile/incognito requires Environment10 but is unavailable.
#[allow(dead_code)]
pub(super) fn create_composition_controller(
    hwnd: HWND,
    environment: &ICoreWebView2Environment,
    incognito: bool,
    _background_color: Option<(u8, u8, u8, u8)>,
    profile_name: Option<&str>,
) -> crate::Result<(ICoreWebView2Controller, WryCompositionOwner)> {
    let (tx, rx) = mpsc::channel();
    let completion = CreateCoreWebView2CompositionControllerCompletedHandler::create(
        Box::new(move |error_code, controller| {
            let result: crate::Result<ICoreWebView2CompositionController> = (|| {
                error_code?;
                controller.ok_or_else(|| windows::core::Error::from(E_POINTER).into())
            })();
            tx.send(result)
                .map_err(|_| windows::core::Error::from(E_UNEXPECTED))
        }),
    );
    unsafe {
        match environment.cast::<ICoreWebView2Environment10>() {
            Ok(env10) => {
                let options = env10.CreateCoreWebView2ControllerOptions()?;
                // WebView2 MUST have an alpha-zero backdrop so native DXR
                // remains visible under transparent HTML viewport pixels.
                // The editor panels themselves remain opaque CSS surfaces.
                let opts3 = options.cast::<ICoreWebView2ControllerOptions3>()?;
                opts3.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR {
                    R: 0, G: 0, B: 0, A: 0,
                })?;
                options.SetIsInPrivateModeEnabled(incognito)?;
                if let Some(name) = profile_name {
                    options.SetProfileName(&HSTRING::from(name))?;
                }
                env10.CreateCoreWebView2CompositionControllerWithOptions(
                    hwnd, &options, &completion,
                )?;
            }
            Err(_) => {
                // A basic Environment3 controller cannot prove the transparent
                // creation contract. Fail explicitly; never render an opaque
                // WebView above DXR and misdiagnose a successful GPU present.
                return Err(windows::core::Error::from(E_UNEXPECTED).into());
            }
        }
    }
    let composition: ICoreWebView2CompositionController = webview2_com::wait_with_pump(rx)??;
    let controller: ICoreWebView2Controller = composition.cast()?;

    // Exactly the container HWND already created by Wry's new_in_hwnd.
    // CompositionController does NOT create a second WebView2 instance.
    let device: IDCompositionDevice = unsafe {
        DCompositionCreateDevice(None::<&IDXGIDevice>)?
    };
    let target = unsafe { device.CreateTargetForHwnd(hwnd, true)? };
    let root_visual = unsafe { device.CreateVisual()? };
    let gpu_anchor = unsafe { device.CreateVisual()? };
    let gpu_staging_anchor = unsafe { device.CreateVisual()? };
    let gpu_visual = unsafe { device.CreateVisual()? };
    let gpu_staging_visual = unsafe { device.CreateVisual()? };
    let scales=[unsafe{device.CreateScaleTransform()?},unsafe{device.CreateScaleTransform()?}];
    unsafe {
        // Child content is always rooted at (0,0); only output pixels scale.
        gpu_visual.SetTransform(&scales[0].cast::<IDCompositionTransform>()?)?;
        gpu_staging_visual.SetTransform(&scales[1].cast::<IDCompositionTransform>()?)?;
        gpu_anchor.AddVisual(&gpu_visual,true,None::<&IDCompositionVisual>)?;
        gpu_staging_anchor.AddVisual(&gpu_staging_visual,true,None::<&IDCompositionVisual>)?;
    }
    let web_visual = unsafe { device.CreateVisual()? };
    unsafe {
        // Only UNSCALED anchors are siblings of the WebView visual. Geometry
        // staging swaps anchors atomically after its first successful Present.
        root_visual.AddVisual(&gpu_anchor, true, None::<&IDCompositionVisual>)?;
        root_visual.AddVisual(&gpu_staging_anchor, false, &gpu_anchor)?;
        root_visual.AddVisual(&web_visual, true, &gpu_anchor)?;
        target.SetRoot(&root_visual)?;
        composition.SetRootVisualTarget(&web_visual)?;
        device.Commit()?;
    }
    let input = WryCompositionInput::install(hwnd, composition.clone(), controller.clone())?;
    let key = controller_key(&controller);
    VISUALS.with(|visuals| {
        visuals.borrow_mut().insert(key, WryGpuVisualPair {
            anchors:[gpu_anchor.clone(),gpu_staging_anchor.clone()],
            visuals:[gpu_visual.clone(),gpu_staging_visual.clone()],
            scales,root:root_visual.clone(),device:device.clone(),
            physical_left:0.0,physical_top:0.0,
            last_logged_layout:[None,None],
        });
    });
    Ok((controller, WryCompositionOwner {
        composition, device, target, root_visual, gpu_anchor, gpu_staging_anchor,
        gpu_visual, gpu_staging_visual, web_visual, input, controller_key: key,
    }))
}
