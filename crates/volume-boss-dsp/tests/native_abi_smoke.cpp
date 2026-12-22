#include "volume_boss_dsp.h"

#include <cassert>

int main() {
    assert(volume_boss_dsp_abi_version() == VOLUME_BOSS_DSP_ABI_VERSION);

    VolumeBossDsp* engine = volume_boss_dsp_create();
    assert(engine != nullptr);
    assert(volume_boss_dsp_boost(engine) == 100);
    assert(volume_boss_dsp_set_boost(engine, 400) == 400);

    float samples[] = {0.25F, -0.5F};
    const auto report = volume_boss_dsp_process_f32(engine, samples, 2, 1);

    assert(report.status == VOLUME_BOSS_DSP_STATUS_OK);
    assert(samples[0] == 0.625F);
    assert(samples[1] == -VOLUME_BOSS_DSP_WINDOWS_LIMITER_CEILING);
    assert(report.peak == 2.0F);
    assert(report.clipped_samples == 1);

    volume_boss_dsp_reset(engine);
    float steady[] = {0.1F, -0.1F};
    const auto steady_report = volume_boss_dsp_process_f32(engine, steady, 2, 1);
    assert(steady_report.status == VOLUME_BOSS_DSP_STATUS_OK);
    assert(steady[0] == 0.4F && steady[1] == -0.4F);

    volume_boss_dsp_destroy(engine);
}
