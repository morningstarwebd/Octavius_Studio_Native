# Playback Lag During Media Preparation - Manual Observation

- **Date:** 2026-12-19
- **Source:** manual user observation during live testing
- **Status:** observation only; not yet root-caused or measured

## Observation

Once the video and audio for a clip are loaded and prepared appropriately,
playback is fine: audio and video both play correctly with no reported issue.

The lag and delays appear while preparation is still in progress - specifically
while audio is being extracted and the video and audio are not yet properly
prepared. During that window playback shows lag and delay.

## Summary

| Media preparation state | Observed playback |
|---|---|
| Video and audio loaded/prepared | Works well - A/V playback OK |
| Audio still extracting; video/audio not properly prepared | Lag and delays |

## Scope

This note records the observation only. It does not attribute a cause or
propose a fix; the audio-extraction/preparation window should be investigated
separately (e.g. by correlating playback timing with extraction activity).
