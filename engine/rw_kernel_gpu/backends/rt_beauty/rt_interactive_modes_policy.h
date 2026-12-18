#pragma once
// S20F90 private mode resolver: independent Reconstruction x AA combinations.
// No new C ABI; numerical QA IDs remain diagnostic transport only.
#include <cstdint>
namespace rw_rt_modes {
inline constexpr uint32_t kReblurTemporal=165u;
inline constexpr uint32_t kReblurOff=166u;
inline constexpr uint32_t kReblurLegacy=167u;
// AA-2 / S20F99: existing physically shaded adaptive primary rays are
// promoted to a permanent artist AA control for either denoiser.
inline constexpr uint32_t kRelaxPrimary=164u;
inline constexpr uint32_t kReblurPrimary=168u;
inline constexpr uint32_t kReblurPrimaryTest=kReblurPrimary; // archived QA alias
inline constexpr uint32_t kRelaxDlaa=169u;
inline constexpr uint32_t kReblurDlaa=170u;
inline constexpr uint32_t kRelaxDlaaTest=171u;
inline constexpr uint32_t kReblurDlaaTest=172u;
// AA-3/S20F100: isolated, transient physical-edge experiment, NOT production.
inline constexpr uint32_t kRelaxEdgeTest=173u;
inline constexpr uint32_t kReblurEdgeTest=174u;
// RR-1E pilot: separate source-selector, never masquerade as a RELAX QA.
inline constexpr uint32_t kRrPilot=175u;
inline constexpr uint32_t kRrLastDebug=185u;
constexpr bool rr(uint32_t qa) noexcept {return qa>=kRrPilot && qa<=kRrLastDebug;}
constexpr uint32_t rr_debug_view(uint32_t qa) noexcept {return rr(qa)?qa-kRrPilot:0u;}
constexpr uint32_t canonical_view(uint32_t qa) noexcept {return rr(qa)?kRrPilot:qa;}
static_assert(rr(175u) && rr(185u) && !rr(186u) && canonical_view(185u)==175u);
constexpr bool edge_test(uint32_t qa) noexcept {return qa==kRelaxEdgeTest || qa==kReblurEdgeTest;}
constexpr bool primary(uint32_t qa) noexcept {return qa==kRelaxPrimary || qa==kReblurPrimary || edge_test(qa);}
constexpr bool dlaa(uint32_t qa) noexcept {return qa==kRelaxDlaa || qa==kReblurDlaa || qa==kRelaxDlaaTest || qa==kReblurDlaaTest;}
constexpr bool dlaa_test(uint32_t qa) noexcept {return qa==kRelaxDlaaTest || qa==kReblurDlaaTest;}
constexpr bool reblur(uint32_t qa) noexcept {return (qa>=165u && qa<=168u) || qa==kReblurDlaa || qa==kReblurDlaaTest || qa==kReblurEdgeTest;}
constexpr bool reblur_temporal(uint32_t qa) noexcept {return qa==kReblurTemporal;}
constexpr bool legacy(uint32_t qa) noexcept {return qa==0u||qa==kReblurLegacy;}
constexpr bool interactive(uint32_t qa) noexcept {return qa==0u || (qa>=153u&&qa<=156u) || primary(qa) || dlaa(qa) || reblur(qa) || rr(qa);}
constexpr bool current_sample_pack(uint32_t qa) noexcept {return interactive(qa);}
static_assert(primary(164u) && primary(168u) && primary(173u) && primary(174u) && !primary(169u) && !primary(170u));
static_assert(reblur(165u) && reblur(168u) && reblur(170u) && reblur(172u) && !reblur(169u) && !reblur(171u));
static_assert(dlaa(169u) && dlaa(170u) && dlaa(171u) && dlaa(172u) && !dlaa(164u));
static_assert(!dlaa_test(169u) && !dlaa_test(170u) && dlaa_test(171u) && dlaa_test(172u));
static_assert(legacy(0u) && legacy(167u) && !legacy(166u));
}
