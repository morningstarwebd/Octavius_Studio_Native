GStreamer runtime staging directory.

The GStreamer preview decoder is opt-in (OCTAVIUS_VIDEO_DECODER=gstreamer) and
FFmpeg remains the default decoder. When shipping a build that offers the
GStreamer path, stage the installed GStreamer runtime into this directory:

  bin/                       runtime DLLs (gstreamer-1.0-0.dll, gstapp,
                             gstvideo, glib, libav, dav1d, ...)
  lib/gstreamer-1.0/         plugin DLLs (coreelements, playback, app,
                             videoconvertscale, libav, d3d11, dav1d, ...)
  libexec/gstreamer-1.0/     gst-plugin-scanner.exe

packaging/scripts/build-release.ps1 performs this staging for portable ZIP and
MSI output. gstreamer::init() is called from the Tauri setup hook only when the
opt-in environment variable is set; GST_PLUGIN_PATH and GST_PLUGIN_SCANNER_1_0
must point at the staged directories at runtime.

FFmpeg is unchanged and remains required for export, audio, stills and fallback.
