import React from 'react';
import {AbsoluteFill, useCurrentFrame, useVideoConfig, spring, interpolate} from 'remotion';

export const HelloWorld: React.FC<{title?: string}> = ({title = 'Motion Graphics Studio'}) => {
  const frame = useCurrentFrame();
  const {fps, width} = useVideoConfig();
  const enter = spring({frame, fps, config: {damping: 14, stiffness: 120, mass: 0.6}});
  const scale = interpolate(enter, [0, 1], [0.92, 1]);
  const opacity = interpolate(enter, [0, 1], [0, 1]);
  return (
    <AbsoluteFill style={{backgroundColor: '#0b0d12', display: 'flex', alignItems: 'center', justifyContent: 'center'}}>
      <div style={{transform: 'scale(' + scale + ')', opacity, color: '#f5f5f7', fontSize: 96, fontWeight: 700, letterSpacing: -2, textAlign: 'center', maxWidth: width * 0.8}}>
        {title}
      </div>
    </AbsoluteFill>
  );
};