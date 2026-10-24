import {
	handleFileUpload,
	addVideoWithAudioExtraction,
	addFileToTimeline,
} from "@/store/upload-store";
import { MEDIA_ACCEPT } from "@/features/editor/media/detect/accept";
import { Loader2, PlusIcon } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useEngineSelector } from "../engine/engine-provider";
import { selectCanvasSize } from "../engine/selectors";

const SceneEmpty = () => {
	const [isLoading, setIsLoading] = useState(true);
	const containerRef = useRef<HTMLDivElement>(null);
	const [desiredSize, setDesiredSize] = useState({ width: 0, height: 0 });
	const size = useEngineSelector(selectCanvasSize);

	useEffect(() => {
		const container = containerRef.current!;
		const PADDING = 96;
		const containerHeight = container.clientHeight - PADDING;
		const containerWidth = container.clientWidth - PADDING;
		const { width, height } = size;

		const desiredZoom = Math.min(
			containerWidth / width,
			containerHeight / height,
		);
		setDesiredSize({
			width: width * desiredZoom,
			height: height * desiredZoom,
		});
		setIsLoading(false);
	}, [size]);

	const handleImportClick = async () => {
		const input = document.createElement("input");
		input.type = "file";
		input.accept = MEDIA_ACCEPT;
		input.multiple = true;
		input.onchange = async () => {
			const files = input.files ? Array.from(input.files) : [];
			if (files.length > 0) {
				setIsLoading(true);
				try {
					const report = await handleFileUpload(files);
					for (const upload of report.uploaded) {
						if (upload.type === "video") {
							const res = await addVideoWithAudioExtraction(upload);
							if (!res.success && res.error) {
								const { toast } = await import("sonner");
								toast.error(`Timeline add failed: ${res.error}`);
							}
						} else {
							const res = await addFileToTimeline(upload);
							if (!res.success && res.error) {
								const { toast } = await import("sonner");
								toast.error(`Timeline add failed: ${res.error}`);
							}
						}
					}
				} finally {
					setIsLoading(false);
				}
			}
		};
		input.click();
	};

	return (
		<div
			ref={containerRef}
			className="absolute z-50 flex h-full w-full flex-1 dark:bg-card/80 bg-card"
		>
			{!isLoading ? (
				<div className="absolute h-[calc(100%-40px)] bg-card aspect-[9/16] left-1/2 top-1/2 flex -translate-x-1/2 -translate-y-1/2 transform items-center justify-center border border-dashed text-center border-border">
					<div className="flex flex-col items-center justify-center gap-4 pb-12">
						<button
							onClick={handleImportClick}
							className="hover:bg-primary-dark cursor-pointer rounded-md border bg-primary p-2 text-secondary transition-colors duration-200"
							aria-label="Import media"
						>
							<PlusIcon className="h-5 w-5" aria-hidden="true" />
						</button>
						<div className="flex flex-col gap-px">
							<button
								onClick={handleImportClick}
								className="text-sm text-muted-foreground hover:text-foreground transition-colors"
							>
								Click to upload
							</button>
							<p className="text-xs text-muted-foreground/70">
								Import media from the Media panel
							</p>
						</div>
					</div>
				</div>
			) : (
				<div className="fixed top-0 left-0 z-50 flex h-screen w-screen flex-col items-center justify-center gap-4 bg-card">
					<Loader2 className="h-8 w-8 animate-spin text-primary" />
					<p className="text-sm text-muted-foreground">Loading...</p>
				</div>
			)}
		</div>
	);
};

export default SceneEmpty;
