/** RT-STARTUP-1 audited instrumentation only: reconstruct historical NRD
 * source bytes for two frozen source gates. Reject any unreviewed delta. */
const timing=String.raw`        const auto nrdBegin=std::chrono::steady_clock::now();
        const auto nrdResult=b->integration.RecreateD3D12(desc,instance,wrapped);
        std::fprintf(stderr,"[INFO] RW_RT_STARTUP_NRD_RECREATE_MS=%.2f; result=%d\n",
            std::chrono::duration<double,std::milli>(std::chrono::steady_clock::now()-nrdBegin).count(),
            static_cast<int>(nrdResult));
        if(nrdResult!=nrd::Result::SUCCESS){`;
const baseline=`        if(b->integration.RecreateD3D12(desc,instance,wrapped)!=nrd::Result::SUCCESS){`;
const include='#include <chrono>\n#include <cstdio>';
export function stripApprovedStartupTiming(source){
 if(!source.includes(timing)||!source.includes(include))
  throw Error('RT_STARTUP_1_VENDOR_INSTRUMENTATION_DRIFT');
 return source.replace(timing,baseline).replace(include,'#include <cstdio>');
}
