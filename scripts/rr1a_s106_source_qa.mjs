/** RR-1A integration boundary: no RR GPU output claim and no unverified vendor binaries. */
import {readFileSync} from 'node:fs';
import {join,resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
const base=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const rd=name=>readFileSync(join(base,name),'utf8');
const panel=rd('ui/modules/rw-rt-quality/panel.js');
const bridge=rd('engine/rw_kernel_gpu/backends/d3d12_raster/rw_raster_nvidia_streamline.h');
const installer=rd('scripts/install_nvidia_streamline_release.ps1');
const stage=rd('scripts/stage_nvidia_streamline.ps1');
const cache=rd('scripts/rw_pilot_vendor_cache.ps1');
const checks={
 acceptedAAOnly:!['ADAPTIVE · LEGACY','ADAPTIVE PRIMARY-RAY'].some(x=>panel.includes("'"+x+"','")) &&
    !panel.includes("['EDGE_TEST','TEST'") && panel.includes("['DLAA','NVIDIA DLAA'") &&
    panel.includes("['TEMPORAL','TEMPORAL AA'") && panel.includes("['OFF','OFF'"),
 rrUnavailableFromEngine:!panel.includes('NVIDIA_DLSS_RR') &&
    rd('engine/rw_kernel_gpu/src/reconstruction.rs').includes('selectable:code==0'),
 qualityModes:bridge.includes('eMaxPerformance')&&bridge.includes('eBalanced')&&bridge.includes('eMaxQuality'),
 rrFailClosed:rd('engine/rw_kernel_gpu/backends/rt_beauty/rw_rt_reconstruction_contract.h').includes('rr_activation_available() noexcept {return true;}') && bridge.includes('status_.rr_supported=status_.rr_optimal_settings_available&&status_.dlss_supported'),
 sdksOfficial:installer.includes('sl_dlss_d.h') && installer.includes('sl.dlss_d.dll') &&
    installer.includes('nvngx_dlssd.dll') && installer.includes('Get-AuthenticodeSignature') &&
    stage.includes('sl.dlss_d.dll') && stage.includes('nvngx_dlssd.dll'),
 sharedCache:cache.includes("'NVIDIA'")===false && cache.includes('Resolve-RwPilotVendorPackage') &&
    installer.includes("-Vendor 'NVIDIA'") && cache.includes('.lock') &&
    cache.includes('ExpectedSha256'),
 rrFeatureDiscovery:bridge.includes('sl::kFeatureDLSS_RR') &&
    bridge.includes('is_supported_(sl::kFeatureDLSS_RR,adapter)') &&
    bridge.includes('slDLSSDGetOptimalSettings') && bridge.includes('sl::DLSSDOptions'),
 noDefaultRRColdStart:bridge.includes('prefs.numFeaturesToLoad=rr_feature_enabled()?2:1') &&
    !bridge.includes('RW_NVIDIA_RR_CAPABILITY_PROBE'),
 noFakeEvaluate:bridge.includes('bool evaluate_rr_frame(') &&
    bridge.includes('evaluate_(sl::kFeatureDLSS_RR') &&
    !rd('engine/rw_kernel_gpu/backends/d3d12_raster/raster_d3d12.cpp').includes('sl::kFeatureDLSS_RR') &&
    !panel.includes("NVIDIA_DLSS_RR"),
 contract:rd('engine/rw_kernel_gpu/contracts/rr_reconstruction_contract_0_1.json').includes('"backendReady": false'),
};
const errors=Object.entries(checks).filter(([,ok])=>!ok).map(([key])=>key);
for(const [name,ok] of Object.entries(checks))console.log(`[${ok?'PASS':'FAIL'}] RR-1A ${name}`);
if(errors.length){console.error('[FAIL] RR-1A '+errors.join(', '));process.exitCode=1;}
else console.log(`[PASS] RR-1A SDK/fail-closed UI/vendor source: ${Object.keys(checks).length}/${Object.keys(checks).length}`);
