import EditorLoader from '@/components/editor-loader';

export default async function Page({
  params
}: {
  params: Promise<{ id: string[] }>;
}) {
  const { id } = await params;
  const [sceneId] = id;

  return <EditorLoader />;
}
