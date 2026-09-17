"use client";

import dynamic from 'next/dynamic';
import LoadingScreen from '@/components/loading-screen';

const Editor = dynamic(() => import('@/features/editor'), {
  ssr: false,
  loading: () => <LoadingScreen />
});

export default function EditorLoader() {
  return <Editor />;
}
