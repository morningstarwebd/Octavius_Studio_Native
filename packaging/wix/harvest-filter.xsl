<?xml version="1.0" encoding="utf-8"?>
<!--
  Heat harvest filter (PRG-04 WXS completion): identity transform that drops
  the three files Product.wxs already declares explicitly in MainExecutable
  (OctaviusStudio.exe, ffmpeg.exe, ffprobe.exe) from the generated fragment,
  plus any Component left empty by that removal. Everything else in the
  portable staging directory (co-located DLLs, gstreamer-runtime\, browser\)
  is harvested unchanged. Applied via `heat dir ... -t harvest-filter.xsl`.
-->
<xsl:stylesheet version="1.0"
  xmlns:xsl="http://www.w3.org/1999/XSL/Transform"
  xmlns:wix="http://schemas.microsoft.com/wix/2006/wi"
  exclude-result-prefixes="wix">
  <xsl:output method="xml" indent="yes" encoding="utf-8" />
  <xsl:strip-space elements="*" />

  <xsl:template match="@*|node()">
    <xsl:copy>
      <xsl:apply-templates select="@*|node()" />
    </xsl:copy>
  </xsl:template>

  <!-- Heat emits one File per Component, so drop the whole Component when
       its File is one of the three explicitly declared in Product.wxs.
       (Matching on the Component itself, not the File: a not(wix:File)
       predicate would evaluate pre-strip and leave empty shells behind,
       which light rejects as Directory-KeyPath components.) -->
  <xsl:template match="wix:Component[wix:File[
      contains(@Source, '\OctaviusStudio.exe')
      or contains(@Source, '\ffmpeg.exe')
      or contains(@Source, '\ffprobe.exe')]]" />

  <xsl:template match="wix:Component[not(wix:File)]" />
</xsl:stylesheet>
