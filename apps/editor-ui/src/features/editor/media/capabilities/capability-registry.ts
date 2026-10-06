/**
 * media/capabilities/capability-registry.ts
 *
 * Resolves FACTS about a media asset: "can X decode it?". Pure lookup over
 * declarative profiles (format-profiles.ts) overlaid with the runtime browser
 * decode matrix. Produces MediaCapabilities — it never makes a decision about
 * which path to use (see strategy.ts).
 */

import type { MediaCapabilities, MediaCodecId, MediaContainerId } from "../types";
import type { MediaKind } from "../kinds";
import { getCodecProfile, getContainerProfile } from "./format-profiles";
import type { BrowserDecodeMatrix } from "./browser-decoding";

export interface CapabilityLookupInput {
  container: MediaContainerId;
  kind: MediaKind;
  videoCodec?: MediaCodecId;
  audioCodecs?: readonly MediaCodecId[];
}

const FALSE_CAPABILITIES: MediaCapabilities = {
  browserDecodable: false,
  nativeDecodable: false,
  ffmpegDecodable: false,
  exportable: false,
  proxiable: false,
  scrubbable: false,
};

const IMAGE_CAPABILITIES: MediaCapabilities = {
  browserDecodable: true,
  nativeDecodable: true,
  ffmpegDecodable: true,
  exportable: true,
  proxiable: false,
  scrubbable: true,
};

function containerAllowed(containers: readonly MediaContainerId[], container: MediaContainerId): boolean {
  return containers.length === 0 || containers.includes(container);
}

function orAll(values: readonly boolean[]): boolean {
  return values.some(Boolean);
}

export class CapabilityRegistry {
  constructor(private readonly matrix: BrowserDecodeMatrix) {}

  static withRuntimeMatrix(matrix: BrowserDecodeMatrix): CapabilityRegistry {
    return new CapabilityRegistry(matrix);
  }

  get(input: CapabilityLookupInput): MediaCapabilities {
    if (input.kind === "image") {
      return { ...IMAGE_CAPABILITIES };
    }

    const videoCodec = input.videoCodec ?? "unknown";
    const videoProfile = getCodecProfile(videoCodec);
    const audioProfiles = (input.audioCodecs ?? []).map((c) => getCodecProfile(c));
    const containerProfile = getContainerProfile(input.container);

    const profileBrowser =
      videoProfile.browser &&
      containerAllowed(videoProfile.containers, input.container) &&
      containerProfile.browserPlausible;
    const runtimeBrowser = this.matrix(input.container, videoCodec);

    return {
      browserDecodable: runtimeBrowser ?? profileBrowser,
      // The native decoder is ffmpeg. That is the single most important fact
      // about this line, and the previous version of it got it wrong: it
      // consulted `videoProfile.native`, a flag that describes the in-process
      // decoders and is therefore `false` for every codec the tables had not
      // been taught about. An unrecognised codec therefore produced
      // `nativeDecodable: false`, `resolveDecodeStrategy` fell through
      // `browser` -> `native` -> `transcode`, `ffmpegDecodable` was true but no
      // wasm ffmpeg is present, and the pipeline returned `action: "reject"`.
      //
      // In other words the browser tables were able to refuse a format the
      // native runtime was about to decode without trouble. Native decodability
      // is now derived from ffmpeg's own reach plus whether the container is
      // one we recognise at all, so a codec the tables have not heard of still
      // routes to the decoder that can read it.
      nativeDecodable:
        containerProfile.known && (videoProfile.native || videoProfile.ffmpeg),
      ffmpegDecodable: videoProfile.ffmpeg,
      exportable:
        videoProfile.exportable || (audioProfiles.length > 0 && orAll(audioProfiles.map((p) => p.exportable))),
      proxiable: videoProfile.proxiable,
      scrubbable: videoProfile.scrubbable,
    };
  }

  /** Facts for a "nothing detected" case. */
  static unknown(input: { container: MediaContainerId; kind: MediaKind }): MediaCapabilities {
    if (input.kind === "image") return { ...IMAGE_CAPABILITIES };
    return { ...FALSE_CAPABILITIES, ffmpegDecodable: true };
  }
}
