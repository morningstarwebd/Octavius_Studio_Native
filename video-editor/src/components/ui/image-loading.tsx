"use client";

import { Loader2 } from "lucide-react";
import { useState } from "react";

interface ImageLoadingProps {
  /** Thumbnail URL. When absent, renders a plain loading placeholder. */
  src?: string;
  alt?: string;
  className?: string;
  message?: string;
}

export function ImageLoading({
  src,
  alt = "",
  className,
  message = "Loading..."
}: ImageLoadingProps) {
  const [loaded, setLoaded] = useState(false);

  if (!src) {
    return (
      <div className="flex flex-col items-center justify-center p-8 text-center">
        <Loader2 className="h-8 w-8 animate-spin text-muted-foreground mb-4" />
        <p className="text-sm text-muted-foreground">{message}</p>
      </div>
    );
  }

  return (
    <>
      {!loaded && (
        <div className="absolute inset-0 flex items-center justify-center">
          <Loader2 className="h-6 w-6 animate-spin text-muted-foreground" />
        </div>
      )}
      <img
        src={src}
        alt={alt}
        className={className}
        onLoad={() => setLoaded(true)}
      />
    </>
  );
}
