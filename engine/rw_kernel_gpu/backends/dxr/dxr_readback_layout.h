#pragma once
#include <cstdint>
#include <limits>

// D3D12 GetCopyableFootprints returns the bytes needed for the *last actual
// pixel*, not necessarily for the trailing padding of the last row. This pure
// helper is usable in Windows code and in platform-independent regression tests.
struct RwDxrReadbackLayout {
    std::uint64_t offset;
    std::uint64_t rowPitch;
    std::uint64_t rowBytes;
    std::uint64_t height;
    std::uint64_t allocatedBytes;
};

struct RwDxrReadRange {
    std::uint64_t begin;
    std::uint64_t end;
};

inline bool rwDxrReadbackRange(const RwDxrReadbackLayout& layout,
                              RwDxrReadRange& range) noexcept {
    if (!layout.height || !layout.rowBytes ||
        layout.rowPitch < layout.rowBytes ||
        layout.offset >= layout.allocatedBytes) return false;
    const std::uint64_t remainingRows = layout.height - 1;
    if (remainingRows >
        (std::numeric_limits<std::uint64_t>::max() - layout.offset) / layout.rowPitch)
        return false;
    const std::uint64_t lastRow = layout.offset + remainingRows * layout.rowPitch;
    if (lastRow >= layout.allocatedBytes ||
        layout.rowBytes > layout.allocatedBytes - lastRow) return false;
    range.begin = layout.offset;
    range.end = lastRow + layout.rowBytes;
    return true;
}
