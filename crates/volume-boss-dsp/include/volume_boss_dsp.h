#ifndef VOLUME_BOSS_DSP_H
#define VOLUME_BOSS_DSP_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define VOLUME_BOSS_DSP_ABI_VERSION 2u
#define VOLUME_BOSS_DSP_MAX_BOOST_PERCENT 31623u
#define VOLUME_BOSS_DSP_WINDOWS_LIMITER_CEILING 1.0F
#define VOLUME_BOSS_DSP_STATUS_OK 0
#define VOLUME_BOSS_DSP_STATUS_INVALID_ARGUMENT 1

typedef struct VolumeBossDsp VolumeBossDsp;

typedef struct VolumeBossDspReport {
    float peak;
    uint32_t clipped_samples;
    int32_t status;
} VolumeBossDspReport;

uint32_t volume_boss_dsp_abi_version(void);
VolumeBossDsp* volume_boss_dsp_create(void);
void volume_boss_dsp_destroy(VolumeBossDsp* engine);
void volume_boss_dsp_reset(VolumeBossDsp* engine);
uint32_t volume_boss_dsp_boost(const VolumeBossDsp* engine);
uint32_t volume_boss_dsp_set_boost(VolumeBossDsp* engine, uint32_t percent);
uint32_t volume_boss_dsp_eq(const VolumeBossDsp* engine);
uint32_t volume_boss_dsp_set_eq(VolumeBossDsp* engine, uint32_t packed_eq);
void volume_boss_dsp_set_sample_rate(const VolumeBossDsp* engine, float sample_rate);
uint32_t volume_boss_dsp_3d_params(const VolumeBossDsp* engine);
uint32_t volume_boss_dsp_set_3d_params(const VolumeBossDsp* engine, uint32_t packed);
uint32_t volume_boss_dsp_3d_ext(const VolumeBossDsp* engine);
uint32_t volume_boss_dsp_set_3d_ext(const VolumeBossDsp* engine, uint32_t packed_ext);
void volume_boss_dsp_set_custom_3d_profile(const VolumeBossDsp* engine, uint32_t lo, uint32_t hi);
uint32_t volume_boss_dsp_set_stage_params(const VolumeBossDsp* engine, uint32_t packed_stage);
uint32_t volume_boss_dsp_set_stage_bands(const VolumeBossDsp* engine, uint32_t packed_bands);
uint32_t volume_boss_dsp_set_stage_band_elevs(const VolumeBossDsp* engine, uint32_t packed_elevs);
uint32_t volume_boss_dsp_detect_gender(const float* samples, size_t count, float sample_rate, float* out_f0);
VolumeBossDspReport volume_boss_dsp_process_f32(
    VolumeBossDsp* engine,
    float* samples,
    size_t sample_count,
    uint32_t channel_count);

#ifdef __cplusplus
}
#endif

#endif
