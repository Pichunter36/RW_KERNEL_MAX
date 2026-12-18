#pragma once
#include <cmath>
#include <cstdint>

// Qualification of the synthetic BC4U/BC5U fixtures, not encoder quality.
// D3D11.3 Functional Specification 19.5.2, 19.5.9, 19.5.11.
namespace rw_bc45_probe {
constexpr float float_slack = 1e-6f;
constexpr float unorm16_step = 1.0f / 65535.0f;
constexpr float point_tolerance(uint8_t a, uint8_t b, unsigned index) {
    // Exact endpoints and explicit 0/1 palette entries (up to float roundoff).
    if (index < 2 || a == b || (a <= b && index >= 6)) return float_slack;
    // UNORM8 MSB replication preserves the normalized endpoint span.
    const int delta = int(a) - int(b);
    return unorm16_step + 0.03f * float(delta < 0 ? -delta : delta) / 255.0f + float_slack;
}
constexpr float midpoint_tolerance(float a, float b, bool present, float left, float right) {
    if (!present || (left == right && (left == 0.f || left == 1.f))) return float_slack;
    // Midpoint weights are exactly representable. Allow two UNORM16 steps
    // for filter arithmetic/conversion in addition to both decoder bounds.
    return (a + b) * 0.5f + 2.f * unorm16_step + float_slack;
}
inline bool within(float error, float limit) { return std::isfinite(error) && error <= limit; }
}
