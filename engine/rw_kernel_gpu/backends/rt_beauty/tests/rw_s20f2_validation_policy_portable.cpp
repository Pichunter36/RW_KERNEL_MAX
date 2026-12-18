#include "../rw_s20f2_validation_policy.h"
static_assert(rw_s20f2::needs_validation(80u));
static_assert(rw_s20f2::needs_validation(82u));
static_assert(rw_s20f2::needs_validation(145u));
static_assert(rw_s20f2::needs_validation(148u));
static_assert(rw_s20f2::needs_validation(151u));
static_assert(!rw_s20f2::needs_validation(0u));
static_assert(!rw_s20f2::needs_validation(79u));
static_assert(!rw_s20f2::needs_validation(83u));
static_assert(!rw_s20f2::needs_validation(105u));
static_assert(!rw_s20f2::needs_validation(106u));
static_assert(!rw_s20f2::needs_validation(107u));
static_assert(!rw_s20f2::needs_validation(152u));
static_assert(rw_s20f2::production_view(0u));
static_assert(rw_s20f2::production_view(105u));
static_assert(rw_s20f2::production_view(106u));
static_assert(rw_s20f2::production_view(107u));
int main(){return 0;}
